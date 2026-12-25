//! What the worker sends back for drawing: the app-wide state and the open project.

use super::{
    Outcome,
    import_view::{HsImportView, ImportView},
};
use crate::{
    editor::render_data::{Layer, Objects, Wave},
    i18n,
};
use hs_core::{ChannelId, NoteKey, Project, SampleSource};
use hs_session::keysounds::PresetInfo;
use hs_session::{
    Session, library_folders::Libraries, settings::AppSettings, template_folder::Listing,
};
use std::collections::BTreeMap;
use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
};

/// A reload in words: what changed, and what was left alone (keysounds.md §12.12).
/// `offered` says the file changed and a reload is being offered, rather than done
/// (D-151: one Fluent message each, so no sentence is pieced together from fragments).
pub fn reload_summary(r: &hs_session::LinkReport, offered: bool) -> String {
    let count = |key: &str, count: usize| i18n::tf(key, &[("count", count.into())]);
    let mut parts = vec![i18n::tf(
        if offered {
            "worker-reload-offered"
        } else {
            "worker-reload-done"
        },
        &[
            ("name", r.name.as_str().into()),
            ("added", r.added.into()),
            ("removed", r.removed.into()),
        ],
    )];
    if r.changed > 0 {
        parts.push(count("worker-reload-changed", r.changed));
    }
    if r.kept > 0 {
        parts.push(count("worker-reload-kept", r.kept));
    }
    if r.missing > 0 {
        parts.push(count("worker-reload-missing", r.missing));
    }
    if r.new_sources > 0 {
        parts.push(count("worker-reload-new-sources", r.new_sources));
    }
    parts.join(" · ")
}

/// What a saved mapping couldn't use, if anything, as a notice.
pub(super) fn map_notice(name: &str, problems: &[String]) -> Option<Outcome> {
    (!problems.is_empty()).then(|| {
        Outcome::Notice(i18n::tf(
            "worker-map-problems",
            &[
                ("name", name.into()),
                ("problems", problems.join("; ").into()),
            ],
        ))
    })
}

/// The SoundFonts in the settings list with their presets, or why one can't be read
/// (D-100).
pub type SoundFonts = Arc<Vec<(PathBuf, Result<Vec<PresetInfo>, String>)>>;

pub struct Snapshot {
    pub settings: AppSettings,
    pub skin_ready: bool,
    /// The drums model setting points at a file (D-71).
    pub model_ready: bool,
    /// `onnxruntime.dll` / `libonnxruntime.so` / `libonnxruntime.dylib` is present (D-72, D-168).
    pub runtime_ready: bool,
    /// The model that `make-drums-model` wrote, once it exists (D-121).
    pub made_model: Option<PathBuf>,
    pub recent_exists: Vec<bool>,
    /// The Songs folder the mapset picker lists: the setting, else the one found in
    /// the standard osu! install (D-82). `None` when neither is a folder.
    pub songs_dir: Option<PathBuf>,
    /// `songs_dir` was found, not chosen.
    pub songs_detected: bool,
    /// The projects folder setting is a folder.
    pub projects_ready: bool,
    pub warning: Option<hs_session::Notice>,
    pub active: Option<Arc<ProjectView>>,
    /// Every library folder's listing (D-195). The app's scanner owns them and puts
    /// them here each frame; the worker never fills it.
    pub library: Option<Arc<Libraries>>,
    /// What each library folder's row says (D-195), in the settings' order; filled by
    /// the app like `library`.
    pub library_status: Vec<crate::library_scanner::RootState>,
    /// The presets of each SoundFont in the settings list (D-100), or why it can't be read.
    pub soundfonts: SoundFonts,
    /// The hitsound templates the user saved (D-216).
    pub templates: Arc<Listing>,
}

