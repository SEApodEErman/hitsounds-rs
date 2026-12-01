//! Taking merged hitsound samples apart (D-136, design.md §13.3).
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

/// The thresholds of design.md §13.3.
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
    /// Interleaved stereo samples `[L0, R0, L1, R1, ...]`.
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
}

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
    let energy: f64 = x.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    let peak = x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if !energy.is_finite() || !peak.is_finite() || energy < 1e-9 || peak <= 0.0 {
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
    Ok(Some(Signal {
        x,
        energy,
        orig_peak,
        onset,
        end,
        clipped,
    }))
}

/// Σ a[f] · b[f − lag] over stereo frames both have.
fn dot(a: &[f32], b: &[f32], lag: isize) -> f64 {
    let a_frames = a.len() / 2;
    let b_frames = b.len() / 2;
    let start = lag.max(0) as usize;
    let end = (a_frames as isize).min(b_frames as isize + lag).max(0) as usize;
    let mut sum = 0.0f64;
    for f in start..end {
        let bf = (f as isize - lag) as usize;
        let ai = f * 2;
        let bi = bf * 2;
        sum += f64::from(a[ai]) * f64::from(b[bi]) + f64::from(a[ai + 1]) * f64::from(b[bi + 1]);
    }
    sum
}

/// The frame lag at which `b` best lines up with `a`, and the normalised correlation there.
/// Tests a small refinement window around 0 and around the onset difference so 1–2 frame
/// resampling or codec phase shifts are caught even when both onsets sit at frame 0.
fn best_lag(a: &Signal, b: &Signal, max_lag: isize) -> (isize, f64) {
    let norm = (a.energy * b.energy).sqrt().max(1e-30);
    let onset = a.onset as isize - b.onset as isize;
    let mut candidates: Vec<isize> = (-2isize..=2).filter(|l| l.abs() <= max_lag).collect();
    if onset != 0 {
        for l in (onset - 2..=onset + 2).filter(|l| l.abs() <= max_lag) {
            if !candidates.contains(&l) {
                candidates.push(l);
            }
        }
    }
    let mut best = (0isize, dot(&a.x, &b.x, 0) / norm);
    for lag in candidates {
        if lag == 0 {
            continue;
        }
        let c = dot(&a.x, &b.x, lag) / norm;
        if c > best.1 {
            best = (lag, c);
        }
    }
    best
}

