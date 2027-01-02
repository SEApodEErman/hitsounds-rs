// SPDX-License-Identifier: MIT
// Copyright (c) 2026 hitsounds-rs contributors
// https://github.com/SEApodEErman/hitsounds-rs

//! Taking merged hitsound samples apart (D-136, hitsound-import.md §13.3).
//!
//! A played difficulty's custom-index files are often mixes: the hierarchy (D-09)
//! bakes every source of a moment into one file per slot. [`analyse`] takes the
//! decoded files and finds:
//!
//! * which files are **one sound**, whatever their gain (a re-encoded or quieter
//!   copy);
//! * which sounds are **parts**, sounds no others add up to;
//! * how each **mix** is made of parts, by a non-negative least squares fit.
//!
//! It is pure DSP on buffers. Reading and decoding the files is the caller's job.
//! Signals are compared in stereo at [`ANALYSIS_RATE`] and cut to [`MAX_SECONDS`],
//! keeping left/right panning and out-of-phase stereo intact while staying fast.

use crate::{AudioBuffer, resample};

/// The rate files are compared at. Hitsounds keep most of their energy below
/// 11 kHz, so this tells sounds apart at half the cost of 44.1 kHz.
pub const ANALYSIS_RATE: u32 = 22_050;
/// Only the start of a file is compared; the tail of a long finish adds cost and
/// little information.
pub const MAX_SECONDS: usize = 6;

/// The thresholds of hitsound-import.md §13.3.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Two files are one sound at this normalised correlation or more.
    pub same_sound: f64,
    /// A fit leaving more than this share of the energy over doesn't explain a sound.
    pub max_residual: f64,
    /// A part below this gain (relative to a mix's loudest part) isn't in the mix.
    pub min_gain: f64,
    /// How far apart two copies of a sound may start.
    pub max_lag_ms: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            same_sound: 0.98,
            max_residual: 0.15,
            min_gain: 0.05,
            max_lag_ms: 10.0,
        }
    }
}

