//! What the MIDI (D-101) and hitsound (D-139) import tabs draw of a pending import.

use crate::i18n;
use hs_core::ChannelId;
use hs_session::Session;
use hs_session::midi_import::PendingImport;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// What the MIDI import tab shows (keysounds.md §12.9).
pub struct ImportView {
    pub file_name: String,
    pub format: u8,
    pub division: hs_core::midi::Division,
    /// (track number, name, notes).
    pub tracks: Vec<(u16, String, usize)>,
    pub notes: usize,
    pub tempo_changes: usize,
    pub signatures: usize,
    pub length_ms: f64,
    pub settings: hs_core::midi::ImportSettings,
    pub rows: Vec<hs_session::midi_import::Row>,
    pub summary: Result<hs_core::midi::Summary, String>,
    pub status: hs_session::ImportStatus,
    pub keep_linked: bool,
    /// The difficulty it lands in, or `None` for the base layer.
    pub layer: Option<String>,
    /// The saved mapping its rows started from, if any (keysounds.md §12.9).
    pub map: Option<String>,
    /// The link whose settings are being edited; applying reloads it (keysounds.md
    /// keysounds.md §12.12).
    pub link: Option<usize>,
    /// Channels that exist only once the import is done.
    pub new_ids: BTreeSet<ChannelId>,
    /// The hits and note moments it adds, drawn as ghosts.
    pub ghosts: BTreeSet<(ChannelId, hs_core::Ms)>,
    /// Those of them grouping moved (keysounds.md §12.11).
    pub grouped: BTreeSet<(ChannelId, hs_core::Ms)>,
}

impl ImportView {
    pub(super) fn new(pending: &PendingImport, session: &Session) -> Self {
        let midi = &pending.midi;
        let placed = pending.placed(&session.project);
        Self {
            file_name: pending.file_name(),
            format: midi.format,
            division: midi.division,
            tracks: midi
                .tracks
                .iter()
                .enumerate()
                .map(|(i, t)| (i as u16 + 1, t.name.clone(), t.notes))
                .collect(),
            notes: midi.notes.len(),
            tempo_changes: midi.tempo.len().saturating_sub(1),
            signatures: midi.signatures.len(),
            length_ms: midi.length_ms(),
            settings: pending.settings.clone(),
            rows: pending.rows.clone(),
            summary: pending
                .outcome
                .as_ref()
                .map(|o| o.summary.clone())
                .map_err(Clone::clone),
            status: session.import_status.clone(),
            keep_linked: pending.keep_linked,
            layer: pending.layer.clone(),
            map: pending.map.clone(),
            link: pending.link,
            new_ids: pending.new_ids(&session.project).into_iter().collect(),
            ghosts: placed
                .iter()
                .filter(|&&(id, time, ..)| {
                    session
                        .project
                        .channel(id)
                        .is_none_or(|c| c.events.binary_search(&time).is_err())
                })
                .map(|&(id, time, ..)| (id, time))
                .collect(),
            grouped: placed
                .iter()
                .filter(|p| p.3)
                .map(|&(id, time, ..)| (id, time))
                .collect(),
        }
    }
}

/// One row of the hitsound import tab (hitsound-import.md §13.5).
#[derive(Debug, Clone)]
pub struct HsRowView {
    pub row: hs_core::import::plan::Row,
    pub target: hs_session::hitsound_import::Target,
}

/// A mixed file: its name, its parts' names and gains, and what they left over.
pub type MixView = (String, Vec<(PartName, f32)>, f32);

/// A mixed file's part: its row or file name, or only its index, which is put into
/// words when drawn so a language switch reaches it (D-153).
#[derive(Debug, Clone, PartialEq)]
pub enum PartName {
    Named(String),
    /// The part's zero-based index.
    Numbered(usize),
}

impl PartName {
    pub fn label(&self) -> String {
        match self {
            Self::Named(name) => name.clone(),
            Self::Numbered(p) => i18n::tf("worker-part", &[("number", (p + 1).into())]),
        }
    }
}

impl From<&str> for PartName {
    fn from(name: &str) -> Self {
        Self::Named(name.to_owned())
    }
}