/// Lawson–Hanson non-negative least squares on the normal equations: minimises
/// ‖A x − y‖² with x ≥ 0, given G = AᵀA and b = Aᵀy.
fn nnls(g: &[Vec<f64>], b: &[f64]) -> Vec<f64> {
    let n = b.len();
    let mut x = vec![0.0; n];
    if n == 0 {
        return x;
    }
    let scale = (0..n).map(|i| g[i][i]).fold(0.0f64, f64::max).max(1e-30);
    let tol = 1e-10 * scale;
    let mut passive = vec![false; n];
    // Variables whose addition made the passive submatrix singular or degenerate;
    // cleared whenever the passive set makes real progress so the outer loop never spins.
    let mut blocked = vec![false; n];
    for _ in 0..3 * n + 10 {
        let w: Vec<f64> = (0..n)
            .map(|i| b[i] - (0..n).map(|j| g[i][j] * x[j]).sum::<f64>())
            .collect();
        let Some(j) = (0..n)
            .filter(|&i| !passive[i] && !blocked[i] && w[i].is_finite() && w[i] > tol)
            .max_by(|&p, &q| w[p].total_cmp(&w[q]))
        else {
            break;
        };
        passive[j] = true;
        let mut progressed = false;
        for _ in 0..=n {
            let p: Vec<usize> = (0..n).filter(|&i| passive[i]).collect();
            let sub: Vec<Vec<f64>> = p
                .iter()
                .map(|&r| p.iter().map(|&c| g[r][c]).collect())
                .collect();
            let rhs: Vec<f64> = p.iter().map(|&r| b[r]).collect();
            let Some(zp) = solve(sub, rhs).filter(|v| v.iter().all(|s| s.is_finite())) else {
                passive[j] = false;
                blocked[j] = true;
                break;
            };
            let mut z = vec![0.0; n];
            for (k, &i) in p.iter().enumerate() {
                z[i] = zp[k];
            }
            if p.iter().all(|&i| z[i] > 0.0) {
                x = z;
                progressed = true;
                break;
            }
            let alpha = p
                .iter()
                .filter(|&&i| z[i] <= 0.0)
                .filter_map(|&i| {
                    let denom = x[i] - z[i];
                    (denom > 0.0).then_some(x[i] / denom)
                })
                .fold(f64::INFINITY, f64::min);
            if !alpha.is_finite() || alpha <= 0.0 {
                // Degenerate zero step (e.g. newly entered `j` solved to `z[j] <= 0`):
                // block `j` so the outer loop cannot cycle on it.
                passive[j] = false;
                x[j] = 0.0;
                blocked[j] = true;
                break;
            }
            progressed = true;
            for i in 0..n {
                x[i] += alpha * (z[i] - x[i]);
            }
            for &i in &p {
                if x[i] <= 1e-12 {
                    passive[i] = false;
                    x[i] = 0.0;
                }
            }
        }
        if progressed {
            blocked.fill(false);
        }
    }
    x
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

/// Precomputed pairwise lag/dot tables for [`fit`], so the greedy part-selection loop
/// doesn't recompute lag searches or zero-lag dot products.
struct FitCache {
    /// Zero-lag Gram matrix `gram0[i][j] = dot(signals[i], signals[j], 0)`.
    gram0: Vec<Vec<f64>>,
    /// Best frame lag aligning `signals[s]` to `signals[t]`.
    pair_lag: Vec<Vec<isize>>,
    /// Unmasked dot product `dot(signals[t], signals[s], pair_lag[t][s])`.
    pair_dot: Vec<Vec<f64>>,
    /// Per-signal clipped frame indices (only when hard-clipped and masking drops < 25 %
    /// of energy, so brickwall-limited solo drums keep their attacks).
    masked_frames: Vec<Option<(Vec<usize>, f64)>>,
}

impl FitCache {
    fn new(signals: &[&Signal], max_lag: isize) -> Self {
        let n = signals.len();
        let mut gram0 = vec![vec![0.0; n]; n];
        for i in 0..n {
            for j in i..n {
                let v = dot(&signals[i].x, &signals[j].x, 0);
                gram0[i][j] = v;
                gram0[j][i] = v;
            }
        }
        let mut pair_lag = vec![vec![0isize; n]; n];
        let mut pair_dot = vec![vec![0.0; n]; n];
        // `best_lag(a, b)` is antisymmetric: shifting `b` by `lag` equals shifting `a` by
        // `-lag`, so only the upper triangle needs computing.
        for t in 0..n {
            pair_dot[t][t] = gram0[t][t];
            for s in t + 1..n {
                let lag = best_lag(signals[t], signals[s], max_lag).0;
                let d = if lag == 0 {
                    gram0[t][s]
                } else {
                    dot(&signals[t].x, &signals[s].x, lag)
                };
                pair_lag[t][s] = lag;
                pair_dot[t][s] = d;
                pair_lag[s][t] = -lag;
                pair_dot[s][t] = d;
            }
        }
        let masked_frames = signals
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
        Self {
            gram0,
            pair_lag,
            pair_dot,
            masked_frames,
        }
    }
}

/// Fits `target` from `sources` (indices into `signals`). Returns each source's gain
/// and the share of the target's energy left over.
fn fit(signals: &[&Signal], target: usize, sources: &[usize], cache: &FitCache) -> (Vec<f64>, f64) {
    let y = signals[target];
    if sources.is_empty() {
        return (Vec::new(), 1.0);
    }
    // A hard-clipped mix lost its peaks; fitting them would blame the parts.
    let mask_entry = cache.masked_frames[target].as_ref();
    let masked = mask_entry.map(|(m, _)| m.as_slice());
    let lags: Vec<isize> = sources.iter().map(|&s| cache.pair_lag[target][s]).collect();
    let b: Vec<f64> = sources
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
    let n = sources.len();
    let mut g = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in i..n {
            let mut v = if lags[i] == lags[j] {
                cache.gram0[sources[i]][sources[j]]
            } else {
                dot(
                    &signals[sources[i]].x,
                    &signals[sources[j]].x,
                    lags[j] - lags[i],
                )
            };
            if let Some(frames) = masked {
                let (si, sj) = (&signals[sources[i]].x, &signals[sources[j]].x);
                let (fi_len, fj_len) = (si.len() / 2, sj.len() / 2);
                for &f in frames {
                    let ii = f as isize - lags[i];
                    let jj = f as isize - lags[j];
                    if ii >= 0 && (ii as usize) < fi_len && jj >= 0 && (jj as usize) < fj_len {
                        let a = ii as usize * 2;
                        let b = jj as usize * 2;
                        v -= f64::from(si[a]) * f64::from(sj[b])
                            + f64::from(si[a + 1]) * f64::from(sj[b + 1]);
                    }
                }
            }
            g[i][j] = v;
            g[j][i] = v;
        }
    }
    let x = nnls(&g, &b);
    let yy = mask_entry.map_or(y.energy, |&(_, e)| e).max(1e-30);
    let xb: f64 = x.iter().zip(&b).map(|(a, b)| a * b).sum();
    let xgx: f64 = (0..n)
        .map(|i| (0..n).map(|j| x[i] * g[i][j] * x[j]).sum::<f64>())
        .sum();
    let residual = ((yy - 2.0 * xb + xgx) / yy).clamp(0.0, 1.0);
    (x, residual)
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
    let (gains, residual) = fit(signals, target, sources, cache);
    let loudest = gains.iter().copied().fold(0.0f64, f64::max);
    let kept: Vec<usize> = sources
        .iter()
        .zip(&gains)
        .filter(|&(_, &g)| loudest > 0.0 && g >= min_gain * loudest)
        .map(|(&p, _)| p)
        .collect();
    if kept.len() == sources.len() {
        return (kept, gains, residual);
    }
    if kept.is_empty() {
        return (Vec::new(), Vec::new(), 1.0);
    }
    let (gains, residual) = fit(signals, target, &kept, cache);
    (kept, gains, residual)
}

