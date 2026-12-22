//! The core crates' structured warnings and problems in the user's language (D-48,
//! D-153). `hs-session` and `hs-export` stay locale-free and describe what happened;
//! this is where it becomes words. Low-level details pass through as `$detail`.

use crate::i18n;
use hs_core::packing::{Source, SourceMix};
use hs_export::Notice as Export;
use hs_session::Notice as Session;

/// A session or App settings warning, for the Warnings dialog.
pub fn session(notice: &Session) -> String {
    match notice {
        Session::SkippedMode { file } => {
            i18n::tf("notice-skipped-mode", &[("file", file.as_str().into())])
        }
        Session::DiffUnreadable { file, detail } => i18n::tf(
            "notice-diff-unreadable",
            &[
                ("file", file.as_str().into()),
                ("detail", detail.as_str().into()),
            ],
        ),
        Session::DifferentTiming { diff, reference } => i18n::tf(
            "notice-different-timing",
            &[
                ("difficulty", diff.as_str().into()),
                ("reference", reference.as_str().into()),
            ],
        ),
        Session::DifferentAudio { diff, reference } => i18n::tf(
            "notice-different-audio",
            &[
                ("difficulty", diff.as_str().into()),
                ("reference", reference.as_str().into()),
            ],
        ),
        Session::AudioOutput { detail } => {
            i18n::tf("notice-audio-output", &[("detail", detail.as_str().into())])
        }
        Session::NoAudioFilename => i18n::t("notice-no-audio-filename"),
        Session::TrackFailed { stem, detail } => i18n::tf(
            if *stem {
                "notice-stem-failed"
            } else {
                "notice-song-failed"
            },
            &[("detail", detail.as_str().into())],
        ),
        Session::LengthDiffers { ms } => i18n::tf("notice-length-differs", &[("ms", (*ms).into())]),
        Session::LiveSyncUnavailable { detail } => {
            i18n::tf("notice-live-sync", &[("detail", detail.as_str().into())])
        }
        Session::StemSongChanged => i18n::t("notice-stem-song-changed"),
        Session::StemDrifted => i18n::t("notice-stem-drifted"),
        Session::MissingDiff { diff } => i18n::tf(
            "notice-missing-diff",
            &[("difficulty", diff.as_str().into())],
        ),
        Session::UnavailableKeys { channel, count } => i18n::tf(
            "notice-unavailable-keys",
            &[
                ("channel", channel.as_str().into()),
                ("count", (*count).into()),
            ],
        ),
        Session::UntrustedLink { path } => {
            i18n::tf("notice-untrusted-link", &[("path", path.as_str().into())])
        }
        Session::LinkMissing { name } => {
            i18n::tf("notice-link-missing", &[("name", name.as_str().into())])
        }
        Session::LinkFailed { detail } => {
            i18n::tf("notice-link-failed", &[("detail", detail.as_str().into())])
        }
        Session::SettingsReset { detail } => i18n::tf(
            "notice-settings-reset",
            &[("detail", detail.as_str().into())],
        ),
        Session::SettingsUnreadable { detail } => i18n::tf(
            "notice-settings-unreadable",
            &[("detail", detail.as_str().into())],
        ),
        Session::SchemaNotSaved { detail } => i18n::tf(
            "notice-schema-not-saved",
            &[("detail", detail.as_str().into())],
        ),
        // Already a sentence from below: a render, copy or save error.
        Session::Other(text) => text.clone(),
    }
}

