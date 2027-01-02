//! The bytes of one sample file: copied unchanged or encoded, then checked (D-69).

use super::{ExportPlan, SampleFile};
use crate::encode::{SourceKind, encode, extension};
use crate::export_notice::Notice;
use crate::sample_checks::{
    SampleFix, SampleIssue, auto_fix_with, check_sample_with, is_sustained_stem,
};
use crate::sample_library::{SampleLibrary, describe};
use crate::wav::blank_wav;
use hs_core::packing::{Source, SourceMix};
use hs_core::project::{ExportSettings, SampleFormat};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// How a rendered sample's peaks above full scale are handled to match its export
/// format (D-219). Export and preview share this decision so they never drift (D-26).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SlotHandling {
    /// Source file is copied unchanged unless `auto_fix` modifies it, in which case it
    /// is re-encoded through Mapping Tools' `SoftLimiterEffect`.
    CopyOrSoftLimit,
    /// Rendered to 16-bit PCM WAV or Ogg Vorbis: run `SoftLimiterEffect` before
    /// `auto_fix` and encoding.
    SoftLimit,
    /// Written as 32-bit float WAV (unclipped on disk; BASS clamps on load in preview).
    Float,
}

/// Decides [`SlotHandling`] for `mixes` under `settings`, reading at most a WAV header
/// (cached in `library`, never the full audio) so preview and export stay in lockstep
/// (D-26, D-219).
pub fn slot_handling(
    mixes: &BTreeSet<SourceMix>,
    settings: &ExportSettings,
    library: &mut SampleLibrary,
) -> SlotHandling {
    match single_meta(mixes, library) {
        Some(meta) => meta.handling(settings.single_format),
        None if settings.mixed_format == SampleFormat::WavFloat => SlotHandling::Float,
        None => SlotHandling::SoftLimit,
    }
}

/// Mixes one sample file and adds it to `out`, or the reason it can't be made.
pub(super) fn render_slot(
    stem: &str,
    mixes: &BTreeSet<SourceMix>,
    settings: &ExportSettings,
    library: &mut SampleLibrary,
    out: &mut ExportPlan,
) {
    let silent = mixes.iter().all(|m| m.source == Source::Silent);
    if silent {
        out.samples
            .push(blank_sample(stem, "silence".into(), Vec::new(), vec![]));
        return;
    }
    let single = single_source(mixes, library);
    let format = if single.is_some() {
        settings.single_format
    } else {
        settings.mixed_format
    };
    let handling = match &single {
        Some(s) => s.meta.handling(settings.single_format),
        None if settings.mixed_format == SampleFormat::WavFloat => SlotHandling::Float,
        None => SlotHandling::SoftLimit,
    };
    let sustained = is_sustained_stem(stem);
    match library.render(mixes) {
        Ok(mut buf) => {
            // Mapping Tools' SoftLimiterEffect runs before 16-bit PCM and Ogg Vorbis
            // output when a mix exceeds full scale, leaving 32-bit float WAV unclipped
            // and untouched copies byte-identical (D-219).
            if handling == SlotHandling::SoftLimit {
                hs_audio::offline_mix::soft_limit(&mut buf);
            }
            let fixes = if settings.auto_fix {
                auto_fix_with(&mut buf, sustained)
            } else {
                Vec::new()
            };
            if handling == SlotHandling::CopyOrSoftLimit && !fixes.is_empty() {
                hs_audio::offline_mix::soft_limit(&mut buf);
            }
            if settings.auto_fix && buf.peak() == 0.0 {
                out.samples.push(blank_sample(
                    stem,
                    describe(mixes),
                    mixes.iter().cloned().collect(),
                    fixes,
                ));
                return;
            }
            match sample_file(stem, &buf, single, format, &fixes, sustained) {
                Ok((name, bytes, issues, copied)) => out.samples.push(SampleFile {
                    name,
                    size: bytes.len(),
                    bytes,
                    content: if copied {
                        format!("{} (source file copied as is)", describe(mixes))
                    } else {
                        describe(mixes)
                    },
                    mixes: mixes.iter().cloned().collect(),
                    copied,
                    issues,
                    fixes,
                }),
                Err(e) => out.problems.push(Notice::FileFailed {
                    file: stem.to_owned(),
                    detail: e.to_string(),
                }),
            }
        }
        Err(e) => out.problems.push(Notice::FileFailed {
            file: stem.to_owned(),
            detail: e.to_string(),
        }),
    }
}