pub struct ProjectView {
    pub file: PathBuf,
    pub project: Project,
    pub available_diffs: Vec<String>,
    pub length_ms: f64,
    pub stem_ready: bool,
    /// The separated stem no longer matches the song (D-73, D-111).
    pub stem_outdated: bool,
    /// True when the active difficulty uses a different song audio file than Base (D-193).
    pub active_audio_differs: bool,
    /// File name of the active layer's song audio (e.g. `audio 0.9x.mp3`).
    pub active_audio_name: Option<String>,
    /// File name of Base's reference song audio (e.g. `audio.ogg`).
    pub reference_audio_name: Option<String>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub dirty: bool,
    pub warnings: Vec<hs_session::Notice>,
    pub waveform: Arc<Wave>,
    pub layer: Layer,
    pub mapset_changed: Arc<AtomicBool>,
    /// Every difficulty's object times, for the piano roll's guides (D-97).
    pub guides: Arc<BTreeMap<String, Vec<hs_core::Ms>>>,
    /// Notes whose key their source has no sample for (D-99).
    pub missing_keys: BTreeMap<ChannelId, Vec<NoteKey>>,
    /// A MIDI import waiting in the import tab (D-101). `project` already shows it.
    pub import: Option<Arc<ImportView>>,
    /// A hitsound import waiting in its tab (D-139). `project` already shows it.
    pub hs_import: Option<Arc<HsImportView>>,
    /// Set when a linked MIDI file changes on disk (D-104).
    pub midi_changed: Arc<AtomicBool>,
    /// The linked MIDI files' names, by link index, for the menus (keysounds.md §12.12).
    pub links: Vec<String>,
    /// Direct-export backups in `<project>/backups/`, newest first (D-149).
    pub backups: Arc<Vec<hs_export::BackupEntry>>,
    /// Editor bookmarks of the shown difficulty (the reference on Base), sorted (D-159).
    pub bookmarks: Arc<Vec<hs_core::Ms>>,
    /// Kiai ranges of the shown difficulty (the reference on Base); an open range ends
    /// at `i32::MAX` for the UI to clamp to the song length (D-159).
    pub kiai_ranges: Arc<Vec<(hs_core::Ms, hs_core::Ms)>>,
    /// Every difficulty's bookmarks and Kiai ranges, built alongside `guides`, so the
    /// Base ruler follows the Guide difficulty it shows (D-154, D-159).
    pub guide_cues: Arc<BTreeMap<String, hs_session::GuideCues>>,
    /// Every difficulty's objects, built alongside `guides`, for the Base layer's
    /// read-only osu!-style Guide strip (D-154).
    pub guide_objects: Arc<BTreeMap<String, Objects>>,
    /// Custom indices with and without each channel's level curve, for the channels
    /// that have one (D-179).
    pub level_costs: BTreeMap<ChannelId, (usize, usize)>,
    /// What each channel on *Mix in* costs in custom indices: with it, and on Keep
    /// (D-188).
    pub stacked_costs: BTreeMap<ChannelId, (usize, usize)>,
    /// Distinct song audio files in the open mapset (when > 1, Project settings offers a
    /// song audio selector).
    pub audio_choices: Vec<hs_session::AudioChoice>,
    /// The reference difficulty `.osu` filename currently supplying Base audio & timing.
    pub reference_diff: Option<String>,
    /// Each sample channel's file and what its shaping does to it (D-203), for the
    /// channels whose file could be read.
    pub samples: BTreeMap<ChannelId, SampleShape>,
}

/// What Channel settings shows about a sample channel's file (D-203): its waveform,
/// what the channel's shaping makes of it, and what that shaping costs (D-188). The
/// worker reads these so the UI never decodes audio (D-48).
#[derive(Debug, Clone)]
pub struct SampleShape {
    pub wave: Arc<hs_session::SampleWave>,
    /// The shaped sample's peak, clipping, impact time and length; `None` when it
    /// couldn't be rendered.
    pub stats: Option<hs_session::ProcessStats>,
    /// Custom indices with the shaping and without it; only for a shaped channel.
    pub fx_file_cost: Option<(usize, usize)>,
}