/// An export problem or warning, for the export review.
pub fn export(notice: &Export) -> String {
    let file = |key: &str, file: &str| i18n::tf(key, &[("file", file.into())]);
    let at = |key: &str, file: &str, time: i32| {
        i18n::tf(key, &[("file", file.into()), ("time", time.into())])
    };
    match notice {
        Export::ProjectInsideMapset => i18n::t("notice-export-project-inside"),
        Export::NothingEnabled => i18n::t("notice-export-nothing-enabled"),
        Export::MapsetUnreadable { dir, detail } => i18n::tf(
            "notice-export-mapset-unreadable",
            &[
                ("dir", dir.as_str().into()),
                ("detail", detail.as_str().into()),
            ],
        ),
        Export::NotADifficulty { file: f } => file("notice-export-not-a-difficulty", f),
        Export::NotUtf8 { file: f } => file("notice-export-not-utf8", f),
        Export::NoFormatHeader { file: f } => file("notice-export-no-header", f),
        Export::UnsupportedMode { file: f } => file("notice-export-unsupported-mode", f),
        Export::SliderBodiesNeedV14 { file: f } => file("notice-export-needs-v14", f),
        Export::FileFailed { file: f, detail } => i18n::tf(
            "notice-export-file-failed",
            &[
                ("file", f.as_str().into()),
                ("detail", detail.as_str().into()),
            ],
        ),
        Export::BaseHasNoHits => i18n::t("notice-export-base-no-hits"),
        Export::BaseFileForeign { file: f } => file("notice-export-base-foreign", f),
        Export::NoBaseTemplate => i18n::t("notice-export-no-base-template"),
        Export::ReadBackFailed { file: f } => file("notice-export-read-back", f),
        Export::SliderInterference { file: f, time } => {
            at("notice-export-slider-interference", f, *time)
        }
        Export::VerificationFailed { file: f, time } => {
            at("notice-export-verification-failed", f, *time)
        }
        Export::MoreVerificationFailures { file: f, count } => i18n::tf(
            "notice-export-more-failures",
            &[("file", f.as_str().into()), ("count", (*count).into())],
        ),
        Export::TimingConflict { file: f, time } => at("notice-export-timing-conflict", f, *time),
        Export::TickMismatch { file: f, time } => at("notice-export-tick-mismatch", f, *time),
        Export::SliderBodyMismatch {
            file: f,
            time,
            reason,
        } => i18n::tf(
            "notice-export-body-mismatch",
            &[
                ("file", f.as_str().into()),
                ("time", (*time).into()),
                ("reason", reason.as_str().into()),
            ],
        ),
        Export::ForeignSample { file: f } => file("notice-export-foreign-sample", f),
        Export::ManifestReadFailed { path, detail } => i18n::tf(
            "notice-export-manifest-read",
            &[
                ("path", path.as_str().into()),
                ("detail", detail.as_str().into()),
            ],
        ),
        Export::ManifestInvalid { path, detail } => i18n::tf(
            "notice-export-manifest-invalid",
            &[
                ("path", path.as_str().into()),
                ("detail", detail.as_str().into()),
            ],
        ),
        Export::UsageUnknown { file: f } => file("notice-export-usage-unknown", f),
        Export::BodiesNeedDirect { file: f } => file("notice-export-bodies-need-direct", f),
        Export::TakeOverAffectsOthers => i18n::t("notice-export-take-over"),
        Export::ForeignHitsounds { count, indices } => {
            let numbers: Vec<String> = indices.iter().map(u32::to_string).collect();
            i18n::tf(
                "notice-export-foreign-hitsounds",
                &[
                    ("count", (*count).into()),
                    ("indices", list(&numbers).into()),
                ],
            )
        }
        Export::LatePeaks { files } => i18n::tf(
            "notice-export-late-peaks",
            &[("count", files.len().into()), ("files", list(files).into())],
        ),
        Export::SilentNotes {
            channel,
            count,
            kit,
        } => i18n::tf(
            if *kit {
                "notice-export-silent-keys"
            } else {
                "notice-export-silent-no-kit"
            },
            &[
                ("channel", channel.as_str().into()),
                ("count", (*count).into()),
            ],
        ),
    }
}