/// Which sound a file is, and at what gain against that sound's reference file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FileSound {
    pub sound: usize,
    pub gain: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SoundKind {
    /// No other sounds add up to it. `residual` is what the best fit from all the
    /// others left over (1.0 when nothing resembles it).
    Part { residual: f32 },
    /// Made of parts: the index of each part's sound, and its gain against that part's
    /// reference. Uniform scaling is divided out only when the mix was clip-normalised
    /// (near full scale) or a part sits louder than its solo reference; quiet unclipped
    /// mixes keep their real gains so volume relative to other slots is preserved.
    Mix {
        parts: Vec<(usize, f32)>,
        residual: f32,
    },
    /// Other sounds fit it but the parts alone don't: it holds a sound that never
    /// plays alone, so it is kept whole as a part of its own.
    Unresolved { residual: f32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    /// The input that stands for the sound: its loudest copy.
    pub reference: usize,
    /// Every input that is this sound, the reference included.
    pub files: Vec<usize>,
    pub kind: SoundKind,
}

impl Sound {
    /// A part or an unresolved mix: something that becomes a channel of its own.
    pub fn is_part(&self) -> bool {
        !matches!(self.kind, SoundKind::Mix { .. })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    /// One entry per input; `None` for a silent one.
    pub files: Vec<Option<FileSound>>,
    pub sounds: Vec<Sound>,
}

impl Analysis {
    /// The parts input `file` holds, as (sound index, gain against that part's
    /// reference). A part's own file holds itself at its copy gain; a mix scales its
    /// parts by `file`'s copy gain against the mix reference. Empty for a silent file.
    pub fn composition(&self, file: usize) -> Vec<(usize, f32)> {
        let Some(Some(fs)) = self.files.get(file) else {
            return Vec::new();
        };
        match &self.sounds[fs.sound].kind {
            SoundKind::Mix { parts, .. } => parts.iter().map(|&(p, g)| (p, g * fs.gain)).collect(),
            _ => vec![(fs.sound, fs.gain)],
        }
    }
}

/// One input prepared for comparison (interleaved stereo at [`ANALYSIS_RATE`]).
struct Signal {
    /// Interleaved stereo samples `[L0, R0, L1, R1, ...]`, trimmed past `end`.
    x: Vec<f32>,
    energy: f64,
    /// Peak of the original buffer before resampling, to tell clip normalisation from
    /// an intentionally quiet mix.
    orig_peak: f32,
    /// First frame at a tenth of the peak.
    onset: usize,
    /// Last frame above a thousandth of the peak.
    end: usize,
    /// The source file has consecutive full-scale flat-topped samples (hard clipping).
    clipped: bool,
    /// Unit-norm spectral magnitude profile across [`SPEC_BANDS`] bands. By Parseval +
    /// Cauchy–Schwarz over a zero-padded FFT of length `>= max_frames + max_lag`,
    /// `spec_dot(&a.spec, &b.spec)` is a rigorous upper bound on
    /// `|dot(a, b, lag)| / sqrt(a.energy * b.energy)` for every `|lag| <= max_lag`.
    spec: [f32; SPEC_BANDS],
}

const SPEC_BANDS: usize = 128;

/// Minimum normalised correlation / spectral bound for a sound to be a candidate
/// component of another in NNLS (`0.05^2 = 0.25 %` of target energy).
const NEIGHBOR_MIN: f64 = 0.05;

/// Minimum spectral upper bound before searching ±1..2 frame codec/resampler phase
/// shifts in `FitCache`. Mixes in osu! start from frame 0, so large onset shifts only
/// occur between copies (already handled in deduplication).
const LAG_SHIFT_MIN_SPEC: f64 = 0.25;
const LAG_SHIFT_MIN_CORR: f64 = 0.20;
const LAG_SHIFT_MIN_GAIN: f64 = 0.05;

fn has_hard_clipping(buf: &AudioBuffer) -> bool {
    let ch = buf.channels.max(1) as usize;
    let frames = buf.frames();
    let mut consecutive_pairs = 0usize;
    let mut flat_full = 0usize;
    for c in 0..ch {
        let mut prev_full = false;
        for f in 0..frames {
            let v = buf.samples[f * ch + c].abs();
            let full = v >= 0.999;
            if v >= 0.9995 {
                flat_full += 1;
            }
            if full && prev_full {
                consecutive_pairs += 1;
            }
            prev_full = full;
        }
    }
    consecutive_pairs >= 8 || flat_full >= 32
}

fn prepare(buf: &AudioBuffer) -> Result<Option<Signal>, resample::ResampleError> {
    if buf.samples.iter().any(|s| !s.is_finite()) {
        return Ok(None);
    }
    let orig_peak = buf.peak();
    let clipped = has_hard_clipping(buf);
    let mut x = resample::resample(&buf.with_channels(2), ANALYSIS_RATE)?.samples;
    x.truncate(MAX_SECONDS * ANALYSIS_RATE as usize * 2);
    let peak = x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if !peak.is_finite() || peak <= 0.0 {
        return Ok(None);
    }
    let frames = x.len() / 2;
    let frame_abs = |f: usize| x[f * 2].abs().max(x[f * 2 + 1].abs());
    let onset = (0..frames)
        .position(|f| frame_abs(f) >= peak * 0.1)
        .unwrap_or(0);
    let end = (0..frames)
        .rposition(|f| frame_abs(f) >= peak * 1e-3)
        .unwrap_or(0);
    // Drop trailing near-silence past `end` so short hitsounds padded with seconds of
    // zeros don't bloat dot products or FFT lengths.
    x.truncate((end + 1 + 16).min(frames) * 2);
    let energy = dot(&x, &x, 0);
    if !energy.is_finite() || energy < 1e-9 {
        return Ok(None);
    }
    Ok(Some(Signal {
        x,
        energy,
        orig_peak,
        onset,
        end,
        clipped,
        spec: [0.0; SPEC_BANDS],
    }))
}

/// Iterative in-place radix-2 Cooley–Tukey FFT on complex `(re, im)` pairs.
fn fft_in_place(buf: &mut [(f32, f32)]) {
    let n = buf.len();
    debug_assert!(n.is_power_of_two());
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            buf.swap(i, j);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle = -std::f64::consts::TAU / len as f64;
        let (w_sin, w_cos) = angle.sin_cos();
        let (wlen_re, wlen_im) = (w_cos as f32, w_sin as f32);
        for chunk in buf.chunks_exact_mut(len) {
            let (mut w_re, mut w_im) = (1.0f32, 0.0f32);
            for k in 0..half {
                let (u_re, u_im) = chunk[k];
                let (v_re, v_im) = chunk[k + half];
                let t_re = v_re * w_re - v_im * w_im;
                let t_im = v_re * w_im + v_im * w_re;
                chunk[k] = (u_re + t_re, u_im + t_im);
                chunk[k + half] = (u_re - t_re, u_im - t_im);
                let next_re = w_re * wlen_re - w_im * wlen_im;
                let next_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
                w_im = next_im;
            }
        }
        len <<= 1;
    }
}

/// Builds a [`SPEC_BANDS`]-bin partition of `0..=half` (finer at musical low/mid
/// frequencies so different pitches separate cleanly, coarser in upper treble).
fn spec_band_edges(half: usize) -> [usize; SPEC_BANDS + 1] {
    let total = half + 1;
    let mut edges = [0usize; SPEC_BANDS + 1];
    let log_max = (total as f64).ln();
    for b in 1..SPEC_BANDS {
        let frac = b as f64 / SPEC_BANDS as f64;
        // Blend linear and log spacing so low bins get ~1-bin resolution while covering
        // the full spectrum up to Nyquist.
        let pos = ((0.2 * frac * total as f64) + 0.8 * (frac * log_max).exp()).round() as usize;
        edges[b] = pos.clamp(edges[b - 1], total);
    }
    edges[SPEC_BANDS] = total;
    edges
}

/// Computes `sig.spec` via a single complex FFT of length `fft_len` (`L[n] + i R[n]`).
fn compute_spec(sig: &mut Signal, fft_len: usize, edges: &[usize; SPEC_BANDS + 1]) {
    let frames = (sig.x.len() / 2).min(fft_len);
    let mut buf = vec![(0.0f32, 0.0f32); fft_len];
    for (f, slot) in buf.iter_mut().enumerate().take(frames) {
        *slot = (sig.x[f * 2], sig.x[f * 2 + 1]);
    }
    fft_in_place(&mut buf);
    let half = fft_len / 2;
    let mut power = [0.0f64; SPEC_BANDS];
    let mut total = 0.0f64;
    for b in 0..SPEC_BANDS {
        let mut p = 0.0f64;
        for k in edges[b]..edges[b + 1] {
            let (re, im) = buf[k];
            let mut pk = f64::from(re) * f64::from(re) + f64::from(im) * f64::from(im);
            if k > 0 && k < half {
                let (mre, mim) = buf[fft_len - k];
                pk += f64::from(mre) * f64::from(mre) + f64::from(mim) * f64::from(mim);
            }
            p += pk;
        }
        power[b] = p;
        total += p;
    }
    let inv = 1.0 / total.max(1e-30);
    for (dst, &p) in sig.spec.iter_mut().zip(&power) {
        *dst = (p * inv).sqrt() as f32;
    }
}

#[inline]
fn spec_dot(a: &[f32; SPEC_BANDS], b: &[f32; SPEC_BANDS]) -> f64 {
    let mut acc = 0.0f32;
    for k in 0..SPEC_BANDS {
        acc += a[k] * b[k];
    }
    f64::from(acc)
}

fn worker_count(items: usize) -> usize {
    if items < 8 {
        return 1;
    }
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(items)
}

/// Σ a[f] · b[f − lag] over stereo frames both have.
fn dot(a: &[f32], b: &[f32], lag: isize) -> f64 {
    let a_frames = a.len() / 2;
    let b_frames = b.len() / 2;
    let start = lag.max(0) as usize;
    let end = (a_frames as isize).min(b_frames as isize + lag).max(0) as usize;
    if start >= end {
        return 0.0;
    }
    let b_start = (start as isize - lag) as usize;
    let len = (end - start) * 2;
    let sa = &a[start * 2..start * 2 + len];
    let sb = &b[b_start * 2..b_start * 2 + len];
    // Chunked f32 accumulation into f64 auto-vectorises cleanly while avoiding drift.
    let mut sum = 0.0f64;
    let (ca, ra) = sa.as_chunks::<64>();
    let (cb, rb) = sb.as_chunks::<64>();
    for (xa, xb) in ca.iter().zip(cb.iter()) {
        let mut acc = 0.0f32;
        for k in 0..64 {
            acc += xa[k] * xb[k];
        }
        sum += f64::from(acc);
    }
    let mut tail = 0.0f32;
    for (&va, &vb) in ra.iter().zip(rb) {
        tail += va * vb;
    }
    sum + f64::from(tail)
}

/// The frame lag at which `b` best lines up with `a`, and the normalised correlation there.
/// Tests a small refinement window around 0 and around the onset difference so 1–2 frame
/// resampling or codec phase shifts are caught even when both onsets sit at frame 0.
fn best_lag(a: &Signal, b: &Signal, max_lag: isize) -> (isize, f64) {
    let d0 = dot(&a.x, &b.x, 0);
    best_lag_with_zero(a, b, max_lag, d0)
}

fn best_lag_with_zero(a: &Signal, b: &Signal, max_lag: isize, d0: f64) -> (isize, f64) {
    let norm = (a.energy * b.energy).sqrt().max(1e-30);
    let onset = a.onset as isize - b.onset as isize;
    let mut candidates = [0isize; 10];
    let mut count = 0usize;
    for l in -2isize..=2 {
        if l != 0 && l.abs() <= max_lag {
            candidates[count] = l;
            count += 1;
        }
    }
    if onset != 0 {
        for l in onset - 2..=onset + 2 {
            if l != 0 && l.abs() <= max_lag && !candidates[..count].contains(&l) {
                candidates[count] = l;
                count += 1;
            }
        }
    }
    let mut best = (0isize, d0 / norm);
    for &lag in &candidates[..count] {
        let c = dot(&a.x, &b.x, lag) / norm;
        if c > best.1 {
            best = (lag, c);
        }
    }
    best
}

/// Maximum passive variables allowed to enter NNLS for one target. No real osu! mix
/// combines more than a handful of simultaneous channels on one slot; capping the active
/// set keeps large keysound sets from overfitting unresolved chords with a dozen faint
/// unrelated notes.
const MAX_NNLS_PASSIVE: usize = 10;

/// Lawson–Hanson non-negative least squares with lazy Gram columns: minimises
/// `‖A x − y‖²` with `x ≥ 0`, computing column `j` of `G = AᵀA` only when `j` enters
/// the passive set.
fn nnls_lazy(
    diag: &[f64],
    b: &[f64],
    mut gram_col: impl FnMut(usize) -> Vec<f64>,
) -> (Vec<f64>, Vec<Option<Vec<f64>>>) {
    let n = b.len();
    let mut x = vec![0.0; n];
    let mut cols: Vec<Option<Vec<f64>>> = vec![None; n];
    if n == 0 {
        return (x, cols);
    }
    let scale = diag.iter().copied().fold(0.0f64, f64::max).max(1e-30);
    let tol = 1e-10 * scale;
    let mut passive = vec![false; n];
    let mut passive_list: Vec<usize> = Vec::new();
    // Variables whose addition made the passive submatrix singular or degenerate;
    // cleared whenever the passive set makes real progress so the outer loop never spins.
    let mut blocked = vec![false; n];
    let mut w = vec![0.0; n];
    for _ in 0..(3 * n + 10).min(MAX_NNLS_PASSIVE * 4 + 10) {
        if passive_list.len() >= MAX_NNLS_PASSIVE {
            break;
        }
        w.copy_from_slice(b);
        for &j in &passive_list {
            let xj = x[j];
            if xj != 0.0
                && let Some(col) = &cols[j]
            {
                for i in 0..n {
                    w[i] -= col[i] * xj;
                }
            }
        }
        let Some(j) = (0..n)
            .filter(|&i| !passive[i] && !blocked[i] && w[i].is_finite() && w[i] > tol)
            .max_by(|&p, &q| w[p].total_cmp(&w[q]))
        else {
            break;
        };
        if cols[j].is_none() {
            cols[j] = Some(gram_col(j));
        }
        passive[j] = true;
        passive_list.push(j);
        let mut progressed = false;
        for _ in 0..=passive_list.len() {
            let k_len = passive_list.len();
            let mut sub = vec![vec![0.0; k_len]; k_len];
            let mut rhs = vec![0.0; k_len];
            for (r_idx, &r) in passive_list.iter().enumerate() {
                rhs[r_idx] = b[r];
                for (c_idx, &c) in passive_list.iter().enumerate() {
                    sub[r_idx][c_idx] = cols[c].as_ref().expect("passive col")[r];
                }
            }
            let Some(zp) = solve(sub, rhs).filter(|v| v.iter().all(|s| s.is_finite())) else {
                passive[j] = false;
                passive_list.retain(|&idx| idx != j);
                blocked[j] = true;
                break;
            };
            if zp.iter().all(|&v| v > 0.0) {
                x.fill(0.0);
                for (&i, &v) in passive_list.iter().zip(&zp) {
                    x[i] = v;
                }
                progressed = true;
                break;
            }
            let alpha = passive_list
                .iter()
                .zip(&zp)
                .filter(|&(_, &zv)| zv <= 0.0)
                .filter_map(|(&i, &zv)| {
                    let denom = x[i] - zv;
                    (denom > 0.0).then_some(x[i] / denom)
                })
                .fold(f64::INFINITY, f64::min);
            if !alpha.is_finite() || alpha <= 0.0 {
                // Degenerate zero step (e.g. newly entered `j` solved to `z[j] <= 0`):
                // block `j` so the outer loop cannot cycle on it.
                passive[j] = false;
                passive_list.retain(|&idx| idx != j);
                x[j] = 0.0;
                blocked[j] = true;
                break;
            }
            progressed = true;
            for (&i, &zv) in passive_list.iter().zip(&zp) {
                x[i] += alpha * (zv - x[i]);
            }
            passive_list.retain(|&i| {
                if x[i] <= 1e-12 {
                    passive[i] = false;
                    x[i] = 0.0;
                    false
                } else {
                    true
                }
            });
        }
        if progressed {
            blocked.fill(false);
        }
    }
    (x, cols)
}

/// Lawson–Hanson non-negative least squares on the normal equations: minimises
/// ‖A x − y‖² with x ≥ 0, given G = AᵀA and b = Aᵀy.
#[cfg(test)]
fn nnls(g: &[Vec<f64>], b: &[f64]) -> Vec<f64> {
    let diag: Vec<f64> = (0..b.len()).map(|i| g[i][i]).collect();
    nnls_lazy(&diag, b, |j| (0..b.len()).map(|i| g[i][j]).collect()).0
}

/// Solves `m z = r` by Gaussian elimination with partial pivoting; `None` if singular.
fn solve(mut m: Vec<Vec<f64>>, mut r: Vec<f64>) -> Option<Vec<f64>> {
    let n = r.len();
    let scale = (0..n)
        .map(|i| m[i][i].abs())
        .fold(0.0f64, f64::max)
        .max(1e-30);
    for col in 0..n {
        let pivot = (col..n).max_by(|&a, &b| m[a][col].abs().total_cmp(&m[b][col].abs()))?;
        if m[pivot][col].abs() <= 1e-12 * scale {
            return None;
        }
        m.swap(col, pivot);
        r.swap(col, pivot);
        let (top, rest) = m.split_at_mut(col + 1);
        let pivot_row = &top[col];
        for (offset, row) in rest.iter_mut().enumerate() {
            let f = row[col] / pivot_row[col];
            if f != 0.0 {
                for (v, p) in row[col..].iter_mut().zip(&pivot_row[col..]) {
                    *v -= f * p;
                }
                r[col + 1 + offset] -= f * r[col];
            }
        }
    }
    let mut z = vec![0.0; n];
    for row in (0..n).rev() {
        let s: f64 = (row + 1..n).map(|k| m[row][k] * z[k]).sum();
        z[row] = (r[row] - s) / m[row][row];
    }
    Some(z)
}

/// Precomputed pairwise lag/dot tables and sparse candidate graph for [`fit`].
struct FitCache {
    /// Zero-lag Gram matrix `gram0[i][j] = dot(signals[i], signals[j], 0)` for pairs
    /// whose spectral bound passes [`SPEC_NEIGHBOR_MIN`]; `None` otherwise (computed on
    /// demand in the rare case two unrelated sounds are paired).
    gram0: Vec<Vec<f64>>,
    /// Best frame lag aligning `signals[s]` to `signals[t]`.
    pair_lag: Vec<Vec<isize>>,
    /// Unmasked dot product `dot(signals[t], signals[s], pair_lag[t][s])`.
    pair_dot: Vec<Vec<f64>>,
    /// Sparse candidate sources for each target `t` (sorted by sound index): sounds whose
    /// spectral upper bound and aligned correlation can contribute to fitting `t`.
    candidates: Vec<Vec<usize>>,
    /// Reverse of `candidates`: targets `t` that have `s` in `candidates[t]`.
    rev_candidates: Vec<Vec<usize>>,
    /// Per-signal clipped frame indices (only when hard-clipped and masking drops < 25 %
    /// of energy, so brickwall-limited solo drums keep their attacks).
    masked_frames: Vec<Option<(Vec<usize>, f64)>>,
}

impl FitCache {
    fn new(signals: &[&Signal], max_lag: isize) -> Self {
        let n = signals.len();
        let masked_frames: Vec<Option<(Vec<usize>, f64)>> = signals
            .iter()
            .map(|y| {
                if !y.clipped {
                    return None;
                }
                let peak = y.x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                // Cap at 1.0 so sinc overshoot from resampling a hard-clipped ±1.0 flat-top
                // cannot push the mask threshold above 1.0 and miss the clipped plateau.
                let thresh = peak.min(1.0) * 0.99;
                let frames = y.x.len() / 2;
                let mut masked = Vec::new();
                let mut masked_energy = 0.0f64;
                for f in 0..frames {
                    let (l, r) = (y.x[f * 2], y.x[f * 2 + 1]);
                    if l.abs().max(r.abs()) >= thresh {
                        masked.push(f);
                        masked_energy += f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r);
                    }
                }
                let kept_energy = (y.energy - masked_energy).max(0.0);
                (!masked.is_empty() && kept_energy >= y.energy * 0.75)
                    .then_some((masked, kept_energy))
            })
            .collect();

        // Compute upper-triangle (gram0, pair_lag, pair_dot) in parallel, skipping pairs
        // whose spectral upper bound is below `SPEC_NEIGHBOR_MIN`.
        let threads = worker_count(n);
        let rows: Vec<Vec<(usize, f64, isize, f64)>> = if threads <= 1 {
            (0..n)
                .map(|t| compute_cache_row(signals, t, max_lag))
                .collect()
        } else {
            let chunk = n.div_ceil(threads);
            let mut out = vec![Vec::new(); n];
            std::thread::scope(|s| {
                let mut handles = Vec::new();
                for start in (0..n).step_by(chunk) {
                    let end = (start + chunk).min(n);
                    handles.push(s.spawn(move || {
                        (start..end)
                            .map(|t| (t, compute_cache_row(signals, t, max_lag)))
                            .collect::<Vec<_>>()
                    }));
                }
                for h in handles {
                    for (t, row) in h.join().expect("fit cache worker") {
                        out[t] = row;
                    }
                }
            });
            out
        };

        let mut gram0 = vec![vec![0.0; n]; n];
        let mut pair_lag = vec![vec![0isize; n]; n];
        let mut pair_dot = vec![vec![0.0; n]; n];
        let mut candidates = vec![Vec::new(); n];
        let mut rev_candidates = vec![Vec::new(); n];
        for t in 0..n {
            gram0[t][t] = signals[t].energy;
            pair_dot[t][t] = signals[t].energy;
        }
        for (t, row) in rows.into_iter().enumerate() {
            for (s, g0, lag, d) in row {
                gram0[t][s] = g0;
                gram0[s][t] = g0;
                pair_lag[t][s] = lag;
                pair_dot[t][s] = d;
                pair_lag[s][t] = -lag;
                pair_dot[s][t] = d;
                let norm = (signals[t].energy * signals[s].energy).sqrt().max(1e-30);
                let corr = d / norm;
                if corr >= NEIGHBOR_MIN
                    || (masked_frames[t].is_some()
                        && spec_dot(&signals[t].spec, &signals[s].spec) >= NEIGHBOR_MIN)
                {
                    candidates[t].push(s);
                    rev_candidates[s].push(t);
                }
                if corr >= NEIGHBOR_MIN
                    || (masked_frames[s].is_some()
                        && spec_dot(&signals[t].spec, &signals[s].spec) >= NEIGHBOR_MIN)
                {
                    candidates[s].push(t);
                    rev_candidates[t].push(s);
                }
            }
        }
        for list in &mut candidates {
            list.sort_unstable();
        }
        for list in &mut rev_candidates {
            list.sort_unstable();
        }
        Self {
            gram0,
            pair_lag,
            pair_dot,
            candidates,
            rev_candidates,
            masked_frames,
        }
    }
}