/// The 44-byte silent file, which the ranking criteria require as WAV in every format.
pub(super) fn blank_sample(
    stem: &str,
    content: String,
    mixes: Vec<SourceMix>,
    fixes: Vec<SampleFix>,
) -> SampleFile {
    let bytes = blank_wav();
    SampleFile {
        name: format!("{stem}.wav"),
        size: bytes.len(),
        bytes,
        content,
        mixes,
        copied: false,
        issues: vec![],
        fixes,
    }
}

/// Metadata of a single audible source, enough to decide its format and [`SlotHandling`].
#[derive(Debug, Clone, Copy)]
struct SingleMeta {
    kind: SourceKind,
    /// Whether the source file is what plays, unchanged: full gain and no shaping
    /// (D-203). Only then may it be copied as it is.
    full_gain: bool,
    /// A kit key or SoundFont render (D-99, D-100), which *Same as source* writes as
    /// 16-bit PCM WAV unless it already is one (OQ-12).
    keysound: bool,
}

impl SingleMeta {
    fn target_format(self, format: SampleFormat) -> SampleFormat {
        if self.keysound && format == SampleFormat::Source && self.kind != SourceKind::Wav16 {
            SampleFormat::Wav16
        } else {
            format
        }
    }

    fn handling(self, format: SampleFormat) -> SlotHandling {
        let target = self.target_format(format);
        let float_output = match target {
            SampleFormat::WavFloat => true,
            SampleFormat::Source => self.kind == SourceKind::WavFloat,
            _ => false,
        };
        if float_output {
            SlotHandling::Float
        } else if self.full_gain && self.kind.copies_as(target) {
            SlotHandling::CopyOrSoftLimit
        } else {
            SlotHandling::SoftLimit
        }
    }
}

/// The one audible source of a slot, if it has exactly one: Mapping Tools exports such
/// a sample with the single-sample format, and copies it unchanged only at full gain
/// (`SampleGeneratingArgs.CanCopyPaste`).
pub(super) struct Single {
    path: PathBuf,
    bytes: Vec<u8>,
    meta: SingleMeta,
}

/// Whether a project-relative sample path is a kit copy or a render (D-106). The path
/// is read with both separators, as a project saved on Windows stores `samples\kits\…`
/// (D-165).
pub(super) fn is_keysound(path: &Path) -> bool {
    let parts = hs_core::paths::stored_parts(path);
    parts.first().is_some_and(|p| p == "samples")
        && parts.get(1).is_some_and(|p| p == "kits" || p == "rendered")
}

fn single_path(
    mixes: &BTreeSet<SourceMix>,
    library: &SampleLibrary,
) -> Option<(PathBuf, bool, bool)> {
    let mut audible = mixes.iter().filter(|m| m.source != Source::Silent);
    let mix = audible.next()?;
    if audible.next().is_some() {
        return None;
    }
    let keysound = matches!(&mix.source, Source::File { path, .. } if is_keysound(path));
    // D-203: a shaped sample is still one source, so it takes the single-sample
    // format, but it is rendered, never copied unchanged.
    let (path, shaped) = match &mix.source {
        Source::File { path, fx } => (library.resolve_path(path), fx.is_some()),
        Source::Skin { set, sound } => (library.skin_file(*set, *sound).ok()?, false),
        Source::SkinSlider { .. } | Source::Silent => return None,
    };
    // D-127: an untrusted network file is left to `library.load`, which reports it.
    if !library.allows(&path) {
        return None;
    }
    Some((path, mix.gain_pct == 100 && !shaped, keysound))
}

