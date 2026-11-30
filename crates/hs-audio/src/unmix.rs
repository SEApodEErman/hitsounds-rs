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
//! Signals are compared as mono at [`ANALYSIS_RATE`] and cut to [`MAX_SECONDS`], which
//! keeps a mapset of a few dozen sounds well under a second.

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
    /// Made of parts: the index of each part's sound, and its gain relative to the
    /// mix's loudest part, which is 1. A uniform scale of every part is the clip
    /// normalisation of the mix, not a volume choice, so it is divided out.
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
    /// reference). A part's own file holds itself at its copy gain; a mix holds its
    /// parts with the loudest at 1. Empty for a silent file.
    pub fn composition(&self, file: usize) -> Vec<(usize, f32)> {
        let Some(Some(fs)) = self.files.get(file) else {
            return Vec::new();
        };
        match &self.sounds[fs.sound].kind {
            SoundKind::Mix { parts, .. } => parts.clone(),
            _ => vec![(fs.sound, fs.gain)],
        }
    }
}

/// One input prepared for comparison.
struct Signal {
    x: Vec<f32>,
    energy: f64,
    /// First sample at a tenth of the peak.
    onset: usize,
    /// Last sample above a thousandth of the peak.
    end: usize,
    /// The source file holds full-scale samples, as a 16-bit mix that clipped does.
    clipped: bool,
}

fn prepare(buf: &AudioBuffer) -> Result<Option<Signal>, resample::ResampleError> {
    let full_scale = buf.samples.iter().filter(|s| s.abs() >= 0.999).count();
    let mut x = resample::resample(&buf.with_channels(1), ANALYSIS_RATE)?.samples;
    x.truncate(MAX_SECONDS * ANALYSIS_RATE as usize);
    let energy: f64 = x.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    let peak = x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if energy < 1e-9 || peak <= 0.0 {
        return Ok(None);
    }
    let onset = x.iter().position(|s| s.abs() >= peak * 0.1).unwrap_or(0);
    let end = x.iter().rposition(|s| s.abs() >= peak * 1e-3).unwrap_or(0);
    Ok(Some(Signal {
        x,
        energy,
        onset,
        end,
        clipped: full_scale >= 16,
    }))
}

/// Σ a[i] · b[i − lag] over the samples both have, skipping `mask`ed indices of `a`.
fn dot(a: &[f32], b: &[f32], lag: isize, mask: Option<&[bool]>) -> f64 {
    let start = lag.max(0) as usize;
    let end = (a.len() as isize).min(b.len() as isize + lag).max(0) as usize;
    let mut sum = 0.0f64;
    for i in start..end {
        if mask.is_some_and(|m| m[i]) {
            continue;
        }
        sum += f64::from(a[i]) * f64::from(b[(i as isize - lag) as usize]);
    }
    sum
}