fn compute_cache_row(
    signals: &[&Signal],
    t: usize,
    max_lag: isize,
) -> Vec<(usize, f64, isize, f64)> {
    let mut row = Vec::new();
    let st = signals[t];
    for (s, &ss) in signals.iter().enumerate().skip(t + 1) {
        let sb = spec_dot(&st.spec, &ss.spec);
        if sb < 1e-3 {
            continue;
        }
        let g0 = dot(&st.x, &ss.x, 0);
        let norm = (st.energy * ss.energy).sqrt().max(1e-30);
        let corr0 = g0 / norm;
        // Mixes in osu! are built from frame 0; only check ±1..2 frame codec/resampler
        // phase offsets when spectral overlap is substantial, and only adopt a non-zero
        // lag when it genuinely beats lag 0.
        let (lag, d) = if sb >= LAG_SHIFT_MIN_SPEC && max_lag > 0 {
            let mut best = (0isize, corr0);
            for l in [-2isize, -1, 1, 2] {
                if l.abs() <= max_lag {
                    let c = dot(&st.x, &ss.x, l) / norm;
                    if c > best.1 {
                        best = (l, c);
                    }
                }
            }
            if best.0 != 0 && best.1 >= LAG_SHIFT_MIN_CORR && best.1 > corr0 + LAG_SHIFT_MIN_GAIN {
                (best.0, best.1 * norm)
            } else {
                (0, g0)
            }
        } else {
            (0, g0)
        };
        row.push((s, g0, lag, d));
    }
    row
}