fn single_meta(mixes: &BTreeSet<SourceMix>, library: &mut SampleLibrary) -> Option<SingleMeta> {
    let (path, full_gain, keysound) = single_path(mixes, library)?;
    let kind = library.source_kind(&path)?;
    Some(SingleMeta {
        kind,
        full_gain,
        keysound,
    })
}

pub(super) fn single_source(
    mixes: &BTreeSet<SourceMix>,
    library: &SampleLibrary,
) -> Option<Single> {
    let (path, full_gain, keysound) = single_path(mixes, library)?;
    let bytes = std::fs::read(&path).ok()?;
    let kind = SourceKind::of(&path, &bytes);
    Some(Single {
        path,
        bytes,
        meta: SingleMeta {
            kind,
            full_gain,
            keysound,
        },
    })
}

/// Picks the bytes and name of one sample file (D-69): the source copied unchanged
/// when it already is what `format` asks for and no auto-fix touched it, otherwise
/// `buf` encoded. An encoded OGG is decoded again so the ranking checks judge the
/// audio osu! will play, and a file that came back shifted or cut is refused.
pub(super) fn sample_file(
    stem: &str,
    buf: &hs_audio::AudioBuffer,
    single: Option<Single>,
    format: SampleFormat,
    fixes: &[SampleFix],
    sustained: bool,
) -> Result<(String, Vec<u8>, Vec<SampleIssue>, bool), String> {
    let mut format = format;
    if let Some(Single { path, bytes, meta }) = single {
        format = meta.target_format(format);
        if meta.full_gain && fixes.is_empty() && meta.kind.copies_as(format) {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("wav")
                .to_ascii_lowercase();
            let issues = if buf.frames() == 0 && bytes.len() == 44 {
                Vec::new()
            } else {
                let mut issues = check_sample_with(buf, false, sustained);
                too_small(&bytes, &mut issues);
                issues
            };
            return Ok((format!("{stem}.{ext}"), bytes, issues, true));
        }
        if format == SampleFormat::Source {
            format = meta.kind.source_format();
        }
    }
    let bytes = encode(buf, format)?;
    let ext = extension(format);
    let mut issues = if format == SampleFormat::Ogg {
        let decoded = hs_audio::decode_bytes(bytes.clone(), "ogg")
            .map_err(|e| format!("the encoded OGG does not decode: {e}"))?;
        let shift = onset_shift_ms(buf, &decoded);
        // Frame count must stay exact (within 1 frame); allow modest lossy MDCT onset
        // threshold jitter on soft attacks while still catching framing/delay bugs.
        if decoded.frames().abs_diff(buf.frames()) > 1 || (!sustained && shift > 5.0) {
            return Err(format!(
                "the encoded OGG plays {} frames (expected {}) with its onset moved {shift:.1} ms",
                decoded.frames(),
                buf.frames()
            ));
        }
        check_sample_with(&decoded, false, sustained)
    } else {
        check_sample_with(buf, false, sustained)
    };
    too_small(&bytes, &mut issues);
    Ok((format!("{stem}.{ext}"), bytes, issues, false))
}

/// How far the first audible frame moved between two renderings of one sample.
fn onset_shift_ms(a: &hs_audio::AudioBuffer, b: &hs_audio::AudioBuffer) -> f64 {
    let onset = |x: &hs_audio::AudioBuffer| x.first_frame_above(x.peak() * 0.1).unwrap_or(0);
    onset(a).abs_diff(onset(b)) as f64 * 1000.0 / f64::from(a.sample_rate.max(1))
}

/// osu! loads a sample file under 1024 bytes as silence (findings §2).
fn too_small(bytes: &[u8], issues: &mut Vec<SampleIssue>) {
    if bytes.len() < crate::sample_checks::MIN_AUDIBLE_BYTES {
        issues.push(SampleIssue::TooSmall { bytes: bytes.len() });
    }
}