/// Every sample channel's [`SampleShape`] in the shown project (D-203). Waves and
/// shaped renders are cached by the session, so this reads files only once.
pub(super) fn sample_shapes(session: &mut Session) -> BTreeMap<ChannelId, SampleShape> {
    let costs = session.fx_file_costs();
    let files: Vec<(ChannelId, PathBuf, hs_core::SampleFx)> = session
        .shown()
        .channels
        .iter()
        .filter(|c| !c.is_instrument())
        .filter_map(|c| match &c.sample {
            SampleSource::File { path } => Some((c.id, path.clone(), c.sample_fx)),
            SampleSource::SkinDefault => None,
        })
        .collect();
    files
        .into_iter()
        .filter_map(|(id, path, fx)| {
            let wave = session.sample_wave(&path)?;
            let stats = if fx.to_key().is_none() {
                Some(wave.raw_stats)
            } else {
                session.sample_fx_stats(&path, &fx)
            };
            let fx_file_cost = costs.get(&id).copied();
            Some((
                id,
                SampleShape {
                    wave,
                    stats,
                    fx_file_cost,
                },
            ))
        })
        .collect()
}

/// A channel's shaping once its sample is replaced (D-203): gain, clipping and speed
/// suit the channel and stay; trims and fades belonged to the old file and go.
pub fn replaced_sample_fx(fx: hs_core::SampleFx) -> hs_core::SampleFx {
    hs_core::SampleFx {
        start_ms: 0,
        end_ms: None,
        fade_out_ms: 0,
        anti_click_in: false,
        ..fx
    }
}

impl ProjectView {
    /// Whether a hit is a ghost of a pending import, and whether grouping moved it.
    pub fn ghost(&self, key: &(ChannelId, hs_core::Ms)) -> Option<bool> {
        if let Some(import) = &self.import
            && import.ghosts.contains(key)
        {
            return Some(import.grouped.contains(key));
        }
        self.hs_import
            .as_ref()
            .is_some_and(|i| i.ghosts.contains(key))
            .then_some(false)
    }

    /// Whether a channel exists only once a pending import is done.
    pub fn pending_channel(&self, id: ChannelId) -> bool {
        self.import
            .as_ref()
            .is_some_and(|i| i.new_ids.contains(&id))
            || self
                .hs_import
                .as_ref()
                .is_some_and(|i| i.new_ids.contains(&id))
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "passes the worker's cached view data so unchanged fields aren't rebuilt per edit"
    )]
    pub(super) fn new(
        session: &Session,
        set_clashes: bool,
        mapset_changed: Arc<AtomicBool>,
        midi_changed: Arc<AtomicBool>,
        waveform: Arc<Wave>,
        guides: Arc<BTreeMap<String, Vec<hs_core::Ms>>>,
        guide_cues: Arc<BTreeMap<String, hs_session::GuideCues>>,
        guide_objects: Arc<BTreeMap<String, Objects>>,
        backups: Arc<Vec<hs_export::BackupEntry>>,
        diff_badges: &mut Option<BTreeMap<String, usize>>,
        samples: BTreeMap<ChannelId, SampleShape>,
    ) -> Self {
        let view = session.workspace();
        let layer = Layer::from_session(session, &view, set_clashes, diff_badges);
        Self {
            file: session.file().to_path_buf(),
            project: session.shown().clone(),
            available_diffs: view
                .available_diffs
                .into_iter()
                .map(str::to_owned)
                .collect(),
            length_ms: view.length_ms,
            stem_ready: view.stem_ready,
            stem_outdated: view.stem_outdated,
            active_audio_differs: view.active_audio_differs,
            active_audio_name: view.active_audio_name,
            reference_audio_name: view.reference_audio_name,
            can_undo: view.can_undo,
            can_redo: view.can_redo,
            dirty: view.dirty,
            warnings: view.warnings,
            waveform,
            layer,
            mapset_changed,
            guides,
            missing_keys: session.instruments.missing_keys.clone(),
            import: session
                .import
                .as_ref()
                .map(|pending| Arc::new(ImportView::new(pending, session))),
            hs_import: session
                .hs_import
                .as_ref()
                .map(|pending| Arc::new(HsImportView::new(pending, session))),
            midi_changed,
            links: session
                .project
                .midi_links
                .iter()
                .map(|l| {
                    l.path.file_name().map_or_else(
                        || l.path.display().to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    )
                })
                .collect(),
            backups,
            bookmarks: session.bookmarks(),
            kiai_ranges: session.kiai_ranges(),
            guide_cues,
            guide_objects,
            level_costs: session.level_costs(),
            stacked_costs: session.stacked_costs(),
            audio_choices: session.audio_choices(),
            reference_diff: session.reference_file().map(str::to_owned),
            samples,
        }
    }
}