/// Fits `target` from `sources` (indices into `signals`), restricting to `cache.candidates[target]`.
/// Returns `(active_sources, gains, residual)` where `gains` corresponds to `active_sources`.
fn fit_sparse(
    signals: &[&Signal],
    target: usize,
    sources: &[usize],
    cache: &FitCache,
) -> (Vec<usize>, Vec<f64>, f64) {
    let y = signals[target];
    let cands = &cache.candidates[target];
    if sources.is_empty() || cands.is_empty() {
        return (Vec::new(), Vec::new(), 1.0);
    }
    // Keep only sources that are in `candidates[target]` (both sorted or small).
    let active: Vec<usize> = sources
        .iter()
        .copied()
        .filter(|s| cands.binary_search(s).is_ok())
        .collect();
    if active.is_empty() {
        return (Vec::new(), Vec::new(), 1.0);
    }
    // A hard-clipped mix lost its peaks; fitting them would blame the parts.
    let mask_entry = cache.masked_frames[target].as_ref();
    let masked = mask_entry.map(|(m, _)| m.as_slice());
    let lags: Vec<isize> = active.iter().map(|&s| cache.pair_lag[target][s]).collect();
    let b: Vec<f64> = active
        .iter()
        .zip(&lags)
        .map(|(&s, &lag)| {
            let mut d = cache.pair_dot[target][s];
            if let Some(frames) = masked {
                let sx = &signals[s].x;
                let s_frames = sx.len() / 2;
                for &f in frames {
                    let sf = f as isize - lag;
                    if sf >= 0 && (sf as usize) < s_frames {
                        let yi = f * 2;
                        let si = sf as usize * 2;
                        d -= f64::from(y.x[yi]) * f64::from(sx[si])
                            + f64::from(y.x[yi + 1]) * f64::from(sx[si + 1]);
                    }
                }
            }
            d
        })
        .collect();
    let n = active.len();
    let diag: Vec<f64> = (0..n)
        .map(|i| {
            let mut v = signals[active[i]].energy;
            if let Some(frames) = masked {
                let si = &signals[active[i]].x;
                let fi_len = si.len() / 2;
                for &f in frames {
                    let ii = f as isize - lags[i];
                    if ii >= 0 && (ii as usize) < fi_len {
                        let a = ii as usize * 2;
                        v -= f64::from(si[a]) * f64::from(si[a])
                            + f64::from(si[a + 1]) * f64::from(si[a + 1]);
                    }
                }
            }
            v.max(0.0)
        })
        .collect();
    let (x, cols) = nnls_lazy(&diag, &b, |j| {
        let sj_idx = active[j];
        let sj = signals[sj_idx];
        let lag_j = lags[j];
        (0..n)
            .map(|i| {
                if i == j {
                    return diag[j];
                }
                let si_idx = active[i];
                let si = signals[si_idx];
                let mut v = if lags[i] == lag_j {
                    cache.gram0[si_idx][sj_idx]
                } else if spec_dot(&si.spec, &sj.spec) < 1e-4 {
                    0.0
                } else {
                    dot(&si.x, &sj.x, lag_j - lags[i])
                };
                if let Some(frames) = masked {
                    let (fi_len, fj_len) = (si.x.len() / 2, sj.x.len() / 2);
                    for &f in frames {
                        let ii = f as isize - lags[i];
                        let jj = f as isize - lag_j;
                        if ii >= 0 && (ii as usize) < fi_len && jj >= 0 && (jj as usize) < fj_len {
                            let a = ii as usize * 2;
                            let b_idx = jj as usize * 2;
                            v -= f64::from(si.x[a]) * f64::from(sj.x[b_idx])
                                + f64::from(si.x[a + 1]) * f64::from(sj.x[b_idx + 1]);
                        }
                    }
                }
                v
            })
            .collect()
    });
    let yy = mask_entry.map_or(y.energy, |&(_, e)| e).max(1e-30);
    let xb: f64 = x.iter().zip(&b).map(|(a, b)| a * b).sum();
    let mut xgx = 0.0f64;
    for j in 0..n {
        if x[j] != 0.0
            && let Some(col) = &cols[j]
        {
            let mut row_sum = 0.0f64;
            for i in 0..n {
                if x[i] != 0.0 {
                    row_sum += x[i] * col[i];
                }
            }
            xgx += row_sum * x[j];
        }
    }
    let residual = ((yy - 2.0 * xb + xgx) / yy).clamp(0.0, 1.0);
    (active, x, residual)
}

/// Fits `target` from `sources`, dropping components below `min_gain` of the loudest and
/// refitting on the kept ones. This prevents dozens of tiny unrelated gains from
/// overfitting a real part in a large sound set.
fn fit_pruned(
    signals: &[&Signal],
    target: usize,
    sources: &[usize],
    min_gain: f64,
    cache: &FitCache,
) -> (Vec<usize>, Vec<f64>, f64) {
    let (active, gains, residual) = fit_sparse(signals, target, sources, cache);
    let loudest = gains.iter().copied().fold(0.0f64, f64::max);
    let kept: Vec<usize> = active
        .iter()
        .zip(&gains)
        .filter(|&(_, &g)| loudest > 0.0 && g >= min_gain * loudest)
        .map(|(&p, _)| p)
        .collect();
    if kept.len() == active.len() {
        return (kept, gains, residual);
    }
    if kept.is_empty() {
        return (Vec::new(), Vec::new(), 1.0);
    }
    let (kept_final, gains, residual) = fit_sparse(signals, target, &kept, cache);
    (kept_final, gains, residual)
}

/// Whether `file` is the sound `reference` is, by the test [`analyse`] groups copies
/// with, and if so its gain against it. Matching an import's parts with the open
/// project's channels uses it (hitsound-import.md §13.4).
pub fn same_sound(
    file: &AudioBuffer,
    reference: &AudioBuffer,
    settings: &Settings,
) -> Result<Option<f32>, resample::ResampleError> {
    let (Some(x), Some(r)) = (prepare(file)?, prepare(reference)?) else {
        return Ok(None);
    };
    let max_lag = (settings.max_lag_ms * f64::from(ANALYSIS_RATE) / 1000.0).round() as isize;
    let (lx, lr) = ((x.end - x.onset) as f64, (r.end - r.onset) as f64);
    if (lx - lr).abs() > 0.2 * lx.max(lr) + max_lag as f64 {
        return Ok(None);
    }
    let (lag, correlation) = best_lag(&x, &r, max_lag);
    Ok((correlation >= settings.same_sound)
        .then(|| (dot(&x.x, &r.x, lag) / r.energy.max(1e-30)) as f32))
}