/// The lag at which `b` best lines up with `a`, and the normalised correlation there.
/// The candidates are no shift and the shift that lines up their onsets, refined by
/// two samples either way: mixes are built from frame 0 and Ogg decodes sample
/// accurately, so a search over every lag would cost far more and find the same.
fn best_lag(a: &Signal, b: &Signal, max_lag: isize) -> (isize, f64) {
    let norm = (a.energy * b.energy).sqrt().max(1e-30);
    let onset = a.onset as isize - b.onset as isize;
    let mut candidates = vec![0isize];
    if onset != 0 {
        candidates.extend((onset - 2..=onset + 2).filter(|l| l.abs() <= max_lag));
    }
    let mut best = (0isize, dot(&a.x, &b.x, 0, None) / norm);
    for lag in candidates.into_iter().skip(1) {
        let c = dot(&a.x, &b.x, lag, None) / norm;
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
    for _ in 0..3 * n + 10 {
        let w: Vec<f64> = (0..n)
            .map(|i| b[i] - (0..n).map(|j| g[i][j] * x[j]).sum::<f64>())
            .collect();
        let Some(j) = (0..n)
            .filter(|&i| !passive[i] && w[i] > tol)
            .max_by(|&p, &q| w[p].total_cmp(&w[q]))
        else {
            break;
        };
        passive[j] = true;
        for _ in 0..=n {
            let p: Vec<usize> = (0..n).filter(|&i| passive[i]).collect();
            let sub: Vec<Vec<f64>> = p
                .iter()
                .map(|&r| p.iter().map(|&c| g[r][c]).collect())
                .collect();
            let rhs: Vec<f64> = p.iter().map(|&r| b[r]).collect();
            let Some(zp) = solve(sub, rhs) else {
                passive[j] = false;
                break;
            };
            let mut z = vec![0.0; n];
            for (k, &i) in p.iter().enumerate() {
                z[i] = zp[k];
            }
            if p.iter().all(|&i| z[i] > 0.0) {
                x = z;
                break;
            }
            let alpha = p
                .iter()
                .filter(|&&i| z[i] <= 0.0)
                .map(|&i| x[i] / (x[i] - z[i]))
                .fold(f64::INFINITY, f64::min);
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

/// Fits `target` from `sources` (indices into `signals`). Returns each source's gain
/// and the share of the target's energy left over.
fn fit(
    signals: &[&Signal],
    target: usize,
    sources: &[usize],
    max_lag: isize,
    gram0: &[Vec<f64>],
) -> (Vec<f64>, f64) {
    let y = signals[target];
    if sources.is_empty() {
        return (Vec::new(), 1.0);
    }
    // A clipped mix lost its peaks; fitting them would blame the parts.
    let mask: Option<Vec<bool>> = y.clipped.then(|| {
        let peak = y.x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        y.x.iter().map(|s| s.abs() >= peak * 0.95).collect()
    });
    let lags: Vec<isize> = sources
        .iter()
        .map(|&s| best_lag(y, signals[s], max_lag).0)
        .collect();
    let b: Vec<f64> = sources
        .iter()
        .zip(&lags)
        .map(|(&s, &lag)| dot(&y.x, &signals[s].x, lag, mask.as_deref()))
        .collect();
    let simple = mask.is_none() && lags.iter().all(|&l| l == 0);
    let n = sources.len();
    let mut g = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in i..n {
            let v = if simple {
                gram0[sources[i]][sources[j]]
            } else if let Some(mask) = &mask {
                // Masked in target coordinates: sum over the samples the target kept.
                let (si, sj) = (&signals[sources[i]].x, &signals[sources[j]].x);
                (0..y.x.len())
                    .filter(|&k| !mask[k])
                    .map(|k| {
                        let at = |s: &[f32], lag: isize| {
                            let idx = k as isize - lag;
                            if idx >= 0 && (idx as usize) < s.len() {
                                f64::from(s[idx as usize])
                            } else {
                                0.0
                            }
                        };
                        at(si, lags[i]) * at(sj, lags[j])
                    })
                    .sum()
            } else {
                dot(
                    &signals[sources[i]].x,
                    &signals[sources[j]].x,
                    lags[j] - lags[i],
                    None,
                )
            };
            g[i][j] = v;
            g[j][i] = v;
        }
    }
    let x = nnls(&g, &b);
    let yy = match &mask {
        Some(mask) => {
            y.x.iter()
                .zip(mask)
                .filter(|(_, m)| !**m)
                .map(|(&s, _)| f64::from(s) * f64::from(s))
                .sum()
        }
        None => y.energy,
    }
    .max(1e-30);
    let xb: f64 = x.iter().zip(&b).map(|(a, b)| a * b).sum();
    let xgx: f64 = (0..n)
        .map(|i| (0..n).map(|j| x[i] * g[i][j] * x[j]).sum::<f64>())
        .sum();
    let residual = ((yy - 2.0 * xb + xgx) / yy).clamp(0.0, 1.0);
    (x, residual)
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
    Ok((correlation >= settings.same_sound).then(|| (dot(&x.x, &r.x, lag, None) / r.energy.max(1e-30)) as f32))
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
            let gain = dot(&x.x, &r.x, lag, None) / r.energy.max(1e-30);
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
    let mut gram0 = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in i..n {
            let v = dot(&signals[i].x, &signals[j].x, 0, None);
            gram0[i][j] = v;
            gram0[j][i] = v;
        }
    }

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
            fit(&signals, t, &others, max_lag, &gram0).1
        })
        .collect();
    let mut is_part: Vec<bool> = first.iter().map(|&r| r > tau).collect();
    // A sound that joined in the loop, with what the parts before it left over: a
    // sound some of whose energy the parts explained holds a sound never heard alone.
    let mut joined: Vec<Option<f64>> = vec![None; n];
    let residual_from = |t: usize, parts: &[usize]| {
        let parts: Vec<usize> = parts.iter().copied().filter(|&p| p != t).collect();
        fit(&signals, t, &parts, max_lag, &gram0).1
    };
    loop {
        let parts: Vec<usize> = (0..n).filter(|&p| is_part[p]).collect();
        let unexplained: Vec<usize> = (0..n)
            .filter(|&t| !is_part[t] && residual_from(t, &parts) > tau)
            .collect();
        if unexplained.is_empty() {
            break;
        }
        let score = |c: usize| {
            let mut with = parts.clone();
            with.push(c);
            let left: Vec<f64> = unexplained
                .iter()
                .filter(|&&t| t != c)
                .map(|&t| residual_from(t, &with))
                .collect();
            (
                left.iter().filter(|&&r| r > tau).count(),
                left.iter().sum::<f64>(),
            )
        };
        let scores: Vec<(usize, (usize, f64))> =
            unexplained.iter().map(|&c| (c, score(c))).collect();
        let (c, _) = *scores
            .iter()
            .min_by(|a, b| {
                a.1.0
                    .cmp(&b.1.0)
                    .then(a.1.1.total_cmp(&b.1.1))
                    .then(a.0.cmp(&b.0))
            })
            .expect("unexplained is not empty");
        joined[c] = Some(residual_from(c, &parts));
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
            let (gains, _) = fit(&signals, t, &parts, max_lag, &gram0);
            let loudest = gains.iter().copied().fold(0.0f64, f64::max);
            let kept: Vec<usize> = parts
                .iter()
                .zip(&gains)
                .filter(|&(_, &g)| loudest > 0.0 && g >= settings.min_gain * loudest)
                .map(|(&p, _)| p)
                .collect();
            let (gains, residual) = fit(&signals, t, &kept, max_lag, &gram0);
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
            SoundKind::Mix {
                parts: kept
                    .iter()
                    .zip(&gains)
                    .map(|(&p, &g)| (p, (g / loudest) as f32))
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
        let half = same_sound(&scaled(&snare, 0.5), &snare, &s).unwrap().unwrap();
        assert!((half - 0.5).abs() < 0.01, "{half}");
        assert_eq!(same_sound(&hit(2, 300, 900.0, 0.5), &snare, &s).unwrap(), None);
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
}
