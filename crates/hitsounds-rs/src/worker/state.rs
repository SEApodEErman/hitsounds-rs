//! The worker thread's own state: settings, dialogs, and opening, creating and closing projects.

use super::{
    Outcome, PendingAudioChoice, Reply,
    autosave::{Autosave, Open},
    drums_model::{made_model, runtime_path},
    folders::{detect_songs_dir, songs_cache},
    run::{active, free_project_path, is_under, read_presets},
    snapshot::{ProjectView, Snapshot, SoundFonts, sample_shapes},
};
#[cfg(not(windows))]
use crate::file_dialog;
#[cfg(windows)]
use crate::platform::Owner;
use crate::{
    editor::render_data::{Objects, Wave},
    file_dialog::{Kind, Spec},
    i18n, theme,
};
use eframe::egui::Context;
use hs_core::project::Monitor;
use hs_session::{
    OnMapsetChange, Session, Settings, recovery, songs::SongIndex, template_folder::Listing,
};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    time::Instant,
};

/// A newly opened or created session paired with its mapset and MIDI change flags.
type NewSession = (Session, Arc<AtomicBool>, Arc<AtomicBool>);

pub(super) struct State {
    ctx: Context,
    #[cfg(windows)]
    owner: Owner,
    #[cfg(not(windows))]
    dialogs: file_dialog::Client,
    pub(super) settings: Settings,
    mapset_changed: Arc<AtomicBool>,
    /// Set by the session when a linked MIDI file changes (D-104).
    pub(super) midi_changed: Arc<AtomicBool>,
    pub(super) waveform: Option<(u32, Monitor, Arc<Wave>)>,
    pub(super) guides: Option<Arc<BTreeMap<String, Vec<hs_core::Ms>>>>,
    pub(super) guide_cues: Option<Arc<BTreeMap<String, hs_session::GuideCues>>>,
    pub(super) guide_objects: Option<Arc<BTreeMap<String, Objects>>>,
    pub(super) backups: Option<Arc<Vec<hs_export::BackupEntry>>>,
    pub(super) diff_badges: Option<BTreeMap<String, usize>>,
    pub(super) project_view: Option<Arc<ProjectView>>,
    /// The Songs folder of the standard osu! install, looked up once (D-82).
    pub(super) detected_songs: Option<PathBuf>,
    soundfonts: SoundFonts,
    /// Where templates are kept, and the list of them (D-216).
    pub(super) templates_dir: Option<PathBuf>,
    pub(super) templates: Arc<Listing>,
    /// What the file dialogs of the current job returned (D-127).
    pub(super) picked: RefCell<Vec<PathBuf>>,
    pub(super) recovery_dir: Option<PathBuf>,
    pub(super) autosave: Autosave,
}

/// A file dialog that remembers what the user chose, so the server of a network path
/// they pick is trusted (D-127). Windows opens it here, owned by the main window; the
/// other OSes open it on the UI thread (cross-platform.md §17.9, `file_dialog`).
pub(super) struct Picker<'a> {
    spec: Spec,
    picked: &'a RefCell<Vec<PathBuf>>,
    #[cfg(windows)]
    owner: &'a Owner,
    #[cfg(not(windows))]
    dialogs: &'a file_dialog::Client,
}

impl Picker<'_> {
    pub(super) fn add_filter(
        mut self,
        name: impl Into<String>,
        extensions: &[impl ToString],
    ) -> Self {
        let extensions = extensions.iter().map(ToString::to_string).collect();
        self.spec.filters.push((name.into(), extensions));
        self
    }

    pub(super) fn set_directory<P: AsRef<Path>>(mut self, path: P) -> Self {
        self.spec.directory = Some(path.as_ref().to_path_buf());
        self
    }

    fn set_file_name(mut self, name: impl Into<String>) -> Self {
        self.spec.file_name = Some(name.into());
        self
    }

    pub(super) fn pick_file(self) -> Option<PathBuf> {
        self.run(Kind::PickFile)
    }

    pub(super) fn pick_folder(self) -> Option<PathBuf> {
        self.run(Kind::PickFolder)
    }

    fn save_file(self) -> Option<PathBuf> {
        self.run(Kind::SaveFile)
    }

    pub(super) fn run(mut self, kind: Kind) -> Option<PathBuf> {
        self.spec.kind = kind;
        #[cfg(windows)]
        let picked = self.spec.run_blocking(self.owner);
        #[cfg(not(windows))]
        let picked = self.dialogs.run(self.spec);
        Self::keep(self.picked, picked)
    }

    fn keep(list: &RefCell<Vec<PathBuf>>, path: Option<PathBuf>) -> Option<PathBuf> {
        if let Some(path) = &path {
            list.borrow_mut().push(path.clone());
        }
        path
    }
}