/// What the hitsound import tab shows (hitsound-import.md §13.5).
pub struct HsImportView {
    pub file_name: String,
    pub path: PathBuf,
    /// `[Metadata] Version`.
    pub label: String,
    pub mode: hs_core::import::source::Mode,
    /// In planned rack order.
    pub rows: Vec<HsRowView>,
    /// Folded keysound piano-roll instrument channels.
    pub instruments: Vec<hs_core::import::plan::InstrumentRow>,
    /// Unified rack order interleaving sample rows and folded instruments 1:1 with the
    /// rack.
    pub rack_entries: Vec<hs_core::import::plan::RackEntry>,
    /// Whether detected keysounds are currently folded into piano-roll instruments.
    pub group_keysounds: bool,
    /// Number of parts qualifying for keysound folding (0 if none detected).
    pub detected_keysounds: usize,
    /// Number of pitched sample rows left unfolded due to key collisions or small groups.
    pub overflow_keysounds: usize,
    /// Order constraints the order breaks, as (above, below, moments).
    pub broken: Vec<(String, String, Vec<hs_core::Ms>)>,
    pub check: Option<hs_core::import::plan::Check>,
    /// Each mixed file with its parts' names and gains, and what they left over.
    pub mixes: Vec<MixView>,
    pub replace_volume: bool,
    /// Volume points the difficulty's greenlines make.
    pub volume_points: usize,
    pub project_has_volume: bool,
    /// Reorder reused existing channels to match the planned priority.
    pub reorder_existing: bool,
    /// True when reused existing channels sit out of planned priority order.
    pub existing_order_conflict: bool,
    /// Other standard/catch difficulties of the open mapset available for per-diff
    /// overrides, as `(file, label)`.
    pub override_candidates: Vec<(String, String)>,
    /// Extra difficulties checked for per-diff overrides.
    pub override_diffs: BTreeSet<String>,
    /// Summary of each checked extra difficulty:
    /// `(file, label, add, remove, custom_vol, slider_bodies)`.
    pub override_summary: Vec<(String, String, usize, usize, bool, usize)>,
    /// Number of diff-only channels created exclusively for override diffs.
    pub extra_channels: usize,
    pub bodies: hs_core::import::source::SliderBodies,
    pub import_slider_bodies: bool,
    pub slider_body_count: usize,
    pub slider_file_count: usize,
    pub unreadable: Vec<String>,
    pub copy_failed: Vec<String>,
    pub settings: hs_session::unmix::Settings,
    /// Parts the user merged into another, as `(from_part, from_name, into_name)`.
    pub merged: Vec<(hs_core::import::plan::PartKey, String, String)>,
    /// The `.osu` files of the open mapset, as (label, path), for the source picker.
    pub sources: Vec<(String, PathBuf)>,
    /// Channels that exist only once the import is done.
    pub new_ids: BTreeSet<ChannelId>,
    /// The hits it adds, drawn as ghosts.
    pub ghosts: BTreeSet<(ChannelId, hs_core::Ms)>,
    /// The base hits it adds: those the target channels don't have yet.
    pub hits: usize,
    /// Whether committing makes any change (hits, channels, overrides, volume, mute,
    /// reorder).
    pub has_changes: bool,
}