/// Finds the sounds, parts and mixes among `inputs` (hitsound-import.md §13.3).
pub fn analyse(
    inputs: &[AudioBuffer],
    settings: &Settings,
) -> Result<Analysis, resample::ResampleError> {
    let max_lag = (settings.max_lag_ms * f64::from(ANALYSIS_RATE) / 1000.0)
        .max(0.0)
        .round() as isize;

    let mut prepared = prepare_all(inputs)?;
    let live: Vec<usize> = (0..inputs.len())
        .filter(|&i| prepared[i].is_some())
        .collect();
    let max_frames = live
        .iter()
        .map(|&i| prepared[i].as_ref().unwrap().x.len() / 2)
        .max()
        .unwrap_or(0);
    let fft_len = (max_frames + max_lag as usize).next_power_of_two().max(512);
    measure_spectra(&mut prepared, live.len(), fft_len);
    let groups = group_copies(&prepared, &live, max_lag, settings.same_sound);
    let reference: Vec<usize> = groups
        .iter()
        .map(|g| {
            *g.iter()
                .max_by(|&&a, &&b| {
                    prepared[a]
                        .as_ref()
                        .unwrap()
                        .energy
                        .total_cmp(&prepared[b].as_ref().unwrap().energy)
                })
                .unwrap()
        })
        .collect();
    let files = file_sounds(&prepared, &groups, &reference, max_lag);

    let signals: Vec<&Signal> = reference
        .iter()
        .map(|&r| prepared[r].as_ref().unwrap())
        .collect();
    let cache = FitCache::new(&signals, max_lag);
    let parts = find_parts(&signals, &cache, settings);
    let kinds: Vec<SoundKind> = (0..signals.len())
        .map(|t| sound_kind(&signals, &cache, settings, &parts, t))
        .collect();
    let sounds = groups
        .into_iter()
        .zip(reference)
        .zip(kinds)
        .map(|((files, reference), kind)| Sound {
            reference,
            files,
            kind,
        })
        .collect();
    Ok(Analysis { files, sounds })
}

/// Resamples and trims every input, on several threads when there are many.
fn prepare_all(inputs: &[AudioBuffer]) -> Result<Vec<Option<Signal>>, resample::ResampleError> {
    let threads = worker_count(inputs.len());
    if threads <= 1 {
        inputs.iter().map(prepare).collect()
    } else {
        let chunk = inputs.len().div_ceil(threads);
        let mut results: Vec<Result<Option<Signal>, resample::ResampleError>> =
            (0..inputs.len()).map(|_| Ok(None)).collect();
        std::thread::scope(|s| {
            let mut handles = Vec::new();
            for (idx, slice) in inputs.chunks(chunk).enumerate() {
                let offset = idx * chunk;
                handles.push(s.spawn(move || {
                    slice
                        .iter()
                        .enumerate()
                        .map(|(k, buf)| (offset + k, prepare(buf)))
                        .collect::<Vec<_>>()
                }));
            }
            for h in handles {
                for (i, res) in h.join().expect("prepare worker") {
                    results[i] = res;
                }
            }
        });
        results.into_iter().collect()
    }
}

/// Gives every signal its exact Parseval band energies, which [`group_copies`] compares
/// before it compares sound. `live` is how many of them there are.
fn measure_spectra(prepared: &mut [Option<Signal>], live: usize, fft_len: usize) {
    let edges = spec_band_edges(fft_len / 2);
    if live == 0 {
        return;
    }
    let threads = worker_count(live);
    if threads <= 1 {
        for sig in prepared.iter_mut().flatten() {
            compute_spec(sig, fft_len, &edges);
        }
    } else {
        let chunk = prepared.len().div_ceil(threads);
        std::thread::scope(|s| {
            for slice in prepared.chunks_mut(chunk) {
                s.spawn(move || {
                    for sig in slice.iter_mut().flatten() {
                        compute_spec(sig, fft_len, &edges);
                    }
                });
            }
        });
    }
}