impl State {
    pub(super) fn new(
        ctx: Context,
        #[cfg(windows)] owner: Owner,
        #[cfg(not(windows))] dialogs: file_dialog::Client,
        settings_path: Option<PathBuf>,
        recovery_dir: Option<PathBuf>,
        templates_dir: Option<PathBuf>,
    ) -> Self {
        // App-wide settings: skin folder, recent projects, library (D-40, D-41, D-45).
        let settings = Settings::load(settings_path);
        let mut state = Self {
            ctx,
            #[cfg(windows)]
            owner,
            #[cfg(not(windows))]
            dialogs,
            settings,
            mapset_changed: Arc::default(),
            midi_changed: Arc::default(),
            waveform: None,
            guides: None,
            guide_cues: None,
            guide_objects: None,
            backups: None,
            diff_badges: None,
            project_view: None,
            detected_songs: detect_songs_dir(),
            soundfonts: Arc::default(),
            templates_dir,
            templates: Arc::default(),
            picked: RefCell::default(),
            recovery_dir,
            autosave: Autosave::default(),
        };
        state.list_templates();
        state
    }

    /// The Songs folder in use and whether it was found rather than chosen.
    pub(super) fn songs_dir(&self) -> (Option<PathBuf>, bool) {
        match self.settings.value.songs_dir.as_deref() {
            Some(dir) => (dir.is_dir().then(|| dir.to_path_buf()), false),
            None => (self.detected_songs.clone(), true),
        }
    }

    pub(super) fn reply(
        &mut self,
        replies: &Sender<Reply>,
        session: &mut Option<Session>,
        result: Result<Option<Outcome>, String>,
    ) -> bool {
        if let Some(session) = session
            && self.project_view.is_none()
        {
            // D-203: read first, while the session can still fill its caches.
            let samples = sample_shapes(session);
            let version = session.playback.waveform_version;
            let monitor = session.project.audio.monitor;
            if !self
                .waveform
                .as_ref()
                .is_some_and(|(v, m, _)| *v == version && *m == monitor)
            {
                self.waveform = Some((version, monitor, Arc::new(Wave::new(session.waveform()))));
            }
            let wave = self
                .waveform
                .as_ref()
                .expect("waveform cache is populated")
                .2
                .clone();
            let guides = Arc::clone(
                self.guides
                    .get_or_insert_with(|| Arc::new(session.object_times())),
            );
            let guide_cues = Arc::clone(
                self.guide_cues
                    .get_or_insert_with(|| Arc::new(session.guide_cues())),
            );
            let guide_objects = Arc::clone(self.guide_objects.get_or_insert_with(|| {
                Arc::new(
                    session
                        .object_timelines()
                        .into_iter()
                        .map(|(file, timeline)| (file, Objects::reference(timeline)))
                        .collect(),
                )
            }));
            let backups = Arc::clone(
                self.backups
                    .get_or_insert_with(|| Arc::new(session.backups())),
            );
            self.project_view = Some(Arc::new(ProjectView::new(
                session,
                self.settings.value.warns_set_clashes(),
                self.mapset_changed.clone(),
                self.midi_changed.clone(),
                wave,
                guides,
                guide_cues,
                guide_objects,
                backups,
                &mut self.diff_badges,
                samples,
            )));
        }
        let settings = self.settings.value.clone();
        if !self
            .soundfonts
            .iter()
            .map(|(p, _)| p)
            .eq(settings.soundfonts.iter())
        {
            // Read only when the list changes: a SoundFont can be hundreds of MB.
            self.soundfonts = Arc::new(
                settings
                    .soundfonts
                    .iter()
                    .map(|path| (path.clone(), read_presets(path)))
                    .collect(),
            );
        }
        let (songs_dir, songs_detected) = self.songs_dir();
        let snapshot = Snapshot {
            songs_dir,
            songs_detected,
            projects_ready: settings.projects_dir.as_deref().is_some_and(Path::is_dir),
            skin_ready: settings.skin_dir.as_deref().is_some_and(Path::is_dir),
            model_ready: settings
                .separation_model
                .as_deref()
                .is_some_and(Path::is_file),
            runtime_ready: runtime_path().is_file(),
            made_model: made_model(),
            recent_exists: settings.recent.iter().map(|p| p.file.is_file()).collect(),
            settings,
            warning: self.settings.warning.clone(),
            active: self.project_view.clone(),
            library: None,
            library_status: Vec::new(),
            soundfonts: self.soundfonts.clone(),
            templates: self.templates.clone(),
        };
        let sent = replies.send(Reply { snapshot, result }).is_ok();
        self.ctx.request_repaint();
        sent
    }