impl HsImportView {
    pub(super) fn new(
        pending: &hs_session::hitsound_import::PendingHitsounds,
        session: &Session,
    ) -> Self {
        use hs_core::import::plan::PartSound;
        let project = &session.project;
        let part_name = |p: usize| {
            for inst in &pending.plan.instruments {
                if let Some((&midi_key, _)) = inst
                    .keys
                    .iter()
                    .find(|(_, (_, pk))| pk.sound == PartSound::Audio(p))
                {
                    let note =
                        hs_core::kit::note_name(midi_key, Some(hs_core::instrument::MiddleC::C4));
                    return PartName::Named(format!("{} ({note})", inst.name));
                }
            }
            pending
                .plan
                .rows
                .iter()
                .find(|r| r.key.part.sound == PartSound::Audio(p))
                .map(|r| r.name.clone())
                .or_else(|| pending.part_file(p).map(str::to_owned))
                .map_or(PartName::Numbered(p), PartName::Named)
        };
        let base_file = pending.file_name();
        let override_candidates: Vec<(String, String)> = project
            .diffs
            .iter()
            .filter(|d| !d.file.eq_ignore_ascii_case(&base_file))
            .map(|d| (d.file.clone(), d.label.clone()))
            .collect();
        let override_summary = pending
            .overrides
            .diffs
            .iter()
            .map(|d| {
                (
                    d.file.clone(),
                    d.label.clone(),
                    d.add.len(),
                    d.remove.len(),
                    d.volume.is_some(),
                    pending.diff_slider_body_count(&d.file),
                )
            })
            .collect();
        let (slider_body_count, slider_file_count) = pending.slider_body_counts();
        let placed = pending.placed(project);
        let inst_notes: usize = pending
            .plan
            .instruments
            .iter()
            .filter(|i| !i.skipped)
            .map(|i| i.notes.len())
            .sum();
        let inst_moments: usize = pending
            .plan
            .instruments
            .iter()
            .filter(|i| !i.skipped)
            .map(|i| i.events().len())
            .sum();
        let total_hits = placed.len().saturating_sub(inst_moments) + inst_notes;
        Self {
            file_name: base_file,
            path: pending.path.clone(),
            label: pending.source.label.clone(),
            mode: pending.source.mode,
            rows: pending
                .plan
                .rows
                .iter()
                .map(|row| HsRowView {
                    row: row.clone(),
                    target: pending.target(row, project),
                })
                .collect(),
            instruments: pending.plan.instruments.clone(),
            rack_entries: pending.plan.rack_entries(),
            group_keysounds: pending.choices.group_keysounds,
            detected_keysounds: pending.plan.detected_keysounds,
            overflow_keysounds: pending.plan.overflow_keysounds,
            broken: pending
                .plan
                .broken
                .iter()
                .map(|b| {
                    (
                        pending.part_label(b.above),
                        pending.part_label(b.below),
                        b.times.clone(),
                    )
                })
                .collect(),
            check: pending.plan.check.clone(),
            mixes: pending
                .mixes()
                .into_iter()
                .map(|m| {
                    (
                        m.file,
                        m.parts.iter().map(|&(p, g)| (part_name(p), g)).collect(),
                        m.residual,
                    )
                })
                .collect(),
            replace_volume: pending.replace_volume,
            volume_points: pending.source.volume.points.len(),
            project_has_volume: !project.volume.is_empty(),
            reorder_existing: pending.reorder_existing,
            existing_order_conflict: pending.existing_order_conflict,
            override_candidates,
            override_diffs: pending.override_diffs.clone(),
            override_summary,
            extra_channels: pending.overrides.extra_rows.len(),
            bodies: pending.source.bodies.clone(),
            import_slider_bodies: pending.import_slider_bodies,
            slider_body_count,
            slider_file_count,
            unreadable: pending.unreadable.clone(),
            copy_failed: pending.copy_failed.clone(),
            settings: pending.settings,
            merged: pending
                .choices
                .merged
                .iter()
                .map(|(from, into)| {
                    (
                        *from,
                        pending.part_label(*from),
                        pending.merge_target_label(*into),
                    )
                })
                .collect(),
            sources: mapset_difficulties(&project.mapset_dir),
            new_ids: pending.new_ids(project).into_iter().collect(),
            hits: total_hits,
            ghosts: placed.into_iter().collect(),
            has_changes: pending.has_changes(project),
        }
    }
}

/// The `.osu` files of a mapset folder, named by their `[Version]` in the file name.
fn mapset_difficulties(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("osu")))
        .map(|p| {
            let canonical = p.canonicalize().unwrap_or(p);
            let name = canonical
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let label = match (name.rfind('['), name.rfind(']')) {
                (Some(a), Some(b)) if a < b => name[a + 1..b].to_owned(),
                _ => name,
            };
            (label, canonical)
        })
        .collect();
    out.sort_by_key(|a| a.0.to_lowercase());
    out
}