/// Whether `file` is the sound `reference` is, by the test [`analyse`] groups copies
/// with, and if so its gain against it. Matching an import's parts with the open
/// project's channels uses it (design.md §13.4).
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

/// Finds the sounds, parts and mixes among `inputs` (design.md §13.3).
pub fn analyse(
    inputs: &[AudioBuffer],
    settings: &Settings,
) -> Result<Analysis, resample::ResampleError> {
    let prepared: Vec<Option<Signal>> = inputs.iter().map(prepare).collect::<Result<_, _>>()?;
    let max_lag = (settings.max_lag_ms * f64::from(ANALYSIS_RATE) / 1000.0).round() as isize;

    // One sound per group of copies, found with a union-find over every pair whose
    // lengths could match.
    let mut root: Vec<usize> = (0..inputs.len()).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    let live: Vec<usize> = (0..inputs.len())
        .filter(|&i| prepared[i].is_some())
        .collect();
    for (k, &i) in live.iter().enumerate() {
        for &j in &live[k + 1..] {
            let (a, b) = (prepared[i].as_ref().unwrap(), prepared[j].as_ref().unwrap());
            let (la, lb) = ((a.end - a.onset) as f64, (b.end - b.onset) as f64);
            if (la - lb).abs() > 0.2 * la.max(lb) + max_lag as f64 {
                continue;
            }
            if best_lag(a, b, max_lag).1 >= settings.same_sound {
                let (ra, rb) = (find(&mut root, i), find(&mut root, j));
                root[ra.max(rb)] = ra.min(rb);
            }
        }
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut group_of = vec![usize::MAX; inputs.len()];
    for &i in &live {
        let r = find(&mut root, i);
        if group_of[r] == usize::MAX {
            group_of[r] = groups.len();
            groups.push(Vec::new());
        }
        group_of[i] = group_of[r];
        groups[group_of[r]].push(i);
    }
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
    let mut files: Vec<Option<FileSound>> = vec![None; inputs.len()];
    for (s, g) in groups.iter().enumerate() {
        let r = prepared[reference[s]].as_ref().unwrap();
        for &f in g {
            let x = prepared[f].as_ref().unwrap();
            let lag = best_lag(x, r, max_lag).0;
            let gain = (dot(&x.x, &r.x, lag) / r.energy.max(1e-30)).max(0.0);
            files[f] = Some(FileSound {
                sound: s,
                gain: gain as f32,
            });
        }
    }

    let signals: Vec<&Signal> = reference
        .iter()
        .map(|&r| prepared[r].as_ref().unwrap())
        .collect();
    let n = signals.len();
    let cache = FitCache::new(&signals, max_lag);

    // The parts are the smallest set of sounds every other sound is a fit of. A fit
    // is symmetric for one sound against one other: a kick fits a mix of itself and a
    // quiet snare about as well as the mix fits the kick. So "the others fit it"
    // can't alone tell a part from a mix. Sounds nothing else fits are parts for
    // certain. Then, while some sound is still unexplained, the unexplained sound that
    // leaves the rest best explained joins the parts.
    let tau = settings.max_residual;
    let first: Vec<f64> = (0..n)
        .map(|t| {
            let others: Vec<usize> = (0..n).filter(|&s| s != t).collect();
            fit_pruned(&signals, t, &others, settings.min_gain, &cache).2
        })
        .collect();
    let mut is_part: Vec<bool> = first.iter().map(|&r| r > tau).collect();
    // A sound that joined in the loop, with what the parts before it left over: a
    // sound some of whose energy the parts explained holds a sound never heard alone.
    let mut joined: Vec<Option<f64>> = vec![None; n];
    let residual_from = |t: usize, parts: &[usize]| {
        let parts: Vec<usize> = parts.iter().copied().filter(|&p| p != t).collect();
        fit_pruned(&signals, t, &parts, settings.min_gain, &cache).2
    };
    loop {
        let parts: Vec<usize> = (0..n).filter(|&p| is_part[p]).collect();
        let unexplained_with_res: Vec<(usize, f64)> = (0..n)
            .filter(|&t| !is_part[t])
            .map(|t| (t, residual_from(t, &parts)))
            .filter(|&(_, r)| r > tau)
            .collect();
        if unexplained_with_res.is_empty() {
            break;
        }
        let score = |c: usize| {
            let mut with = parts.clone();
            with.push(c);
            let left: Vec<f64> = unexplained_with_res
                .iter()
                .filter(|&&(t, _)| t != c)
                .map(|&(t, _)| residual_from(t, &with))
                .collect();
            (
                left.iter().filter(|&&r| r > tau).count(),
                left.iter().sum::<f64>(),
            )
        };
        let scores: Vec<(usize, f64, (usize, f64))> = unexplained_with_res
            .iter()
            .map(|&(c, res)| (c, res, score(c)))
            .collect();
        let (c, res, _) = *scores
            .iter()
            .min_by(|a, b| {
                a.2.0
                    .cmp(&b.2.0)
                    .then(a.2.1.total_cmp(&b.2.1))
                    .then(a.0.cmp(&b.0))
            })
            .expect("unexplained is not empty");
        joined[c] = Some(res);
        is_part[c] = true;
    }
    let parts: Vec<usize> = (0..n).filter(|&p| is_part[p]).collect();
    let kinds: Vec<SoundKind> = (0..n)
        .map(|t| {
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
            let parts: Vec<usize> = parts.iter().copied().filter(|&p| p != t).collect();
            let (kept, gains, residual) =
                fit_pruned(&signals, t, &parts, settings.min_gain, &cache);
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
        })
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mix::mix;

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
        // Loud enough to clip, so `mix` scales both down equally (0.93 / 0.93 in the
        // planning example).
        let (a1, b1) = (hit(4, 300, 300.0, 0.9), hit(5, 300, 1200.0, 0.9));
        let both = mix(&[(&a1, 1.0), (&b1, 1.0)]).unwrap();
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
}