/// What a rendered sample file is a mix of, such as `kick.wav + skin soft-hitnormal 50%`.
pub fn sample_content(mixes: &[SourceMix], copied: bool) -> String {
    let parts: Vec<String> = mixes
        .iter()
        .map(|mix| {
            // Skin file names are osu! terms and stay as they are (D-153).
            let source = match &mix.source {
                Source::Silent => i18n::t("notice-source-silence"),
                Source::Skin { set, sound } => i18n::tf(
                    "notice-source-skin",
                    &[(
                        "file",
                        osu_format::sample::sample_file_stem(*set, *sound, 1)
                            .unwrap_or_default()
                            .into(),
                    )],
                ),
                Source::SkinSlider { set, sound } => i18n::tf(
                    "notice-source-skin",
                    &[("file", sound.stem(*set, 1).unwrap_or_default().into())],
                ),
                Source::File { path, .. } => path.file_name().map_or_else(
                    || path.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                ),
            };
            if mix.gain_pct == 100 {
                source
            } else {
                i18n::tf(
                    "notice-source-gain",
                    &[("source", source.into()), ("gain", mix.gain_pct.into())],
                )
            }
        })
        .collect();
    let content = if parts.is_empty() {
        i18n::t("notice-source-silence")
    } else {
        parts.join(" + ")
    };
    if copied {
        i18n::tf("notice-source-copied", &[("content", content.into())])
    } else {
        content
    }
}