/// Puts inputs that are the same sound into one group. The band energies bound how alike
/// two signals can be, so pairs that can't match are skipped at once and none is missed.
fn group_copies(
    prepared: &[Option<Signal>],
    live: &[usize],
    max_lag: isize,
    same_sound: f64,
) -> Vec<Vec<usize>> {
    let mut root: Vec<usize> = (0..prepared.len()).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    let spec_thresh = same_sound - 1e-3;
    for (k, &i) in live.iter().enumerate() {
        for &j in &live[k + 1..] {
            if find(&mut root, i) == find(&mut root, j) {
                continue;
            }
            let (a, b) = (prepared[i].as_ref().unwrap(), prepared[j].as_ref().unwrap());
            let (la, lb) = ((a.end - a.onset) as f64, (b.end - b.onset) as f64);
            if (la - lb).abs() > 0.2 * la.max(lb) + max_lag as f64 {
                continue;
            }
            if spec_dot(&a.spec, &b.spec) < spec_thresh {
                continue;
            }
            if best_lag(a, b, max_lag).1 >= same_sound {
                let (ra, rb) = (find(&mut root, i), find(&mut root, j));
                root[ra.max(rb)] = ra.min(rb);
            }
        }
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut group_of = vec![usize::MAX; prepared.len()];
    for &i in live {
        let r = find(&mut root, i);
        if group_of[r] == usize::MAX {
            group_of[r] = groups.len();
            groups.push(Vec::new());
        }
        group_of[i] = group_of[r];
        groups[group_of[r]].push(i);
    }
    groups
}

/// Which sound each file is, and its gain against that sound's reference.
fn file_sounds(
    prepared: &[Option<Signal>],
    groups: &[Vec<usize>],
    reference: &[usize],
    max_lag: isize,
) -> Vec<Option<FileSound>> {
    let mut files: Vec<Option<FileSound>> = vec![None; prepared.len()];
    for (s, g) in groups.iter().enumerate() {
        let r = prepared[reference[s]].as_ref().unwrap();
        for &f in g {
            if f == reference[s] {
                files[f] = Some(FileSound {
                    sound: s,
                    gain: 1.0,
                });
                continue;
            }
            let x = prepared[f].as_ref().unwrap();
            let lag = best_lag(x, r, max_lag).0;
            let gain = (dot(&x.x, &r.x, lag) / r.energy.max(1e-30)).max(0.0);
            files[f] = Some(FileSound {
                sound: s,
                gain: gain as f32,
            });
        }
    }
    files
}

/// The sounds that the others are made of.
struct Parts {
    is_part: Vec<bool>,
    /// What the best fit of each sound from all the others left over.
    first: Vec<f64>,
    /// For a sound that became a part later, what the parts before it left over. If they
    /// explained some of its energy, it holds a sound that is never heard alone.
    joined: Vec<Option<f64>>,
}

/// The best fit so far of every sound that isn't a part, from the parts.
struct Fits {
    kept: Vec<Vec<usize>>,
    gains: Vec<Vec<f64>>,
    residual: Vec<f64>,
}

/// Finds the smallest set of sounds that every other sound is a fit of. Sounds nothing
/// else fits are parts for certain.
///
/// Incremental greedy selection: maintain each non-part's current exact fit
/// `(kept_parts, gains, residual)` against `parts`. Scoring a candidate `c` against
/// an unexplained target `t` first checks the KKT gradient `dot(e_t, s_c) > 0` in O(k)
/// and then fits only `kept_parts[t] ∪ {c}` (typically 1–6 variables instead of all
/// parts). Whenever a winner `c` joins `parts`, affected targets are refitted exactly
/// against all `parts`.
fn find_parts(signals: &[&Signal], cache: &FitCache, settings: &Settings) -> Parts {
    let n = signals.len();
    let tau = settings.max_residual;
    let first = fit_from_all_others(signals, cache, settings);
    let mut is_part: Vec<bool> = first.iter().map(|&r| r > tau).collect();
    let mut joined: Vec<Option<f64>> = vec![None; n];
    let mut parts: Vec<usize> = (0..n).filter(|&p| is_part[p]).collect();
    let mut fits = fit_from_parts(signals, cache, settings, &is_part, &parts);
    let mut is_unexplained: Vec<bool> = (0..n)
        .map(|t| !is_part[t] && fits.residual[t] > tau)
        .collect();
    let mut cached_delta: Vec<Option<(usize, f64)>> = vec![None; n];
    let mut dirty: Vec<usize> = (0..n).filter(|&c| is_unexplained[c]).collect();

    loop {
        if !dirty.is_empty() {
            let to_eval: Vec<usize> = dirty.drain(..).filter(|&c| is_unexplained[c]).collect();
            let eval_one = |c: usize| score(signals, cache, settings, &fits, &is_unexplained, c);
            let threads = worker_count(to_eval.len());
            if threads <= 1 {
                for c in to_eval {
                    cached_delta[c] = Some(eval_one(c));
                }
            } else {
                let chunk = to_eval.len().div_ceil(threads);
                std::thread::scope(|s| {
                    let mut handles = Vec::new();
                    for slice in to_eval.chunks(chunk) {
                        handles.push(s.spawn(move || {
                            slice.iter().map(|&c| (c, eval_one(c))).collect::<Vec<_>>()
                        }));
                    }
                    for h in handles {
                        for (c, delta) in h.join().expect("greedy score worker") {
                            cached_delta[c] = Some(delta);
                        }
                    }
                });
            }
        }
        // Pick the unexplained candidate leaving the fewest unexplained, then lowest
        // total residual, then lowest index (exact same tie-break as before).
        let best = (0..n).filter(|&c| is_unexplained[c]).min_by(|&a, &b| {
            let (ra, da) = cached_delta[a].expect("computed");
            let (rb, db) = cached_delta[b].expect("computed");
            rb.cmp(&ra)
                .then((da - fits.residual[a]).total_cmp(&(db - fits.residual[b])))
                .then(a.cmp(&b))
        });
        let Some(c) = best else {
            break;
        };
        joined[c] = Some(fits.residual[c]);
        is_part[c] = true;
        is_unexplained[c] = false;
        cached_delta[c] = None;
        let insert_pos = parts.binary_search(&c).unwrap_err();
        parts.insert(insert_pos, c);

        // Only targets with `c` in `candidates[t]` can change residual when `c` joins.
        let mut changed_targets = vec![c];
        for &t in &cache.rev_candidates[c] {
            if !is_unexplained[t] {
                continue;
            }
            let (k, g, new_r) = fit_against_parts(signals, cache, settings, t, &parts);
            if (new_r - fits.residual[t]).abs() > 1e-12 || new_r <= tau || k != fits.kept[t] {
                fits.kept[t] = k;
                fits.gains[t] = g;
                fits.residual[t] = new_r;
                if new_r <= tau {
                    is_unexplained[t] = false;
                    cached_delta[t] = None;
                }
                changed_targets.push(t);
            }
        }
        // Only unexplained candidates whose `rev_candidates` touch a changed target need
        // rescoring.
        let mut marked_dirty = vec![false; n];
        for t in changed_targets {
            for &cand in &cache.candidates[t] {
                if is_unexplained[cand] && !marked_dirty[cand] {
                    marked_dirty[cand] = true;
                    dirty.push(cand);
                }
            }
        }
    }
    Parts {
        is_part,
        first,
        joined,
    }
}

/// What the best fit of each sound from all the others leaves over.
fn fit_from_all_others(signals: &[&Signal], cache: &FitCache, settings: &Settings) -> Vec<f64> {
    let n = signals.len();
    let threads = worker_count(n);
    if threads <= 1 {
        (0..n)
            .map(|t| {
                let cands = &cache.candidates[t];
                fit_pruned(signals, t, cands, settings.min_gain, cache).2
            })
            .collect()
    } else {
        let chunk = n.div_ceil(threads);
        let mut out = vec![1.0f64; n];
        std::thread::scope(|s| {
            let mut handles = Vec::new();
            for start in (0..n).step_by(chunk) {
                let end = (start + chunk).min(n);
                handles.push(s.spawn(move || {
                    (start..end)
                        .map(|t| {
                            let cands = &cache.candidates[t];
                            (t, fit_pruned(signals, t, cands, settings.min_gain, cache).2)
                        })
                        .collect::<Vec<_>>()
                }));
            }
            for h in handles {
                for (t, r) in h.join().expect("first fit worker") {
                    out[t] = r;
                }
            }
        });
        out
    }
}

/// Fits sound `t` from the parts: which it holds, their gains, and what is left over.
fn fit_against_parts(
    signals: &[&Signal],
    cache: &FitCache,
    settings: &Settings,
    t: usize,
    parts: &[usize],
) -> (Vec<usize>, Vec<f64>, f64) {
    let cands = &cache.candidates[t];
    let active: Vec<usize> = cands
        .iter()
        .copied()
        .filter(|&p| p != t && parts.binary_search(&p).is_ok())
        .collect();
    if active.is_empty() {
        return (Vec::new(), Vec::new(), 1.0);
    }
    fit_pruned(signals, t, &active, settings.min_gain, cache)
}

/// [`fit_against_parts`] for every sound that isn't a part.
fn fit_from_parts(
    signals: &[&Signal],
    cache: &FitCache,
    settings: &Settings,
    is_part: &[bool],
    parts: &[usize],
) -> Fits {
    let n = signals.len();
    let mut cur_kept: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut cur_gains: Vec<Vec<f64>> = vec![Vec::new(); n];
    let mut cur_res: Vec<f64> = vec![0.0; n];
    let non_parts: Vec<usize> = (0..n).filter(|&t| !is_part[t]).collect();
    let threads = worker_count(non_parts.len());
    if threads <= 1 {
        for &t in &non_parts {
            let (k, g, r) = fit_against_parts(signals, cache, settings, t, parts);
            cur_kept[t] = k;
            cur_gains[t] = g;
            cur_res[t] = r;
        }
    } else {
        let chunk = non_parts.len().div_ceil(threads);
        std::thread::scope(|s| {
            let mut handles = Vec::new();
            for slice in non_parts.chunks(chunk) {
                handles.push(s.spawn(move || {
                    slice
                        .iter()
                        .map(|&t| (t, fit_against_parts(signals, cache, settings, t, parts)))
                        .collect::<Vec<_>>()
                }));
            }
            for h in handles {
                for (t, (k, g, r)) in h.join().expect("initial residual worker") {
                    cur_kept[t] = k;
                    cur_gains[t] = g;
                    cur_res[t] = r;
                }
            }
        });
    }
    Fits {
        kept: cur_kept,
        gains: cur_gains,
        residual: cur_res,
    }
}

/// How much making `c` a part would explain: the sounds it would explain fully, and the
/// change in what is left over of all of them.
fn score(
    signals: &[&Signal],
    cache: &FitCache,
    settings: &Settings,
    fits: &Fits,
    is_unexplained: &[bool],
    c: usize,
) -> (usize, f64) {
    let tau = settings.max_residual;
    let mut resolved = 0usize;
    let mut sum_delta = 0.0f64;
    let mut small = Vec::with_capacity(12);
    for &t in &cache.rev_candidates[c] {
        if t == c || !is_unexplained[t] {
            continue;
        }
        // KKT quick check when unmasked and lags match: if `dot(e_t, s_c) <= 0`,
        // `c` cannot enter the NNLS solution and `fits.residual[t]` is unchanged.
        if cache.masked_frames[t].is_none() && cache.pair_lag[t][c] == 0 {
            let mut grad = cache.pair_dot[t][c];
            let mut all_zero_lag = true;
            for (&p, &gp) in fits.kept[t].iter().zip(&fits.gains[t]) {
                if cache.pair_lag[t][p] != 0 {
                    all_zero_lag = false;
                    break;
                }
                grad -= gp * cache.gram0[c][p];
            }
            if all_zero_lag {
                if grad <= 0.0 {
                    continue;
                }
                // Upper bound on energy reduction `grad^2 / E_c`: if adding `c`
                // cannot move residual by even 0.5 %, skip the fit.
                let max_drop = (grad * grad) / (signals[c].energy * signals[t].energy).max(1e-30);
                if max_drop < 0.005 {
                    continue;
                }
            }
        }
        small.clear();
        small.extend_from_slice(&fits.kept[t]);
        small.push(c);
        small.sort_unstable();
        let new_r = fit_pruned(signals, t, &small, settings.min_gain, cache).2;
        let new_r = new_r.min(fits.residual[t]);
        if new_r <= tau {
            resolved += 1;
        }
        sum_delta += new_r - fits.residual[t];
    }
    (resolved, sum_delta)
}

/// Whether sound `t` is a part, a mix of parts, or neither for certain.
fn sound_kind(
    signals: &[&Signal],
    cache: &FitCache,
    settings: &Settings,
    parts: &Parts,
    t: usize,
) -> SoundKind {
    let Parts {
        is_part,
        first,
        joined,
    } = parts;
    if is_part[t] {
        return match joined[t] {
            Some(left) if left < 0.9 => SoundKind::Unresolved {
                residual: left as f32,
            },
            _ => SoundKind::Part {
                residual: first[t] as f32,
            },
        };
    }
    // A mix is fitted again from the parts, without the faint ones.
    let active_parts: Vec<usize> = cache.candidates[t]
        .iter()
        .copied()
        .filter(|&p| p != t && is_part[p])
        .collect();
    let (kept, gains, residual) = fit_pruned(signals, t, &active_parts, settings.min_gain, cache);
    if residual > settings.max_residual {
        return SoundKind::Unresolved {
            residual: residual as f32,
        };
    }
    if kept.len() < 2 {
        // Close to one part but not a copy of it: a sound of its own.
        return SoundKind::Part {
            residual: first[t] as f32,
        };
    }
    let loudest = gains.iter().copied().fold(0.0f64, f64::max).max(1e-30);
    // Only divide out uniform scaling when the mix was clip-normalised (near full
    // scale) or a part sits louder than its solo file; quiet unclipped mixes keep
    // their real gains so volume relative to other slots isn't lost.
    let divisor = if loudest > 1.0 || signals[t].orig_peak >= 0.95 {
        loudest
    } else {
        1.0
    };
    SoundKind::Mix {
        parts: kept
            .iter()
            .zip(&gains)
            .map(|(&p, &g)| (p, (g / divisor) as f32))
            .collect(),
        residual: residual as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offline_mix::mix;

    const RATE: u32 = 44_100;

    /// A synthetic hit: a decaying tone with a noise attack, distinct per seed.
    fn hit(seed: u32, ms: usize, hz: f32, level: f32) -> AudioBuffer {
        let frames = ms * RATE as usize / 1000;
        let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
        let mut noise = move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0
        };
        let decay = 6.0 / frames as f32;
        let mut samples = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let env = (-(i as f32) * decay).exp();
            let tone = (i as f32 * hz * std::f32::consts::TAU / RATE as f32).sin();
            let v = level * env * (0.6 * tone + 0.4 * noise());
            samples.extend([v, v * 0.9]);
        }
        AudioBuffer {
            sample_rate: RATE,
            channels: 2,
            samples,
        }
    }

    fn scaled(buf: &AudioBuffer, gain: f32) -> AudioBuffer {
        AudioBuffer {
            samples: buf.samples.iter().map(|s| s * gain).collect(),
            ..buf.clone()
        }
    }

    fn ogg_round_trip(buf: &AudioBuffer) -> AudioBuffer {
        let frames = buf.frames();
        let mut encoder = vorbis_rs::VorbisEncoderBuilder::new_with_serial(
            std::num::NonZeroU32::new(buf.sample_rate).unwrap(),
            std::num::NonZeroU8::new(2).unwrap(),
            Vec::new(),
            7,
        )
        .build()
        .unwrap();
        let planes: [Vec<f32>; 2] =
            std::array::from_fn(|c| (0..frames).map(|i| buf.samples[i * 2 + c]).collect());
        for block in 0..frames.div_ceil(4096) {
            let range = block * 4096..((block + 1) * 4096).min(frames);
            encoder
                .encode_audio_block([&planes[0][range.clone()], &planes[1][range]])
                .unwrap();
        }
        crate::decode_bytes(encoder.finish().unwrap(), "ogg").unwrap()
    }

    fn analysis(inputs: &[AudioBuffer]) -> Analysis {
        analyse(inputs, &Settings::default()).unwrap()
    }

    fn mix_gains(a: &Analysis, file: usize) -> Vec<(usize, f32)> {
        let mut c = a.composition(file);
        c.sort_by_key(|&(p, _)| p);
        c
    }

    #[test]
    fn a_re_encoded_or_quieter_copy_is_one_sound_with_its_gain() {
        let snare = hit(1, 300, 220.0, 0.5);
        let a = analysis(&[
            snare.clone(),
            ogg_round_trip(&snare),
            scaled(&snare, 0.5),
            hit(2, 300, 900.0, 0.5),
        ]);
        let sound = |i: usize| a.files[i].unwrap().sound;
        assert_eq!(sound(0), sound(1), "an Ogg copy is the same sound");
        assert_eq!(sound(0), sound(2), "a copy at 50 % is the same sound");
        assert_ne!(sound(0), sound(3));
        assert_eq!(a.sounds.len(), 2);
        let gain = a.files[2].unwrap().gain / a.files[0].unwrap().gain;
        assert!((gain - 0.5).abs() < 0.01, "{gain}");
        assert!(a.sounds.iter().all(Sound::is_part));
        let s = Settings::default();
        let half = same_sound(&scaled(&snare, 0.5), &snare, &s)
            .unwrap()
            .unwrap();
        assert!((half - 0.5).abs() < 0.01, "{half}");
        assert_eq!(
            same_sound(&hit(2, 300, 900.0, 0.5), &snare, &s).unwrap(),
            None
        );
    }

    #[test]
    fn two_and_three_part_mixes_split_with_their_gains() {
        let (kick, snare, hat) = (
            hit(1, 400, 60.0, 0.4),
            hit(2, 300, 220.0, 0.3),
            hit(3, 150, 3000.0, 0.2),
        );
        let two = mix(&[(&kick, 1.0), (&snare, 0.6)]).unwrap();
        let three = mix(&[(&kick, 0.5), (&snare, 1.0), (&hat, 0.8)]).unwrap();
        let a = analysis(&[kick, snare, hat, ogg_round_trip(&two), three]);
        let part = |i: usize| a.files[i].unwrap().sound;
        let near = |got: &[(usize, f32)], want: &[(usize, f32)]| {
            got.len() == want.len()
                && got
                    .iter()
                    .zip(want)
                    .all(|(g, w)| g.0 == w.0 && (g.1 - w.1).abs() < 0.03)
        };
        let got = mix_gains(&a, 3);
        assert!(near(&got, &[(part(0), 1.0), (part(1), 0.6)]), "{got:?}");
        let got = mix_gains(&a, 4);
        assert!(
            near(&got, &[(part(0), 0.5), (part(1), 1.0), (part(2), 0.8)]),
            "{got:?}"
        );
        assert_eq!(a.sounds.iter().filter(|s| s.is_part()).count(), 3);
    }

    #[test]
    fn a_clip_normalised_mix_keeps_its_relative_gains() {
        // Published maps sometimes peak-normalise a clipping mix, scaling both parts down
        // equally (0.93 / 0.93 in the planning example, findings §14).
        let (a1, b1) = (hit(4, 300, 300.0, 0.9), hit(5, 300, 1200.0, 0.9));
        let mut both = mix(&[(&a1, 1.0), (&b1, 1.0)]).unwrap();
        let peak = both.peak();
        assert!(peak > 1.0);
        for s in &mut both.samples {
            *s /= peak;
        }
        assert!(both.peak() <= 1.0);
        let a = analysis(&[a1, b1, both]);
        let got = mix_gains(&a, 2);
        assert!(got.iter().all(|&(_, g)| (g - 1.0).abs() < 0.03), "{got:?}");
    }

    #[test]
    fn a_mix_with_a_sound_that_never_plays_alone_is_unresolved() {
        let (kick, unseen) = (hit(1, 400, 60.0, 0.4), hit(9, 300, 700.0, 0.4));
        let snare = hit(2, 300, 220.0, 0.3);
        let m1 = mix(&[(&kick, 1.0), (&unseen, 1.0)]).unwrap();
        let m2 = mix(&[(&kick, 1.0), (&unseen, 1.0), (&snare, 0.7)]).unwrap();
        let a = analysis(&[kick, snare, m1, m2]);
        let sound = |i: usize| a.files[i].unwrap().sound;
        // The kick explains part of m1, so m1 holds a sound never heard alone: it is
        // kept whole as a part. m2 is then m1 with the snare.
        assert!(
            matches!(a.sounds[sound(2)].kind, SoundKind::Unresolved { .. }),
            "{:?}",
            a.sounds
        );
        assert!(a.sounds[sound(2)].is_part());
        let got = mix_gains(&a, 3);
        let want = [(sound(1), 0.7), (sound(2), 1.0)];
        assert!(
            got.len() == 2
                && got
                    .iter()
                    .zip(&want)
                    .all(|(g, w)| g.0 == w.0 && (g.1 - w.1).abs() < 0.03),
            "{got:?}"
        );
    }

    #[test]
    fn a_silent_file_is_no_sound() {
        let a = analysis(&[AudioBuffer::silent(RATE, 2, 2205), hit(1, 100, 440.0, 0.5)]);
        assert_eq!(a.files[0], None);
        assert!(a.composition(0).is_empty());
        assert_eq!(a.sounds.len(), 1);
    }

    #[test]
    fn a_part_can_sit_louder_in_a_mix_than_in_its_own_file() {
        // The planning example's 1.31 × part: the solo file was baked quieter.
        let (hat, crash) = (hit(3, 200, 3000.0, 0.2), hit(6, 600, 500.0, 0.3));
        let both = mix(&[(&hat, 1.31), (&crash, 0.9)]).unwrap();
        let a = analysis(&[hat, crash, both]);
        let got = mix_gains(&a, 2);
        let hat_part = a.files[0].unwrap().sound;
        let g = |p: usize| got.iter().find(|&&(q, _)| q == p).unwrap().1;
        assert!((g(hat_part) - 1.0).abs() < 0.03, "{got:?}");
        assert!(
            (g(a.files[1].unwrap().sound) - 0.9 / 1.31).abs() < 0.03,
            "{got:?}"
        );
    }

    /// Splits a real mapset's hitsound files and prints what it found. The folder comes
    /// from `HITSOUNDS_RS_UNMIX_MAPSET`; nothing from it is kept (CLAUDE.md).
    #[test]
    #[ignore = "needs a mapset folder in HITSOUNDS_RS_UNMIX_MAPSET"]
    fn a_real_mapset_splits() {
        let dir = std::path::PathBuf::from(
            std::env::var_os("HITSOUNDS_RS_UNMIX_MAPSET").expect("set the folder"),
        );
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| {
                let l = n.to_ascii_lowercase();
                (l.ends_with(".wav") || l.ends_with(".ogg")) && l.contains("-hit")
            })
            .collect();
        names.sort();
        let buffers: Vec<AudioBuffer> = names
            .iter()
            .map(|n| {
                crate::decode_file(&dir.join(n)).unwrap_or_else(|_| AudioBuffer::silent(RATE, 2, 0))
            })
            .collect();
        let started = std::time::Instant::now();
        let a = analysis(&buffers);
        eprintln!(
            "{} files, {} sounds in {:?}",
            names.len(),
            a.sounds.len(),
            started.elapsed()
        );
        for s in &a.sounds {
            let files: Vec<&str> = s.files.iter().map(|&f| names[f].as_str()).collect();
            let kind = match &s.kind {
                SoundKind::Mix { parts, residual } => format!(
                    "mix {:.3}: {}",
                    residual,
                    parts
                        .iter()
                        .map(|(p, g)| format!("{} x{g:.2}", names[a.sounds[*p].reference]))
                        .collect::<Vec<_>>()
                        .join(" + ")
                ),
                other => format!("{other:?}"),
            };
            eprintln!("{files:?}: {kind}");
        }
    }

    #[test]
    fn nnls_never_goes_negative() {
        // y = a − b would fit exactly; the constraint forces b to 0.
        let g = vec![vec![1.0, 0.5], vec![0.5, 1.0]];
        let b = vec![0.5, -0.5 + 0.25];
        let x = nnls(&g, &b);
        assert!(x.iter().all(|&v| v >= 0.0), "{x:?}");
    }

    #[test]
    fn stereo_panned_and_out_of_phase_sounds_stay_distinct_and_alive() {
        let base = hit(10, 250, 320.0, 0.5);
        let frames = base.frames();
        let left = AudioBuffer {
            sample_rate: RATE,
            channels: 2,
            samples: (0..frames)
                .flat_map(|i| [base.samples[i * 2], 0.0])
                .collect(),
        };
        let right = AudioBuffer {
            sample_rate: RATE,
            channels: 2,
            samples: (0..frames)
                .flat_map(|i| [0.0, base.samples[i * 2]])
                .collect(),
        };
        let out_of_phase = AudioBuffer {
            sample_rate: RATE,
            channels: 2,
            samples: (0..frames)
                .flat_map(|i| [base.samples[i * 2], -base.samples[i * 2]])
                .collect(),
        };
        let a = analysis(&[left, right, out_of_phase]);
        assert_eq!(
            a.sounds.len(),
            3,
            "panned L/R and out-of-phase stay distinct"
        );
        assert!(a.files.iter().all(Option::is_some));
    }

    #[test]
    fn quiet_unclipped_mix_and_quiet_mix_copy_preserve_gains() {
        let (snare, hat) = (hit(11, 250, 220.0, 0.3), hit(12, 180, 2600.0, 0.2));
        // Neither mix clips (peak well below 0.95), so 0.5 / 0.4 are real gains.
        let quiet = mix(&[(&snare, 0.5), (&hat, 0.4)]).unwrap();
        let louder = mix(&[(&snare, 1.0), (&hat, 0.8)]).unwrap();
        let a = analysis(&[snare, hat, quiet, louder]);
        let got_quiet = mix_gains(&a, 2);
        let got_louder = mix_gains(&a, 3);
        let part = |i: usize| a.files[i].unwrap().sound;
        let gain_of =
            |list: &[(usize, f32)], p: usize| list.iter().find(|&&(q, _)| q == p).unwrap().1;
        assert!(
            (gain_of(&got_louder, part(0)) - 1.0).abs() < 0.03,
            "{got_louder:?}"
        );
        assert!(
            (gain_of(&got_louder, part(1)) - 0.8).abs() < 0.03,
            "{got_louder:?}"
        );
        assert!(
            (gain_of(&got_quiet, part(0)) - 0.5).abs() < 0.03,
            "{got_quiet:?}"
        );
        assert!(
            (gain_of(&got_quiet, part(1)) - 0.4).abs() < 0.03,
            "{got_quiet:?}"
        );

        // A standalone quiet unclipped mix (with no louder copy) also keeps its real gains.
        let (a1, b1) = (hit(13, 250, 310.0, 0.25), hit(14, 180, 1900.0, 0.25));
        let solo_quiet = mix(&[(&a1, 0.5), (&b1, 0.3)]).unwrap();
        let a2 = analysis(&[a1, b1, solo_quiet]);
        let got = mix_gains(&a2, 2);
        let p0 = a2.files[0].unwrap().sound;
        let p1 = a2.files[1].unwrap().sound;
        assert!((gain_of(&got, p0) - 0.5).abs() < 0.03, "{got:?}");
        assert!((gain_of(&got, p1) - 0.3).abs() < 0.03, "{got:?}");
    }

    #[test]
    fn nnls_handles_singular_gram_without_spinning() {
        // Two identical basis vectors plus one independent one.
        let g = vec![
            vec![1.0, 1.0, 0.0],
            vec![1.0, 1.0, 0.0],
            vec![0.0, 0.0, 1.0],
        ];
        let b = vec![0.6, 0.6, 0.4];
        let x = nnls(&g, &b);
        assert!(((x[0] + x[1]) - 0.6).abs() < 1e-6, "{x:?}");
        assert!((x[2] - 0.4).abs() < 1e-6, "{x:?}");
    }

    #[test]
    fn parseval_spectral_bound_dominates_correlation_at_every_lag() {
        let bufs = [
            hit(1, 250, 220.0, 0.5),
            hit(2, 200, 440.0, 0.4),
            hit(3, 300, 880.0, 0.3),
            mix(&[
                (&hit(1, 250, 220.0, 0.5), 0.8),
                (&hit(2, 200, 440.0, 0.4), 0.6),
            ])
            .unwrap(),
        ];
        let max_lag = 221isize;
        let mut sigs: Vec<Signal> = bufs.iter().map(|b| prepare(b).unwrap().unwrap()).collect();
        let max_frames = sigs.iter().map(|s| s.x.len() / 2).max().unwrap();
        let fft_len = (max_frames + max_lag as usize).next_power_of_two().max(512);
        let edges = spec_band_edges(fft_len / 2);
        for s in &mut sigs {
            compute_spec(s, fft_len, &edges);
        }
        for i in 0..sigs.len() {
            for j in i..sigs.len() {
                let bound = spec_dot(&sigs[i].spec, &sigs[j].spec);
                let corr = best_lag(&sigs[i], &sigs[j], max_lag).1.abs();
                assert!(
                    bound + 1e-3 >= corr,
                    "bound {bound} < corr {corr} for pair ({i}, {j})"
                );
            }
        }
    }
}