    pub(super) fn dialog(&self, title: &str) -> Picker<'_> {
        Picker {
            spec: Spec::new(Kind::PickFile, title),
            picked: &self.picked,
            #[cfg(windows)]
            owner: &self.owner,
            #[cfg(not(windows))]
            dialogs: &self.dialogs,
        }
    }

    /// A recovery copy left by a run that ended without the user deciding (D-131),
    /// newest first. A copy a running hitsounds-rs is still writing isn't one.
    pub(super) fn recovery_offer(&self) -> Option<Outcome> {
        let dir = self.recovery_dir.as_deref()?;
        recovery::list_trusted(dir, &self.settings.value.network_trust())
            .into_iter()
            .find(|copy| !crate::update::runs_this_app(copy.pid))
            .map(Outcome::Recoverable)
    }

    /// Keeps the recovery copy of the open project current (D-131): written while it
    /// has unsaved changes, removed once it has none or the user closed it.
    pub(super) fn autosave(&mut self, slot: &Option<Session>, idle: bool) {
        if let Some(dir) = self.recovery_dir.as_deref() {
            self.autosave
                .sync(dir, Open::of(slot), idle, Instant::now());
        }
    }

    /// On shutdown, removes this run's recovery copy only when the user approved the
    /// exit or nothing is unsaved (D-131). Otherwise the copy stays so the next run
    /// can offer it back, and it is first brought up to date with the project in
    /// memory (`Autosave::finish`).
    pub(super) fn shut_down(&mut self, slot: &Option<Session>, approved: bool) {
        match self.recovery_dir.as_deref() {
            Some(dir) => self
                .autosave
                .finish(dir, Open::of(slot), approved, Instant::now()),
            None => self.autosave.closed = true,
        }
    }

    /// Trusts the servers of paths the user chose (D-127) and gives the open project
    /// the app's trust, which also follows changed folder settings.
    pub(super) fn trust<P: AsRef<Path>>(
        &mut self,
        chosen: impl IntoIterator<Item = P>,
        slot: &mut Option<Session>,
    ) {
        for path in chosen {
            self.settings.trust_chosen(path.as_ref());
        }
        if let Some(session) = slot {
            session.set_network_trust(self.settings.value.network_trust());
        }
    }

    fn watcher(&self, changed: Arc<AtomicBool>, midi: Arc<AtomicBool>) -> OnMapsetChange {
        let ctx = self.ctx.clone();
        Arc::new(move |path| {
            // The session reports a linked MIDI file by its own path (D-104).
            let is_midi = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("mid") || e.eq_ignore_ascii_case("midi"));
            if is_midi {
                midi.store(true, Ordering::Relaxed);
            } else {
                changed.store(true, Ordering::Relaxed);
            }
            ctx.request_repaint();
        })
    }

    fn set_project(
        &mut self,
        slot: &mut Option<Session>,
        mut session: Session,
        changed: Arc<AtomicBool>,
        midi: Arc<AtomicBool>,
    ) {
        self.settings
            .remember_project(session.file(), &session.project, session.skin_dir());
        self.mapset_changed = changed;
        self.midi_changed = midi;
        self.waveform = None;
        self.guides = None;
        self.guide_cues = None;
        self.guide_objects = None;
        self.backups = None;
        self.diff_badges = None;
        // Each session opens its own audio engine, so it starts at the app's levels.
        let _ = session.set_levels(&self.settings.value.levels);
        let _ = session.set_keep_pitch(self.settings.value.keeps_pitch());
        session.set_network_trust(self.settings.value.network_trust());
        *slot = Some(session);
    }

    /// Creates a project for `mapset`: in the projects folder when one is set (D-82),
    /// else where the user says. `None` = cancelled.
    fn new_session(
        &self,
        mapset: &Path,
        reference_diff: Option<String>,
    ) -> Result<Option<NewSession>, String> {
        let name = mapset.file_name().map_or_else(
            || i18n::t("worker-new-project").into(),
            |p| p.to_string_lossy(),
        );
        let projects = self
            .settings
            .value
            .projects_dir
            .as_deref()
            .filter(|dir| dir.is_dir() && !is_under(dir, mapset));
        let file = if let Some(dir) = projects {
            free_project_path(dir, &name)
        } else {
            let mut dialog = self
                .dialog(&i18n::t("worker-dialog-create-project"))
                .add_filter(i18n::t("worker-filter-project"), &["hsproj"])
                .set_file_name(format!("{name}.hsproj"));
            // Start where the last project went, so new ones collect in one place.
            let last = self
                .settings
                .value
                .recent
                .iter()
                .find_map(|r| r.file.parent()?.parent().filter(|d| d.is_dir()));
            if let Some(dir) = last.map(Path::to_path_buf).or_else(dirs::document_dir) {
                dialog = dialog.set_directory(dir);
            }
            let Some(file) = dialog.save_file() else {
                return Ok(None);
            };
            file
        };
        let changed = Arc::default();
        let midi = Arc::default();
        let session = Session::create_with_reference(
            self.watcher(Arc::clone(&changed), Arc::clone(&midi)),
            mapset,
            &file,
            self.settings.value.skin_dir.clone(),
            reference_diff,
        )?;
        Ok(Some((session, changed, midi)))
    }

    /// Checks whether `mapset` uses more than one distinct song audio file across its
    /// readable difficulties. If so, returns a [`PendingAudioChoice`] so the UI warns
    /// the user and lets them choose which audio to use before creating the project.
    pub(super) fn multi_audio_prompt(
        &self,
        mapset: &Path,
        import_osu: Option<&Path>,
    ) -> Result<Option<PendingAudioChoice>, String> {
        let resolved = mapset
            .canonicalize()
            .map_err(|e| format!("{}: {e}", mapset.display()))?;
        let parsed = hs_session::mapset::Mapset::read(&resolved)?;
        let preferred = import_osu.and_then(|osu| {
            let parent = osu.parent()?.canonicalize().ok()?;
            (parent == resolved)
                .then(|| osu.file_name()?.to_str().map(str::to_owned))
                .flatten()
        });
        let choices = parsed.audio_choices(preferred.as_deref());
        if choices.len() <= 1 {
            return Ok(None);
        }
        let imported_index = preferred.as_deref().and_then(|pref| {
            choices
                .iter()
                .position(|c| c.diff_files.iter().any(|f| f.eq_ignore_ascii_case(pref)))
        });
        let default_index = imported_index.unwrap_or(0);
        Ok(Some(PendingAudioChoice {
            mapset: resolved,
            import_osu: import_osu.map(Path::to_path_buf),
            choices,
            default_index,
            imported_index,
        }))
    }

    /// Opens a project. When its mapset folder is gone, the cached Songs list is asked
    /// where it went (D-82); if it doesn't know, the shell asks the user.
    pub(super) fn open(
        &mut self,
        slot: &mut Option<Session>,
        path: &Path,
    ) -> Result<Option<Outcome>, String> {
        let picked = self.picked.take();
        self.trust(picked, slot);
        let changed = Arc::default();
        let midi = Arc::default();
        match Session::open_or_moved(
            self.watcher(Arc::clone(&changed), Arc::clone(&midi)),
            path,
            self.settings.value.skin_dir.clone(),
            &self.settings.value.network_trust(),
        )? {
            hs_session::OpenOutcome::Moved(moved) => {
                let found = songs_cache()
                    .and_then(|cache| SongIndex::load(&cache))
                    .filter(|index| Some(&index.root) == self.songs_dir().0.as_ref())
                    .and_then(|index| index.relocate(&moved.mapset_dir, &moved.diff_files));
                let Some(found) = found else {
                    return Ok(Some(Outcome::MapsetMoved {
                        file: path.to_path_buf(),
                        moved,
                    }));
                };
                self.open_relocated(slot, path, &found)?;
                Ok(Some(Outcome::Notice(i18n::tf(
                    "worker-mapset-moved",
                    &[("folder", found.display().to_string().into())],
                ))))
            }
            hs_session::OpenOutcome::Opened(session) => {
                self.set_project(slot, *session, changed, midi);
                Ok(None)
            }
        }
    }

    pub(super) fn open_relocated(
        &mut self,
        slot: &mut Option<Session>,
        path: &Path,
        mapset: &Path,
    ) -> Result<(), String> {
        let picked = self.picked.take();
        self.trust(picked, slot);
        let changed = Arc::default();
        let midi = Arc::default();
        let session = Session::open_relocated(
            self.watcher(Arc::clone(&changed), Arc::clone(&midi)),
            path,
            self.settings.value.skin_dir.clone(),
            mapset,
            &self.settings.value.network_trust(),
        )?;
        self.set_project(slot, session, changed, midi);
        Ok(())
    }

    pub(super) fn create(
        &mut self,
        slot: &mut Option<Session>,
        mapset: &Path,
        reference_diff: Option<String>,
    ) -> Result<Option<Outcome>, String> {
        if reference_diff.is_none()
            && let Some(prompt) = self.multi_audio_prompt(mapset, None)?
        {
            return Ok(Some(Outcome::ChooseAudio(prompt)));
        }
        let Some((session, changed, midi)) = self.new_session(mapset, reference_diff.clone())?
        else {
            return Ok(reference_diff
                .map(|_| Outcome::Notice(i18n::t("worker-project-creation-cancelled"))));
        };
        let file = session.file().to_path_buf();
        self.set_project(slot, session, changed, midi);
        let folder = file
            .parent()
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(Some(Outcome::Created(i18n::tf(
            "worker-project-created",
            &[("folder", folder.into())],
        ))))
    }

    pub(super) fn create_and_import_hitsounds(
        &mut self,
        slot: &mut Option<Session>,
        mapset: &Path,
        osu: &Path,
        reference_diff: Option<String>,
    ) -> Result<Option<Outcome>, String> {
        let (source, _) = hs_session::hitsound_import::read_source(osu)?;
        let Some((session, changed, midi)) = self.new_session(mapset, reference_diff.clone())?
        else {
            return Ok(reference_diff
                .map(|_| Outcome::Notice(i18n::t("worker-project-creation-cancelled"))));
        };
        self.set_project(slot, session, changed, midi);
        let picked = self.picked.take();
        self.trust(picked, slot);
        active(slot)?.begin_hitsound_import(osu, theme::channel_default)?;
        Ok(Some(Outcome::Created(i18n::tf(
            "worker-read-hitsounds",
            &[("difficulty", source.label.as_str().into())],
        ))))
    }

    pub(super) fn change_settings(
        &mut self,
        edit: impl FnOnce(&mut Settings) -> Result<(), String>,
    ) -> Result<(), String> {
        let before = self.settings.value.clone();
        match edit(&mut self.settings) {
            Ok(()) => {
                self.settings.warning = None;
                Ok(())
            }
            Err(error) => {
                self.settings.value = before;
                Err(error)
            }
        }
    }

    pub(super) fn skin(
        &mut self,
        slot: &mut Option<Session>,
        path: Option<PathBuf>,
    ) -> Result<(), String> {
        self.change_settings(|settings| settings.set_skin_dir(path))?;
        if let Some(session) = slot {
            session.set_skin_dir(self.settings.value.skin_dir.clone());
        }
        Ok(())
    }
}