/// Items joined as the active language writes a list, such as `a, b, c`.
pub fn list(items: &[String]) -> String {
    items.join(&i18n::t("list-separator"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Locale;

    fn text(s: &str) -> String {
        s.to_owned()
    }

    /// `en.ftl` says what the core crates' English `Display` says, so the interface
    /// reads the same as logs and tests (D-48).
    #[test]
    fn english_notices_match_the_core_text() {
        let warnings = [
            Session::SkippedMode {
                file: text("a.osu"),
            },
            Session::DiffUnreadable {
                file: text("a.osu"),
                detail: text("denied"),
            },
            Session::DifferentTiming {
                diff: text("Hard"),
                reference: text("Easy"),
            },
            Session::DifferentAudio {
                diff: text("Hard"),
                reference: text("Easy"),
            },
            Session::AudioOutput {
                detail: text("no device"),
            },
            Session::NoAudioFilename,
            Session::TrackFailed {
                stem: false,
                detail: text("bad"),
            },
            Session::TrackFailed {
                stem: true,
                detail: text("bad"),
            },
            Session::LengthDiffers { ms: 250 },
            Session::LiveSyncUnavailable {
                detail: text("busy"),
            },
            Session::StemSongChanged,
            Session::StemDrifted,
            Session::MissingDiff { diff: text("Hard") },
            Session::UnavailableKeys {
                channel: text("Piano"),
                count: 1,
            },
            Session::UnavailableKeys {
                channel: text("Piano"),
                count: 3,
            },
            Session::UntrustedLink {
                path: text(r"\server\song.mid"),
            },
            Session::LinkMissing {
                name: text("song.mid"),
            },
            Session::LinkFailed {
                detail: text("Bad header"),
            },
            Session::SettingsReset {
                detail: text("eof"),
            },
            Session::SettingsUnreadable {
                detail: text("denied"),
            },
            Session::SchemaNotSaved {
                detail: text("denied"),
            },
            Session::Other(text("Something else")),
        ];
        for notice in &warnings {
            assert_eq!(session(notice), notice.to_string());
        }
        let export = [
            Export::ProjectInsideMapset,
            Export::NothingEnabled,
            Export::MapsetUnreadable {
                dir: text("C:/map"),
                detail: text("denied"),
            },
            Export::NotADifficulty {
                file: text("a.osu"),
            },
            Export::NotUtf8 {
                file: text("a.osu"),
            },
            Export::NoFormatHeader {
                file: text("a.osu"),
            },
            Export::UnsupportedMode {
                file: text("a.osu"),
            },
            Export::SliderBodiesNeedV14 {
                file: text("a.osu"),
            },
            Export::FileFailed {
                file: text("a.osu"),
                detail: text("denied"),
            },
            Export::BaseHasNoHits,
            Export::BaseFileForeign {
                file: text("b.osu"),
            },
            Export::NoBaseTemplate,
            Export::ReadBackFailed {
                file: text("a.osu"),
            },
            Export::SliderInterference {
                file: text("a.osu"),
                time: 1500,
            },
            Export::VerificationFailed {
                file: text("a.osu"),
                time: 1500,
            },
            Export::MoreVerificationFailures {
                file: text("a.osu"),
                count: 4,
            },
            Export::TimingConflict {
                file: text("a.osu"),
                time: 1500,
            },
            Export::TickMismatch {
                file: text("a.osu"),
                time: 1500,
            },
            Export::SliderBodyMismatch {
                file: text("a.osu"),
                time: 1500,
                reason: text("at 1500 ms played Soft idx 2 (soft-sliderslide2)"),
            },
            Export::ForeignSample {
                file: text("soft-hitclap2.wav"),
            },
            Export::ManifestReadFailed {
                path: text("m.json"),
                detail: text("denied"),
            },
            Export::ManifestInvalid {
                path: text("m.json"),
                detail: text("eof"),
            },
            Export::UsageUnknown {
                file: text("a.osu"),
            },
            Export::BodiesNeedDirect {
                file: text("a.osu"),
            },
            Export::TakeOverAffectsOthers,
            Export::ForeignHitsounds {
                count: 3,
                indices: vec![1, 2, 5],
            },
            Export::SilentNotes {
                channel: text("Piano"),
                count: 1,
                kit: true,
            },
            Export::SilentNotes {
                channel: text("Strings"),
                count: 2,
                kit: false,
            },
        ];
        for notice in &export {
            assert_eq!(super::export(notice), notice.to_string());
        }
        // The core's "file(s)" becomes a proper plural here.
        let late = Export::LatePeaks {
            files: vec![text("a.wav"), text("b.wav")],
        };
        assert_eq!(
            super::export(&late),
            "2 sample files reach their impact later than 5 ms (RC): a.wav, b.wav"
        );
    }

    /// Notices are worded when shown, so a language switch rewords them at once (D-151).
    #[test]
    fn notices_follow_the_active_language() {
        let source = "notice-stem-song-changed = La canción cambió.\n\
                      notice-source-silence = silencio\n\
                      list-separator = {\"、\"}\n";
        crate::i18n::with_test_catalog(Locale::Es, source, || {
            assert_eq!(session(&Session::StemSongChanged), "La canción cambió.");
            assert_eq!(sample_content(&[], false), "silencio");
            assert_eq!(list(&[text("a"), text("b")]), "a、b");
        });
        assert_eq!(list(&[text("a"), text("b")]), "a, b");
    }

    #[test]
    fn sample_content_reads_like_the_export_description() {
        use hs_core::packing::{Source, SourceMix};
        use osu_format::{Hitsound, SampleSet};
        let mixes = [
            SourceMix {
                source: Source::File {
                    path: "kick.wav".into(),
                    fx: None,
                },
                gain_pct: 100,
            },
            SourceMix {
                source: Source::Skin {
                    set: SampleSet::Soft,
                    sound: Hitsound::Normal,
                },
                gain_pct: 50,
            },
        ];
        // The plan keeps a slot's mixes sorted, as a set.
        let set: std::collections::BTreeSet<_> = mixes.iter().cloned().collect();
        let sorted: Vec<_> = set.iter().cloned().collect();
        assert_eq!(
            sample_content(&sorted, false),
            hs_export::sample_library::describe(&set)
        );
        assert_eq!(
            sample_content(&mixes[..1], true),
            "kick.wav (source file copied as is)"
        );
    }
}
