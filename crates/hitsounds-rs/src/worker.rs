//! Disk, decoding, and audio schedule rebuilds run here (D-48, D-55).

#[cfg(not(windows))]
use crate::file_dialog;
use crate::{
    editor::model::{Layer, Objects, Wave},
    export_view::{ExportRequest, ExportReview, LineDiff},
    file_dialog::{Kind, Spec},
    i18n,
    platform::Owner,
    theme,
};
use eframe::egui::Context;
use hs_core::{
    ChannelId, ChannelKind, ChannelProps, DiffProps, Edit, InstrumentSource, NoteKey, Project,
    SampleSource, instrument::MiddleC, midi::SourceKey, project::Monitor,
};
use hs_session::keysounds::{Font, PresetInfo};
use hs_session::midi_import::{ImportChange, PendingImport};
use hs_session::{
    Clock, Levels, OnMapsetChange, Session, Settings, Transport, import,
    library::{self, Libraries},
    recovery,
    separation::{self, Request, SeparatedStem},
    settings::AppSettings,
    songs::SongIndex,
};
use osu_format::{Hitsound, SampleSet};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

/// What the app is waiting on: a running job, or the settings load at startup. Control
/// flow matches on this, never on the text the status bar shows, so the text can be
/// translated (D-151).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    LoadingSettings,
    CreatingProject,
    ReadingHitsounds,
    SplittingHitsounds,
    UpdatingHitsoundImport,
    Auditioning,
    ImportingHitsounds,
    ChangingMapset,
    OpeningProject,
    ClosingProject,
    RestoringRecovery,
    DiscardingRecovery,
    ClosingApp,
    SavingProject,
    RefreshingMapset,
    UpdatingSkinFolder,
    UpdatingSongsFolder,
    UpdatingProjectsFolder,
    UpdatingLibraryFolders,
    SavingSettings,
    UpdatingStem,
    CheckingModel,
    CopyingToLibrary,
    AddingChannels,
    AddingStarterKit,
    WritingModelScript,
    PreparingSeparation,
    UpdatingFallback,
    Undoing,
    Redoing,
    SwitchingMonitor,
    SwitchingLayer,
    UpdatingTimeline,
    AddingChannel,
    LoadingSample,
    LoadingKit,
    RenderingSoundFont,
    UpdatingKit,
    UpdatingSoundFonts,
    ReadingMidi,
    UpdatingMidiImport,
    SavingMidiMap,
    CheckingMidiLinks,
    ReloadingMidi,
    UnlinkingMidi,
    ImportingMidi,
    BuildingExportPreview,
    ComparingOsuLines,
    WritingExport,
    RestoringBackup,
}

impl Busy {
    pub fn label(self) -> String {
        i18n::t(match self {
            Self::LoadingSettings => "busy-loading-settings",
            Self::CreatingProject => "busy-creating-project",
            Self::ReadingHitsounds => "busy-reading-hitsounds",
            Self::SplittingHitsounds => "busy-splitting-hitsounds",
            Self::UpdatingHitsoundImport => "busy-updating-hitsound-import",
            Self::Auditioning => "busy-auditioning",
            Self::ImportingHitsounds => "busy-importing-hitsounds",
            Self::ChangingMapset => "busy-changing-mapset",
            Self::OpeningProject => "busy-opening-project",
            Self::ClosingProject => "busy-closing-project",
            Self::RestoringRecovery => "busy-restoring-recovery",
            Self::DiscardingRecovery => "busy-discarding-recovery",
            Self::ClosingApp => "busy-closing-app",
            Self::SavingProject => "busy-saving-project",
            Self::RefreshingMapset => "busy-refreshing-mapset",
            Self::UpdatingSkinFolder => "busy-updating-skin-folder",
            Self::UpdatingSongsFolder => "busy-updating-songs-folder",
            Self::UpdatingProjectsFolder => "busy-updating-projects-folder",
            Self::UpdatingLibraryFolders => "busy-updating-library-folders",
            Self::SavingSettings => "busy-saving-settings",
            Self::UpdatingStem => "busy-updating-stem",
            Self::CheckingModel => "busy-checking-model",
            Self::CopyingToLibrary => "busy-copying-to-library",
            Self::AddingChannels => "busy-adding-channels",
            Self::AddingStarterKit => "busy-adding-starter-kit",
            Self::WritingModelScript => "busy-writing-model-script",
            Self::PreparingSeparation => "busy-preparing-separation",
            Self::UpdatingFallback => "busy-updating-fallback",
            Self::Undoing => "busy-undoing",
            Self::Redoing => "busy-redoing",
            Self::SwitchingMonitor => "busy-switching-monitor",
            Self::SwitchingLayer => "busy-switching-layer",
            Self::UpdatingTimeline => "busy-updating-timeline",
            Self::AddingChannel => "busy-adding-channel",
            Self::LoadingSample => "busy-loading-sample",
            Self::LoadingKit => "busy-loading-kit",
            Self::RenderingSoundFont => "busy-rendering-sound-font",
            Self::UpdatingKit => "busy-updating-kit",
            Self::UpdatingSoundFonts => "busy-updating-sound-fonts",
            Self::ReadingMidi => "busy-reading-midi",
            Self::UpdatingMidiImport => "busy-updating-midi-import",
            Self::SavingMidiMap => "busy-saving-midi-map",
            Self::CheckingMidiLinks => "busy-checking-midi-links",
            Self::ReloadingMidi => "busy-reloading-midi",
            Self::UnlinkingMidi => "busy-unlinking-midi",
            Self::ImportingMidi => "busy-importing-midi",
            Self::BuildingExportPreview => "busy-building-export-preview",
            Self::ComparingOsuLines => "busy-comparing-osu-lines",
            Self::WritingExport => "busy-writing-export",
            Self::RestoringBackup => "busy-restoring-backup",
        })
    }

    /// The export page stays put while these run.
    pub fn locks_export(self) -> bool {
        matches!(self, Self::WritingExport | Self::RestoringBackup)
    }

    /// A failure of these belongs on the export page as well as in a toast.
    pub fn is_export(self) -> bool {
        matches!(
            self,
            Self::BuildingExportPreview
                | Self::ComparingOsuLines
                | Self::WritingExport
                | Self::RestoringBackup
        )
    }
}

pub enum Job {
    /// A new project; asks for the mapset folder.
    Create,
    /// A new project for this mapset folder, chosen in the mapset picker (D-82).
    CreateFrom(PathBuf),
    /// Finish creating a project after the user chose which song audio file to use in a
    /// mapset with multiple `AudioFilename`s (optionally opening hitsound import on `import_osu`).
    CreateWithAudio {
        mapset: PathBuf,
        reference_diff: String,
        import_osu: Option<PathBuf>,
    },
    /// A new project from a hitsounded difficulty (D-139): this `.osu`, or one asked
    /// for, its mapset found as D-66 does, and the hitsound import tab open on it.
    ImportHitsounds(Option<PathBuf>),
    /// Read a hitsounded difficulty into the open project's hitsound import tab
    /// (D-139); `None` asks for it.
    HitsoundImport(Option<PathBuf>),
    /// A change made in the hitsound import tab.
    HsImport(hs_session::hs_import::HsChange),
    /// Play a row of the hitsound import.
    HsAudition(hs_core::import::plan::RowKey),
    /// Play a short arpeggio preview of a folded keysound instrument row.
    HsAuditionInstrument(usize),
    /// Play a mixed file of the hitsound import, or its rebuild from the parts.
    HsAuditionMix {
        file: String,
        rebuilt: bool,
    },
    /// Import the pending hitsounds as one undo step.
    CommitHs,
    CancelHs,
    /// Point the open project at another mapset folder (D-67); asks for the folder.
    ChangeMapset,
    /// Point the open project at this mapset folder, chosen in the picker (D-67, D-82).
    SetMapset(PathBuf),
    Open,
    OpenRecent(PathBuf),
    /// Open a project whose mapset folder moved, with the mapset at `mapset`, or at a
    /// folder the user is asked for (D-82).
    OpenRelocated {
        file: PathBuf,
        mapset: Option<PathBuf>,
    },
    Close,
    /// Reopen a project with the unsaved changes of this recovery copy (D-131).
    Recover(PathBuf),
    /// Drop this recovery copy (D-131).
    DiscardRecovery(PathBuf),
    /// The app is closing; `approved` records whether the user approved the exit (D-131).
    Shutdown {
        approved: bool,
    },
    Save,
    Refresh {
        automatic: bool,
    },
    ChooseSkin,
    ClearSkin,
    /// The osu! Songs folder the mapset picker lists (D-82).
    ChooseSongs,
    /// Back to the Songs folder of the standard osu! install.
    ClearSongs,
    /// Where new projects go without asking (D-82).
    ChooseProjectsDir,
    ClearProjectsDir,
    /// Pick a library folder. A whole drive or the home folder is asked about first
    /// (D-195).
    AddLibrary,
    /// Add this library folder: it was confirmed, or needs no asking (D-195).
    AddLibraryFolder(PathBuf),
    RemoveLibrary(PathBuf),
    /// Take one entry off the Browser's Recent, or all of them with `None` (D-198).
    ForgetLibraryRecent(Option<PathBuf>),
    /// Add a library folder or sample to the Browser's Favourites, or take it off
    /// (D-198).
    ToggleFavourite(PathBuf),
    ForgetRecent(PathBuf),
    ReduceMotion(Option<bool>),
    /// Turn the startup update check on or off (D-84).
    UpdateChecks(bool),
    /// Keep the song's pitch when slowed (D-90).
    KeepPitch(bool),
    /// Let a plain click add a Hit volume point (D-123).
    PlainClickVolume(bool),
    /// Lock the playhead when the song overview is clicked or dragged (D-194).
    OverviewLockPlayhead(bool),
    /// List where sample sets merge in the Difficulty review (D-125).
    SetClashWarnings(bool),
    /// Save the changed keyboard shortcuts (D-92).
    Keybinds(std::collections::BTreeMap<String, Vec<String>>),
    UiScale(Option<f32>),
    /// Save the interface language (D-150); `None` follows Windows.
    Language(Option<String>),
    /// Save and apply the listening levels (D-77).
    Levels(Levels),
    ImportStem,
    RemoveStem,
    /// Copy files into a library folder (D-124).
    AddToLibrary {
        folder: PathBuf,
        files: Vec<PathBuf>,
    },
    /// A sample channel for each file, as one undo step (D-124).
    NewChannels(Vec<PathBuf>),
    /// The four starter drum kit channels, as one undo step (D-155).
    AddStarterKit,
    /// Use the user's drums model file for separation (D-71): this file, or one picked
    /// in a file dialog.
    ChooseModel(Option<PathBuf>),
    /// Write the model scripts to their folder and show them in Explorer (D-121).
    MakeModelScript,
    ClearModel,
    /// Prepare a drum separation of the song (D-70); it runs on its own thread.
    Separate,
    /// Make a finished separation the project's stem, as one undo step (D-72).
    ApplySeparation(Box<SeparatedStem>),
    Fallback(hs_core::FallbackTarget),
    History {
        redo: bool,
    },
    Monitor(Monitor),
    SelectLayer(Option<String>),
    Edit(Edit),
    AddChannel,
    UseSample {
        channel: Option<ChannelId>,
        path: Option<PathBuf>,
    },
    /// Choose a sample for a channel and load it whole, its silence kept (D-189).
    UseSampleWhole(ChannelId),
    AuditionFile(PathBuf),
    /// Play a kit folder from the Browser: a few notes around middle C (D-114).
    AuditionKit(PathBuf),
    AuditionChannel(ChannelId),
    /// Make a sample file the project's default hitnormal, as one undo step (D-202).
    /// `None` asks for the file.
    ImportDefaultHitnormal(Option<PathBuf>),
    /// Play the project's default hitnormal once (D-202).
    AuditionDefaultHitnormal,
    /// Loop a pattern in preview at the tempo of the red line at this song time
    /// (D-206).
    StartPatternLoop(hs_core::PatternId, f64),
    /// End a pattern loop and put the song back (D-206).
    StopPatternLoop,
    /// Play one key of an instrument channel once (D-97).
    AuditionNote {
        channel: ChannelId,
        key: u8,
        length: hs_core::Ms,
    },
    /// Use a kit folder on an instrument channel, or on a new one (D-99). `None` asks
    /// for the folder.
    UseKit {
        channel: Option<ChannelId>,
        path: Option<PathBuf>,
    },
    /// Use a SoundFont preset on an instrument channel, or on a new one (D-100).
    UseSoundFont {
        channel: Option<ChannelId>,
        path: PathBuf,
        bank: u16,
        preset: u8,
    },
    /// Read a kit channel's files under another middle-C convention, and remember it
    /// for the kit (D-99).
    KitMiddleC {
        channel: ChannelId,
        middle_c: MiddleC,
    },
    /// Add a SoundFont to the app-wide list (D-100); asks for the file. With a target,
    /// the preset picker then opens on it for that target (D-116).
    AddSoundFont(Option<crate::editor::presets::PresetFor>),
    /// Read a MIDI file into the import tab (D-101); `None` asks for it.
    ImportMidi(Option<PathBuf>),
    /// A change made in the MIDI import tab.
    MidiImport(ImportChange),
    /// Use a library sample for a drum source of the pending import (§12.9).
    MidiSample {
        source: SourceKey,
        path: PathBuf,
    },
    /// Use a kit folder for an instrument source of the pending import.
    MidiKit {
        source: SourceKey,
        path: PathBuf,
    },
    /// Use a SoundFont preset for an instrument source of the pending import.
    MidiSoundFont {
        source: SourceKey,
        path: PathBuf,
        bank: u16,
        preset: u8,
    },
    /// Save the import's mapping under a name, for the next imports (§12.9).
    SaveMidiMap(String),
    /// Start the import's rows from a saved mapping, or from the defaults with `None`.
    UseMidiMap(Option<String>),
    /// See which linked MIDI files changed since they were imported (D-104).
    CheckMidiLinks,
    /// Reload one linked MIDI file, or every changed one with `None` (§12.12).
    ReloadMidi(Option<usize>),
    /// Open the import tab on a link's stored settings (§12.12).
    EditMidiLink(usize),
    /// Drop a link and keep what it imported.
    UnlinkMidi(usize),
    /// Import as one undo step.
    CommitMidi,
    CancelMidi,
    RemoveSoundFont(PathBuf),
    /// Sets a custom file for a mapset or per-set default slider sound (D-142).
    UseSliderDefaultSample {
        sound: hs_core::packing::SliderSound,
        set: Option<SampleSet>,
        path: Option<PathBuf>,
    },
    /// Sets a custom slide or whistle file on one or more sliders in a difficulty (D-144, D-147).
    UseSliderBodySample {
        file: String,
        slider_times: Vec<hs_core::Ms>,
        sound: hs_core::packing::SliderSound,
        path: Option<PathBuf>,
    },
    /// Auditions a configured slider sample (D-142, D-144).
    AuditionSliderSample {
        sample: hs_core::SliderSample,
        set: SampleSet,
        sound: hs_core::packing::SliderSound,
    },
    BuildExport(ExportRequest),
    ReadDiff(String),
    WriteExport,
    /// Restore a direct-export backup into the mapset (D-149).
    RestoreBackup(String),
}

impl Job {
    /// The paths the user chose in the UI to open or use: picked in the mapset picker
    /// or the Browser, dropped or pasted from Explorer (D-127). A path the job only
    /// names, such as a recent project or a library folder to remove, isn't one.
    fn chosen_paths(&self) -> Vec<PathBuf> {
        match self {
            Self::CreateFrom(path)
            | Self::SetMapset(path)
            | Self::ChooseModel(Some(path))
            | Self::UseSample {
                path: Some(path), ..
            }
            | Self::UseSliderDefaultSample {
                path: Some(path), ..
            }
            | Self::ImportDefaultHitnormal(Some(path))
            | Self::UseSliderBodySample {
                path: Some(path), ..
            }
            | Self::UseKit {
                path: Some(path), ..
            }
            | Self::UseSoundFont { path, .. }
            | Self::ImportMidi(Some(path))
            | Self::HitsoundImport(Some(path))
            | Self::ImportHitsounds(Some(path))
            | Self::MidiSample { path, .. }
            | Self::MidiKit { path, .. }
            | Self::MidiSoundFont { path, .. }
            | Self::OpenRelocated {
                mapset: Some(path), ..
            } => vec![path.clone()],
            Self::CreateWithAudio {
                mapset, import_osu, ..
            } => {
                let mut paths = vec![mapset.clone()];
                if let Some(osu) = import_osu {
                    paths.push(osu.clone());
                }
                paths
            }
            Self::AddToLibrary { files, .. } | Self::NewChannels(files) => files.clone(),
            _ => Vec::new(),
        }
    }

    /// What the status bar shows while this job runs.
    pub fn busy(&self) -> Busy {
        match self {
            Self::Create
            | Self::CreateFrom(_)
            | Self::CreateWithAudio {
                import_osu: None, ..
            } => Busy::CreatingProject,
            Self::ImportHitsounds(_)
            | Self::CreateWithAudio {
                import_osu: Some(_),
                ..
            } => Busy::ReadingHitsounds,
            Self::HitsoundImport(_) => Busy::SplittingHitsounds,
            Self::HsImport(hs_session::hs_import::HsChange::Settings(_)) => {
                Busy::SplittingHitsounds
            }
            Self::HsImport(_) | Self::CancelHs => Busy::UpdatingHitsoundImport,
            Self::HsAudition(_) | Self::HsAuditionInstrument(_) | Self::HsAuditionMix { .. } => {
                Busy::Auditioning
            }
            Self::CommitHs => Busy::ImportingHitsounds,
            Self::ChangeMapset | Self::SetMapset(_) => Busy::ChangingMapset,
            Self::Open | Self::OpenRecent(_) | Self::OpenRelocated { .. } => Busy::OpeningProject,
            Self::Close => Busy::ClosingProject,
            Self::Recover(_) => Busy::RestoringRecovery,
            Self::DiscardRecovery(_) => Busy::DiscardingRecovery,
            Self::Shutdown { .. } => Busy::ClosingApp,
            Self::Save => Busy::SavingProject,
            Self::Refresh { .. } => Busy::RefreshingMapset,
            Self::ChooseSkin | Self::ClearSkin => Busy::UpdatingSkinFolder,
            Self::ChooseSongs | Self::ClearSongs => Busy::UpdatingSongsFolder,
            Self::ChooseProjectsDir | Self::ClearProjectsDir => Busy::UpdatingProjectsFolder,
            Self::AddLibrary
            | Self::AddLibraryFolder(_)
            | Self::RemoveLibrary(_)
            | Self::ForgetLibraryRecent(_)
            | Self::ToggleFavourite(_) => Busy::UpdatingLibraryFolders,
            Self::ForgetRecent(_)
            | Self::ReduceMotion(_)
            | Self::UpdateChecks(_)
            | Self::KeepPitch(_)
            | Self::PlainClickVolume(_)
            | Self::OverviewLockPlayhead(_)
            | Self::SetClashWarnings(_)
            | Self::Keybinds(_)
            | Self::UiScale(_)
            | Self::Levels(_)
            | Self::Language(_) => Busy::SavingSettings,
            Self::ImportStem | Self::RemoveStem | Self::ApplySeparation(_) => Busy::UpdatingStem,
            Self::ChooseModel(_) => Busy::CheckingModel,
            Self::AddToLibrary { .. } => Busy::CopyingToLibrary,
            Self::NewChannels(_) => Busy::AddingChannels,
            Self::AddStarterKit => Busy::AddingStarterKit,
            Self::MakeModelScript => Busy::WritingModelScript,
            Self::ClearModel => Busy::SavingSettings,
            Self::Separate => Busy::PreparingSeparation,
            Self::Fallback(_) => Busy::UpdatingFallback,
            Self::History { redo: false } => Busy::Undoing,
            Self::History { redo: true } => Busy::Redoing,
            Self::Monitor(_) => Busy::SwitchingMonitor,
            Self::SelectLayer(_) => Busy::SwitchingLayer,
            Self::Edit(_) => Busy::UpdatingTimeline,
            Self::AddChannel => Busy::AddingChannel,
            Self::UseSample { .. }
            | Self::UseSampleWhole(_)
            | Self::UseSliderDefaultSample { .. }
            | Self::ImportDefaultHitnormal(_)
            | Self::UseSliderBodySample { .. } => Busy::LoadingSample,
            Self::AuditionFile(_)
            | Self::AuditionKit(_)
            | Self::AuditionChannel(_)
            | Self::AuditionDefaultHitnormal
            | Self::StartPatternLoop(..)
            | Self::StopPatternLoop
            | Self::AuditionNote { .. }
            | Self::AuditionSliderSample { .. } => Busy::Auditioning,
            Self::UseKit { .. } => Busy::LoadingKit,
            Self::UseSoundFont { .. } => Busy::RenderingSoundFont,
            Self::KitMiddleC { .. } => Busy::UpdatingKit,
            Self::AddSoundFont(_) | Self::RemoveSoundFont(_) => Busy::UpdatingSoundFonts,
            Self::ImportMidi(_) => Busy::ReadingMidi,
            Self::MidiImport(_)
            | Self::MidiSample { .. }
            | Self::MidiKit { .. }
            | Self::MidiSoundFont { .. }
            | Self::UseMidiMap(_)
            | Self::CancelMidi => Busy::UpdatingMidiImport,
            Self::SaveMidiMap(_) => Busy::SavingMidiMap,
            Self::CheckMidiLinks => Busy::CheckingMidiLinks,
            Self::ReloadMidi(_) => Busy::ReloadingMidi,
            Self::EditMidiLink(_) => Busy::ReadingMidi,
            Self::UnlinkMidi(_) => Busy::UnlinkingMidi,
            Self::CommitMidi => Busy::ImportingMidi,
            Self::BuildExport(_) => Busy::BuildingExportPreview,
            Self::ReadDiff(_) => Busy::ComparingOsuLines,
            Self::WriteExport => Busy::WritingExport,
            Self::RestoreBackup(_) => Busy::RestoringBackup,
        }
    }

    fn changes_project_view(&self) -> bool {
        !matches!(
            self,
            Self::DiscardRecovery(_)
                | Self::Shutdown { .. }
                | Self::ReduceMotion(_)
                | Self::UpdateChecks(_)
                | Self::KeepPitch(_)
                | Self::PlainClickVolume(_)
                | Self::OverviewLockPlayhead(_)
                | Self::Keybinds(_)
                | Self::UiScale(_)
                | Self::Language(_)
                | Self::Levels(_)
                | Self::ForgetRecent(_)
                | Self::ChooseSongs
                | Self::ClearSongs
                | Self::ChooseProjectsDir
                | Self::ClearProjectsDir
                | Self::AuditionFile(_)
                | Self::AuditionKit(_)
                | Self::AuditionChannel(_)
                | Self::AuditionDefaultHitnormal
                | Self::StartPatternLoop(..)
                | Self::StopPatternLoop
                | Self::AuditionNote { .. }
                | Self::AuditionSliderSample { .. }
                | Self::HsAudition(_)
                | Self::HsAuditionInstrument(_)
                | Self::HsAuditionMix { .. }
                | Self::AddToLibrary { .. }
                | Self::ForgetLibraryRecent(_)
                | Self::ToggleFavourite(_)
                | Self::ReadDiff(_)
                | Self::ChooseModel(_)
                | Self::MakeModelScript
                | Self::ClearModel
                | Self::Separate
        )
    }

    fn invalidates_guides(&self) -> bool {
        matches!(
            self,
            Self::Create
                | Self::CreateFrom(_)
                | Self::CreateWithAudio { .. }
                | Self::ImportHitsounds(_)
                | Self::ChangeMapset
                | Self::SetMapset(_)
                | Self::Open
                | Self::OpenRecent(_)
                | Self::OpenRelocated { .. }
                | Self::Close
                | Self::Recover(_)
                | Self::Refresh { .. }
                | Self::History { .. }
                | Self::RestoreBackup(_)
        )
    }

    fn invalidates_backups(&self) -> bool {
        matches!(
            self,
            Self::Create
                | Self::CreateFrom(_)
                | Self::CreateWithAudio { .. }
                | Self::ImportHitsounds(_)
                | Self::Open
                | Self::OpenRecent(_)
                | Self::OpenRelocated { .. }
                | Self::Close
                | Self::Recover(_)
                | Self::Refresh { .. }
                | Self::WriteExport
                | Self::RestoreBackup(_)
        )
    }

    fn invalidates_badges(&self) -> bool {
        self.changes_project_view()
            && !matches!(
                self,
                Self::SelectLayer(_)
                    | Self::Save
                    | Self::Monitor(_)
                    | Self::BuildExport(_)
                    | Self::WriteExport
                    | Self::CheckMidiLinks
            )
    }
}

/// A reload in words: what changed, and what was left alone (§12.12). `offered` says
/// the file changed and a reload is being offered, rather than done (D-151: one
/// Fluent message each, so no sentence is pieced together from fragments).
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
fn map_notice(name: &str, problems: &[String]) -> Option<Outcome> {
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
    pub library_status: Vec<crate::scanner::RootState>,
    /// The presets of each SoundFont in the settings list (D-100), or why it can't be read.
    pub soundfonts: SoundFonts,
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
    /// The linked MIDI files' names, by link index, for the menus (§12.12).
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
fn sample_shapes(session: &mut Session) -> BTreeMap<ChannelId, SampleShape> {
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

/// What the MIDI import tab shows (design.md §12.9).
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
    /// The saved mapping its rows started from, if any (§12.9).
    pub map: Option<String>,
    /// The link whose settings are being edited; applying reloads it (§12.12).
    pub link: Option<usize>,
    /// Channels that exist only once the import is done.
    pub new_ids: BTreeSet<ChannelId>,
    /// The hits and note moments it adds, drawn as ghosts.
    pub ghosts: BTreeSet<(ChannelId, hs_core::Ms)>,
    /// Those of them grouping moved (§12.11).
    pub grouped: BTreeSet<(ChannelId, hs_core::Ms)>,
}

impl ImportView {
    fn new(pending: &PendingImport, session: &Session) -> Self {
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

/// One row of the hitsound import tab (design.md §13.5).
#[derive(Debug, Clone)]
pub struct HsRowView {
    pub row: hs_core::import::plan::Row,
    pub target: hs_session::hs_import::Target,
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

/// What the hitsound import tab shows (design.md §13.5).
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
    /// Unified rack order interleaving sample rows and folded instruments 1:1 with the rack.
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
    /// Whether committing makes any change (hits, channels, overrides, volume, mute, reorder).
    pub has_changes: bool,
}

impl HsImportView {
    fn new(pending: &hs_session::hs_import::PendingHitsounds, session: &Session) -> Self {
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
    fn new(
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

pub struct Reply {
    pub snapshot: Snapshot,
    pub result: Result<Option<Outcome>, String>,
}

/// A multi-audio mapset waiting for the user to choose which song audio file to use
/// during project creation.
#[derive(Debug, Clone)]
pub struct PendingAudioChoice {
    pub mapset: PathBuf,
    pub import_osu: Option<PathBuf>,
    pub choices: Vec<hs_session::AudioChoice>,
    pub default_index: usize,
    /// Index of the choice that actually matched `import_osu`, if any.
    pub imported_index: Option<usize>,
}

pub enum Outcome {
    Notice(String),
    SelectChannel(ChannelId),
    /// Select a channel and say something about it.
    Selected {
        id: ChannelId,
        notice: Option<String>,
    },
    ExportPreview(Box<ExportReview>),
    ExportDiff(LineDiff),
    Exported(hs_session::CompletedExport),
    BackupRestored(hs_export::RestoreReport),
    /// Start this separation on its own thread.
    Separate(Box<Request>),
    /// A project was just created; the shell may offer to separate its drums.
    Created(String),
    /// Files went into the library (D-124): say so and show this one in the Browser.
    LibraryAdded {
        notice: String,
        show: Option<PathBuf>,
        /// The folder the files went into, for the scanner to re-read (D-195).
        folder: PathBuf,
    },
    /// The picked library folder is a whole drive or the home folder: ask before adding
    /// it (D-195).
    ConfirmLibrary {
        path: PathBuf,
        home: bool,
    },
    /// Select what an import added (D-101), optionally announcing a concise summary.
    SelectHits {
        hits: Vec<(ChannelId, hs_core::Ms)>,
        notice: Option<String>,
    },
    /// Linked MIDI files changed on disk (D-104): offer to reload them.
    LinksChanged(Vec<hs_session::LinkReport>),
    /// A SoundFont was added for this target: open the preset picker on it (D-116).
    PickPreset {
        path: PathBuf,
        target: crate::editor::presets::PresetFor,
    },
    /// This project's mapset folder is gone and the cached Songs list has no match;
    /// the shell asks where it is now (D-82).
    MapsetMoved {
        file: PathBuf,
        moved: hs_session::MovedMapset,
    },
    /// The mapset uses multiple song audio files; ask the user which one to use before
    /// creating the project.
    ChooseAudio(PendingAudioChoice),
    /// A recovery copy of an unsaved project was found at start (D-131).
    Recoverable(recovery::Recovery),
}

pub struct Worker {
    session: Arc<Mutex<Option<Session>>>,
    pub jobs: Sender<Job>,
    pub replies: Receiver<Reply>,
    /// Whether the user approved closing the app (D-131).
    exit_approved: bool,
    /// Joined on drop, so the last job (D-131's shutdown) finishes before the app ends.
    thread: Option<thread::JoinHandle<()>>,
    /// The file dialogs the worker asks the UI thread for (§17.9). Dropped before the
    /// join, which cancels a dialog still open.
    #[cfg(not(windows))]
    dialogs: Option<file_dialog::Host>,
}

impl Worker {
    pub fn start(ctx: Context, owner: Owner) -> std::io::Result<Self> {
        Self::start_in(ctx, owner, settings_file(), recovery_folder())
    }

    #[cfg(test)]
    pub(crate) fn start_for_test(ctx: Context, recovery_dir: PathBuf) -> std::io::Result<Self> {
        Self::start_in(ctx, Owner::for_test(), None, Some(recovery_dir))
    }

    fn start_in(
        ctx: Context,
        owner: Owner,
        settings_path: Option<PathBuf>,
        recovery_dir: Option<PathBuf>,
    ) -> std::io::Result<Self> {
        let (send_job, jobs) = mpsc::channel::<Job>();
        let (replies, receive_reply) = mpsc::channel();
        let session = Arc::new(Mutex::new(None));
        let slot = Arc::clone(&session);
        // What the worker opens its file dialogs with: the window that owns them on
        // Windows, the UI thread's dialog host elsewhere (§17.9).
        #[cfg(windows)]
        let opener = owner;
        #[cfg(not(windows))]
        let (opener, dialogs) = {
            let _ = owner;
            file_dialog::channel(&ctx)
        };
        let thread = thread::Builder::new()
            .name("hitsounds-rs-worker".into())
            .spawn(move || {
                let mut state = State::new(ctx, opener, settings_path, recovery_dir);
                let offer = state.recovery_offer();
                if !state.reply(&replies, &mut None, Ok(offer)) {
                    return;
                }
                loop {
                    // D-131: waking when idle writes the recovery copy of a change that
                    // no later job follows.
                    let job = match jobs.recv_timeout(AUTOSAVE_IDLE) {
                        Ok(job) => Some(job),
                        Err(mpsc::RecvTimeoutError::Timeout) => None,
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    };
                    let mut session = slot.lock().expect("worker owns session mutations");
                    let Some(job) = job else {
                        state.autosave(&session, true);
                        continue;
                    };
                    if let Job::Shutdown { approved } = job {
                        state.shut_down(&session, approved);
                        continue;
                    }
                    if job.changes_project_view() {
                        state.project_view = None;
                    }
                    if job.invalidates_guides() {
                        state.guides = None;
                        state.guide_cues = None;
                        state.guide_objects = None;
                    }
                    if job.invalidates_backups() {
                        state.backups = None;
                    }
                    if job.invalidates_badges() {
                        state.diff_badges = None;
                    }
                    // D-127: paths the user chose in the UI are trusted before the
                    // job uses them, and what a dialog picked once it returns.
                    state.trust(job.chosen_paths(), &mut session);
                    let result = state.run(job, &mut session);
                    let picked = state.picked.take();
                    state.trust(picked, &mut session);
                    state.autosave(&session, false);
                    if !state.reply(&replies, &mut session, result) {
                        break;
                    }
                }
            })?;
        Ok(Self {
            session,
            jobs: send_job,
            replies: receive_reply,
            exit_approved: false,
            thread: Some(thread),
            #[cfg(not(windows))]
            dialogs: Some(dialogs),
        })
    }

    /// Marks this exit as approved by the user so shutdown may remove the recovery copy
    /// (D-131).
    pub fn approve_exit(&mut self) {
        self.exit_approved = true;
    }

    #[cfg(all(test, not(windows)))]
    pub(crate) fn poll_pending_dialog_for_test(&mut self) -> bool {
        let Some(host) = &mut self.dialogs else {
            return false;
        };
        host.poll(|_| Box::pin(std::future::pending()));
        host.is_open()
    }

    /// Opens and polls the file dialogs the worker asked for, on the UI thread (§17.9).
    /// Windows opens them on the worker itself, so there is nothing to do there.
    #[cfg(not(windows))]
    pub fn poll_dialogs(&mut self, window: &eframe::Frame) {
        if let Some(host) = &mut self.dialogs {
            host.poll(|spec| file_dialog::start_rfd(spec, window));
        }
    }

    #[cfg(windows)]
    pub fn poll_dialogs(&mut self, _window: &eframe::Frame) {}

    pub fn clock(&self) -> Option<Clock> {
        Some(self.session.try_lock().ok()?.as_ref()?.playback.clock())
    }

    /// The pattern looping in preview and the beat it is on (D-206). `Err` while the
    /// worker holds the session.
    pub fn pattern_loop(&self) -> Result<Option<(hs_core::PatternId, f64)>, ()> {
        let session = self.session.try_lock().map_err(|_| ())?;
        Ok(session.as_ref().and_then(hs_session::Session::pattern_loop))
    }

    /// `Err(action)` when the worker thread currently holds the session lock.
    pub fn transport(&self, action: Transport) -> Result<Result<(), String>, Transport> {
        let Ok(session) = self.session.try_lock() else {
            return Err(action);
        };
        let Some(session) = session.as_ref() else {
            return Ok(Err(i18n::t("worker-playback-busy")));
        };
        Ok(session.transport(action))
    }

    /// Applies levels at once while a fader is dragged; `Job::Levels` saves them
    /// (D-77). A busy worker just skips this frame's update.
    pub fn preview_levels(&self, levels: &Levels) {
        if let Ok(session) = self.session.try_lock()
            && let Some(session) = session.as_ref()
        {
            let _ = session.set_levels(levels);
        }
    }
}

/// How long the worker waits for a job before writing a recovery copy (D-131).
const AUTOSAVE_IDLE: Duration = Duration::from_secs(3);
/// While jobs keep coming, the copy is written at most this often.
const AUTOSAVE_BUSY: Duration = Duration::from_secs(10);

impl Drop for Worker {
    /// The app is closing: tell the worker (unless unwinding from a panic) so it removes
    /// the recovery copy only when the user approved the exit or nothing is unsaved, and
    /// keeps it otherwise (D-131).
    fn drop(&mut self) {
        if !thread::panicking() {
            let _ = self.jobs.send(Job::Shutdown {
                approved: self.exit_approved,
            });
        }
        // Closing the channel ends the worker's loop.
        self.jobs = mpsc::channel().0;
        // A dialog still open is cancelled, so a job waiting on it ends (§17.9).
        #[cfg(not(windows))]
        drop(self.dialogs.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The recovery copy of the open project (D-131).
#[derive(Default)]
struct Autosave {
    /// The project file the copy is for.
    tracked: Option<PathBuf>,
    /// What the copy holds, so an unchanged project isn't written again.
    written: Option<Project>,
    /// When the copy was last written, for the busy interval. Cleared once the project
    /// is clean, because no copy is left to protect then.
    last: Option<Instant>,
    /// Whether this run wrote the copy. A copy left by an earlier run that the user
    /// didn't restore stays until they discard it or this run writes its own.
    ours: bool,
    /// After shutdown, nothing is written.
    closed: bool,
}

/// What the recovery copy needs to know of the open session.
struct Open<'a> {
    file: &'a Path,
    dirty: bool,
    project: &'a Project,
}

impl<'a> Open<'a> {
    fn of(slot: &'a Option<Session>) -> Option<Self> {
        slot.as_ref().map(|session| Self {
            file: session.file(),
            dirty: session.dirty(),
            project: &session.project,
        })
    }
}

impl Autosave {
    /// Keeps the copy of the open project current (D-131): written while it has unsaved
    /// changes, removed once it has none or the user closed it. After a write, a busy
    /// worker (`idle` false) waits [`AUTOSAVE_BUSY`] before the next one; an idle wake
    /// writes at once. `now` is the time of the call.
    fn sync(&mut self, dir: &Path, open: Option<Open<'_>>, idle: bool, now: Instant) {
        if self.closed {
            return;
        }
        let current = open.as_ref().map(|open| open.file.to_path_buf());
        if self.tracked != current {
            // Closed or replaced after the save prompt, so its copy is no longer needed.
            if let Some(old) = self.tracked.take().filter(|_| self.ours) {
                recovery::remove(dir, &old);
            }
            *self = Self {
                tracked: current,
                ..Self::default()
            };
        }
        let Some(open) = open else {
            return;
        };
        if !open.dirty {
            if self.written.take().is_some() {
                recovery::remove(dir, open.file);
            }
            // The copy is gone, so the next change gets one at once. Otherwise an edit
            // right after a save would wait out the busy interval of a copy that no
            // longer exists, and an exit in that window would leave none.
            self.last = None;
            return;
        }
        if self.written.as_ref() == Some(open.project)
            || (!idle
                && self
                    .last
                    .is_some_and(|t| now.saturating_duration_since(t) < AUTOSAVE_BUSY))
        {
            return;
        }
        // A failed write leaves the last copy; the next change tries again.
        if recovery::write(dir, open.file, open.project).is_ok() {
            self.written = Some(open.project.clone());
            self.ours = true;
        }
        self.last = Some(now);
    }

    /// Shutdown. The copy is removed only when the user approved the exit or nothing is
    /// unsaved. Otherwise the exit was not the user's decision and the copy stays for
    /// the next run to offer back, so it is first brought up to date: the busy
    /// interval may be holding back the newest edit, and a copy that lags behind loses
    /// it (D-131).
    fn finish(&mut self, dir: &Path, open: Option<Open<'_>>, approved: bool, now: Instant) {
        let unsaved = open.as_ref().is_some_and(|open| open.dirty);
        if approved || !unsaved {
            if let Some(file) = self.tracked.as_ref().filter(|_| self.ours) {
                recovery::remove(dir, file);
            }
        } else {
            self.sync(dir, open, true, now);
        }
        self.closed = true;
    }
}

/// A newly opened or created session paired with its mapset and MIDI change flags.
type NewSession = (Session, Arc<AtomicBool>, Arc<AtomicBool>);

struct State {
    ctx: Context,
    #[cfg(windows)]
    owner: Owner,
    #[cfg(not(windows))]
    dialogs: file_dialog::Client,
    settings: Settings,
    mapset_changed: Arc<AtomicBool>,
    /// Set by the session when a linked MIDI file changes (D-104).
    midi_changed: Arc<AtomicBool>,
    waveform: Option<(u32, Monitor, Arc<Wave>)>,
    guides: Option<Arc<BTreeMap<String, Vec<hs_core::Ms>>>>,
    guide_cues: Option<Arc<BTreeMap<String, hs_session::GuideCues>>>,
    guide_objects: Option<Arc<BTreeMap<String, Objects>>>,
    backups: Option<Arc<Vec<hs_export::BackupEntry>>>,
    diff_badges: Option<BTreeMap<String, usize>>,
    project_view: Option<Arc<ProjectView>>,
    /// The Songs folder of the standard osu! install, looked up once (D-82).
    detected_songs: Option<PathBuf>,
    soundfonts: SoundFonts,
    /// What the file dialogs of the current job returned (D-127).
    picked: RefCell<Vec<PathBuf>>,
    recovery_dir: Option<PathBuf>,
    autosave: Autosave,
}

/// A file dialog that remembers what the user chose, so the server of a network path
/// they pick is trusted (D-127). Windows opens it here, owned by the main window; the
/// other OSes open it on the UI thread (§17.9, `file_dialog`).
struct Picker<'a> {
    spec: Spec,
    picked: &'a RefCell<Vec<PathBuf>>,
    #[cfg(windows)]
    owner: &'a Owner,
    #[cfg(not(windows))]
    dialogs: &'a file_dialog::Client,
}

impl Picker<'_> {
    fn add_filter(mut self, name: impl Into<String>, extensions: &[impl ToString]) -> Self {
        let extensions = extensions.iter().map(ToString::to_string).collect();
        self.spec.filters.push((name.into(), extensions));
        self
    }

    fn set_directory<P: AsRef<Path>>(mut self, path: P) -> Self {
        self.spec.directory = Some(path.as_ref().to_path_buf());
        self
    }

    fn set_file_name(mut self, name: impl Into<String>) -> Self {
        self.spec.file_name = Some(name.into());
        self
    }

    fn pick_file(self) -> Option<PathBuf> {
        self.run(Kind::PickFile)
    }

    fn pick_folder(self) -> Option<PathBuf> {
        self.run(Kind::PickFolder)
    }

    fn save_file(self) -> Option<PathBuf> {
        self.run(Kind::SaveFile)
    }

    fn run(mut self, kind: Kind) -> Option<PathBuf> {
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

/// The Songs folder of the osu!stable install (D-82): the standard place, else
/// wherever the installer registered `osu!.exe` for `.osz` files, or the osu! app on
/// macOS (D-167).
fn detect_songs_dir() -> Option<PathBuf> {
    hs_session::songs::detect_songs_dir().or_else(|| {
        let install = crate::platform::registered_osu_install()?;
        hs_session::songs::songs_dir_of(&install)
    })
}

/// The Skins folder of the same install, found the same way (D-161, D-167).
fn detect_skins_dir() -> Option<PathBuf> {
    hs_session::songs::detect_skins_dir().or_else(|| {
        let install = crate::platform::registered_osu_install()?;
        hs_session::songs::skins_dir_of(&install)
    })
}

/// The cached list of the Songs folder (D-82).
pub fn songs_cache() -> Option<PathBuf> {
    config_folder().map(|dir| dir.join("songs.json"))
}

/// The ONNX Runtime library filename for `target_os` (`std::env::consts::OS`, D-168).
pub fn runtime_lib_name(target_os: &str) -> &'static str {
    match target_os {
        "windows" => "onnxruntime.dll",
        "macos" => "libonnxruntime.dylib",
        _ => "libonnxruntime.so",
    }
}

/// Resolves the ONNX Runtime library path from the running executable `exe` and
/// `target_os` (D-132, D-168): `<app>/Contents/Frameworks/libonnxruntime.dylib` inside
/// a macOS `.app` bundle, otherwise next to the executable.
pub(crate) fn runtime_path_for(exe: &Path, target_os: &str) -> Option<PathBuf> {
    let exe_dir = exe.parent()?;
    let lib = runtime_lib_name(target_os);
    if target_os == "macos"
        && exe_dir.file_name() == Some(std::ffi::OsStr::new("MacOS"))
        && let Some(contents) = exe_dir.parent()
        && contents.file_name() == Some(std::ffi::OsStr::new("Contents"))
        && contents
            .parent()
            .and_then(|app| app.extension())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("app"))
    {
        return Some(contents.join("Frameworks").join(lib));
    }
    Some(exe_dir.join(lib))
}

/// The ONNX Runtime the app ships next to its binary (or in `Contents/Frameworks/` on
/// macOS, D-72, D-168). `HS_ORT_DYLIB` overrides it in dev builds only, so an
/// environment variable can't make a release load another library (D-132). Always a full
/// path: a bare name would be searched for. With no exe folder the path is empty, and
/// separation reports the runtime as missing.
pub fn runtime_path() -> PathBuf {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("HS_ORT_DYLIB") {
        return PathBuf::from(path);
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| runtime_path_for(&exe, std::env::consts::OS))
        .unwrap_or_default()
}

/// The scripts that make the drums model, embedded so a release can write them out
/// (D-121, D-168). The portable archive must stay flat (D-84), so they don't ship as
/// files.
const EXPORT_DRUMS_PY: &str = include_str!("../../../tools/demucs-export/export_drums_onnx.py");
const REFERENCE_PY: &str = include_str!("../../../tools/demucs-export/reference.py");
const MAKE_DRUMS_PS1: &str = include_str!("../../../tools/demucs-export/make-drums-model.ps1");
const MAKE_DRUMS_SH: &str = include_str!("../../../tools/demucs-export/make-drums-model.sh");
// D-133: the packages each script installs, pinned with SHA-256 hashes per platform.
const REQUIREMENTS_WIN_X64: &str = include_str!("../../../tools/demucs-export/requirements.txt");
const REQUIREMENTS_LINUX_X64: &str =
    include_str!("../../../tools/demucs-export/requirements-linux-x86_64.txt");
const REQUIREMENTS_LINUX_ARM64: &str =
    include_str!("../../../tools/demucs-export/requirements-linux-aarch64.txt");
const REQUIREMENTS_MACOS_ARM64: &str =
    include_str!("../../../tools/demucs-export/requirements-macos-arm64.txt");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ModelBundle {
    pub script_name: &'static str,
    pub script_text: &'static str,
    pub executable: bool,
    pub requirements_name: &'static str,
    pub requirements_text: &'static str,
}

/// Picks the model-export script and hash-locked requirements for `(os, arch)`
/// (D-121, D-133, D-168).
pub(crate) fn model_bundle_for(os: &str, arch: &str) -> Result<ModelBundle, String> {
    match (os, arch) {
        ("windows", "x86_64") => Ok(ModelBundle {
            script_name: "make-drums-model.ps1",
            script_text: MAKE_DRUMS_PS1,
            executable: false,
            requirements_name: "requirements.txt",
            requirements_text: REQUIREMENTS_WIN_X64,
        }),
        ("linux", "x86_64") => Ok(ModelBundle {
            script_name: "make-drums-model.sh",
            script_text: MAKE_DRUMS_SH,
            executable: true,
            requirements_name: "requirements-linux-x86_64.txt",
            requirements_text: REQUIREMENTS_LINUX_X64,
        }),
        ("linux", "aarch64") => Ok(ModelBundle {
            script_name: "make-drums-model.sh",
            script_text: MAKE_DRUMS_SH,
            executable: true,
            requirements_name: "requirements-linux-aarch64.txt",
            requirements_text: REQUIREMENTS_LINUX_ARM64,
        }),
        ("macos", "aarch64") => Ok(ModelBundle {
            script_name: "make-drums-model.sh",
            script_text: MAKE_DRUMS_SH,
            executable: true,
            requirements_name: "requirements-macos-arm64.txt",
            requirements_text: REQUIREMENTS_MACOS_ARM64,
        }),
        _ => Err(format!(
            "No locked model-export requirements exist for {os} ({arch})."
        )),
    }
}

/// The file `make-drums-model` writes next to itself by default.
pub const MADE_MODEL: &str = "htdemucs_ft_drums.onnx";

/// Where the model scripts are written: local app data, since the model is 185 MB
/// and shouldn't roam with the profile (D-121).
pub fn model_script_folder() -> Option<PathBuf> {
    local_folder().map(|d| d.join("drums-model"))
}

/// Where recovery copies of unsaved projects go (D-131).
fn recovery_folder() -> Option<PathBuf> {
    local_folder().map(|d| d.join("recovery"))
}

/// The app's folder in local (not roaming) app data, for large or machine-bound files:
/// the drums model (D-121) and downloaded updates (D-128).
pub fn local_folder() -> Option<PathBuf> {
    std::env::var_os("HITSOUNDS_RS_CONFIG_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| dirs::data_local_dir().map(|d| d.join("dev.hitsounds-rs.app")))
}

/// The model the script made, once it exists (D-121).
pub fn made_model() -> Option<PathBuf> {
    Some(model_script_folder()?.join(MADE_MODEL)).filter(|path| path.is_file())
}

/// Writes the model scripts for `(os, arch)` into `folder` and returns the path of the
/// one to run. Only the scripts are replaced; the Python environment and a made model
/// stay.
pub(crate) fn write_model_scripts_for(
    folder: &Path,
    os: &str,
    arch: &str,
) -> Result<PathBuf, String> {
    let bundle = model_bundle_for(os, arch)?;
    let io = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(folder).map_err(io)?;
    for (name, text) in [
        (bundle.script_name, bundle.script_text),
        ("export_drums_onnx.py", EXPORT_DRUMS_PY),
        ("reference.py", REFERENCE_PY),
        (bundle.requirements_name, bundle.requirements_text),
    ] {
        std::fs::write(folder.join(name), text).map_err(io)?;
    }
    #[cfg(unix)]
    if bundle.executable {
        use std::os::unix::fs::PermissionsExt;
        let script = folder.join(bundle.script_name);
        let mut perms = std::fs::metadata(&script).map_err(io)?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&script, perms).map_err(io)?;
    }
    Ok(folder.join(bundle.script_name))
}

/// Writes the model scripts for the current OS and architecture into `folder`.
fn write_model_scripts(folder: &Path) -> Result<PathBuf, String> {
    write_model_scripts_for(folder, std::env::consts::OS, std::env::consts::ARCH)
}

pub fn config_folder() -> Option<PathBuf> {
    std::env::var_os("HITSOUNDS_RS_CONFIG_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| dirs::config_dir().map(|d| d.join("dev.hitsounds-rs.app")))
}

/// App-wide settings (D-40), also peeked at by `main` for the language (D-150).
pub fn settings_file() -> Option<PathBuf> {
    config_folder().map(|d| d.join("settings.json"))
}

impl State {
    fn new(
        ctx: Context,
        #[cfg(windows)] owner: Owner,
        #[cfg(not(windows))] dialogs: file_dialog::Client,
        settings_path: Option<PathBuf>,
        recovery_dir: Option<PathBuf>,
    ) -> Self {
        // App-wide settings: skin folder, recent projects, library (D-40, D-41, D-45).
        let settings = Settings::load(settings_path);
        Self {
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
            picked: RefCell::default(),
            recovery_dir,
            autosave: Autosave::default(),
        }
    }

    /// The Songs folder in use and whether it was found rather than chosen.
    fn songs_dir(&self) -> (Option<PathBuf>, bool) {
        match self.settings.value.songs_dir.as_deref() {
            Some(dir) => (dir.is_dir().then(|| dir.to_path_buf()), false),
            None => (self.detected_songs.clone(), true),
        }
    }

    fn reply(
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
        };
        let sent = replies.send(Reply { snapshot, result }).is_ok();
        self.ctx.request_repaint();
        sent
    }

    fn dialog(&self, title: &str) -> Picker<'_> {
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
    fn recovery_offer(&self) -> Option<Outcome> {
        let dir = self.recovery_dir.as_deref()?;
        recovery::list_trusted(dir, &self.settings.value.network_trust())
            .into_iter()
            .find(|copy| !crate::update::runs_this_app(copy.pid))
            .map(Outcome::Recoverable)
    }

    /// Keeps the recovery copy of the open project current (D-131): written while it
    /// has unsaved changes, removed once it has none or the user closed it.
    fn autosave(&mut self, slot: &Option<Session>, idle: bool) {
        if let Some(dir) = self.recovery_dir.as_deref() {
            self.autosave
                .sync(dir, Open::of(slot), idle, Instant::now());
        }
    }

    /// On shutdown, removes this run's recovery copy only when the user approved the
    /// exit or nothing is unsaved (D-131). Otherwise the copy stays so the next run
    /// can offer it back, and it is first brought up to date with the project in
    /// memory (`Autosave::finish`).
    fn shut_down(&mut self, slot: &Option<Session>, approved: bool) {
        match self.recovery_dir.as_deref() {
            Some(dir) => self
                .autosave
                .finish(dir, Open::of(slot), approved, Instant::now()),
            None => self.autosave.closed = true,
        }
    }

    /// Trusts the servers of paths the user chose (D-127) and gives the open project
    /// the app's trust, which also follows changed folder settings.
    fn trust<P: AsRef<Path>>(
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
    fn multi_audio_prompt(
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
    fn open(&mut self, slot: &mut Option<Session>, path: &Path) -> Result<Option<Outcome>, String> {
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

    fn open_relocated(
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

    fn create(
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

    fn create_and_import_hitsounds(
        &mut self,
        slot: &mut Option<Session>,
        mapset: &Path,
        osu: &Path,
        reference_diff: Option<String>,
    ) -> Result<Option<Outcome>, String> {
        let (source, _) = hs_session::hs_import::read_source(osu)?;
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

    fn change_settings(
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

    fn skin(&mut self, slot: &mut Option<Session>, path: Option<PathBuf>) -> Result<(), String> {
        self.change_settings(|settings| settings.set_skin_dir(path))?;
        if let Some(session) = slot {
            session.set_skin_dir(self.settings.value.skin_dir.clone());
        }
        Ok(())
    }

    fn run(&mut self, job: Job, slot: &mut Option<Session>) -> Result<Option<Outcome>, String> {
        let message = match job {
            Job::Create => {
                let mut dialog = self.dialog(&i18n::t("worker-dialog-mapset"));
                if let Some(songs) = self.songs_dir().0 {
                    dialog = dialog.set_directory(songs);
                }
                let Some(mapset) = dialog.pick_folder() else {
                    return Ok(None);
                };
                return self.create(slot, &mapset, None);
            }
            Job::CreateFrom(mapset) => return self.create(slot, &mapset, None),
            Job::CreateWithAudio {
                mapset,
                reference_diff,
                import_osu,
            } => {
                return match import_osu {
                    Some(osu) => {
                        self.create_and_import_hitsounds(slot, &mapset, &osu, Some(reference_diff))
                    }
                    None => self.create(slot, &mapset, Some(reference_diff)),
                };
            }
            Job::ImportHitsounds(path) => {
                let osu = match path {
                    Some(path) => path,
                    None => {
                        let mut dialog = self
                            .dialog(&i18n::t("worker-dialog-hitsounded-diff"))
                            .add_filter(i18n::t("worker-filter-osu"), &["osu"]);
                        if let Some(songs) = self.songs_dir().0 {
                            dialog = dialog.set_directory(songs);
                        }
                        let Some(osu) = dialog.pick_file() else {
                            return Ok(None);
                        };
                        osu
                    }
                };
                // Read it before making a project, so a file that can't be imported
                // leaves nothing behind.
                let (_source, dir) = hs_session::hs_import::read_source(&osu)?;
                // D-66: the .osu's own folder, or its one sibling copy of the same set.
                let mapset = match import::find_mapset(&dir) {
                    Some(dir) => dir,
                    None => {
                        let mut dialog =
                            self.dialog(&i18n::t("worker-dialog-mapset-for-hitsounds"));
                        if let Some(songs) = dir.parent() {
                            dialog = dialog.set_directory(songs);
                        }
                        let Some(dir) = dialog.pick_folder() else {
                            return Ok(None);
                        };
                        dir
                    }
                };
                if let Some(prompt) = self.multi_audio_prompt(&mapset, Some(&osu))? {
                    return Ok(Some(Outcome::ChooseAudio(prompt)));
                }
                return self.create_and_import_hitsounds(slot, &mapset, &osu, None);
            }
            Job::ChangeMapset => {
                let session = active(slot)?;
                let mut dialog = self.dialog(&i18n::t("worker-dialog-change-mapset"));
                if let Some(parent) = session.project.mapset_dir.parent() {
                    dialog = dialog.set_directory(parent);
                }
                let Some(dir) = dialog.pick_folder() else {
                    return Ok(None);
                };
                session.set_mapset(&dir)?;
                self.settings.touch_recent(
                    session.file(),
                    &session.project.name,
                    &session.project.mapset_dir,
                );
                "worker-mapset-changed"
            }
            Job::SetMapset(dir) => {
                let session = active(slot)?;
                session.set_mapset(&dir)?;
                self.settings.touch_recent(
                    session.file(),
                    &session.project.name,
                    &session.project.mapset_dir,
                );
                "worker-mapset-changed"
            }
            Job::Open => {
                let Some(file) = self
                    .dialog(&i18n::t("worker-dialog-open-project"))
                    .add_filter(i18n::t("worker-filter-project-file"), &["json"])
                    .pick_file()
                else {
                    return Ok(None);
                };
                return Ok(self
                    .open(slot, &file)?
                    .or_else(|| Some(Outcome::Notice(i18n::t("worker-project-opened")))));
            }
            Job::OpenRecent(file) => {
                return Ok(self
                    .open(slot, &file)?
                    .or_else(|| Some(Outcome::Notice(i18n::t("worker-project-opened")))));
            }
            Job::OpenRelocated { file, mapset } => {
                let mapset = match mapset {
                    Some(dir) => dir,
                    None => {
                        let mut dialog = self.dialog(&i18n::t("worker-dialog-relocate"));
                        if let Some(songs) = self.songs_dir().0 {
                            dialog = dialog.set_directory(songs);
                        }
                        let Some(dir) = dialog.pick_folder() else {
                            return Ok(None);
                        };
                        dir
                    }
                };
                self.open_relocated(slot, &file, &mapset)?;
                "worker-opened-relocated"
            }
            Job::Close => {
                *slot = None;
                self.waveform = None;
                self.guides = None;
                self.guide_cues = None;
                self.guide_objects = None;
                self.backups = None;
                self.diff_badges = None;
                self.midi_changed = Arc::default();
                "worker-project-closed"
            }
            Job::Recover(copy) => {
                let (file, project) = recovery::load(&copy)?;
                if let Some(outcome @ Outcome::MapsetMoved { .. }) = self.open(slot, &file)? {
                    // The copy stays, and is offered again once the project opens.
                    return Ok(Some(outcome));
                }
                active(slot)?.restore(project);
                // Its changes are in the project now, and this run's copy replaces it
                // when the job ends.
                if copy.parent() == self.recovery_dir.as_deref() {
                    let _ = std::fs::remove_file(&copy);
                }
                // The restored changes are this run's now: kept current, and removed
                // once saved or discarded.
                self.autosave = Autosave {
                    tracked: Some(file),
                    ours: true,
                    ..Autosave::default()
                };
                "worker-recovery-restored"
            }
            Job::DiscardRecovery(copy) => {
                if copy.parent() == self.recovery_dir.as_deref() {
                    let _ = std::fs::remove_file(&copy);
                }
                "worker-recovery-discarded"
            }
            Job::Shutdown { .. } => return Ok(None),
            Job::Save => {
                active(slot)?.save()?;
                "worker-project-saved"
            }
            Job::Refresh { automatic } => {
                active(slot)?.refresh()?;
                if automatic {
                    return Ok(None);
                }
                "worker-mapset-refreshed"
            }
            Job::ChooseSkin => {
                // D-161: start in <osu!>/Skins when an install is detected.
                let mut dialog = self.dialog(&i18n::t("worker-dialog-skin"));
                if let Some(dir) = detect_skins_dir() {
                    dialog = dialog.set_directory(dir);
                }
                let Some(path) = dialog.pick_folder() else {
                    return Ok(None);
                };
                self.skin(slot, Some(readable_dir(path)?))?;
                "worker-skin-set"
            }
            Job::ClearSkin => {
                self.skin(slot, None)?;
                "worker-skin-cleared"
            }
            Job::ChooseSongs => {
                let mut dialog = self.dialog(&i18n::t("worker-dialog-songs"));
                if let Some(dir) = self.songs_dir().0 {
                    dialog = dialog.set_directory(dir);
                }
                let Some(path) = dialog.pick_folder() else {
                    return Ok(None);
                };
                let path = readable_dir(path)?;
                self.change_settings(|settings| settings.set_songs_dir(Some(path)))?;
                "worker-songs-set"
            }
            Job::ClearSongs => {
                self.detected_songs = detect_songs_dir();
                self.change_settings(|settings| settings.set_songs_dir(None))?;
                if self.detected_songs.is_some() {
                    "worker-songs-detected"
                } else {
                    "worker-songs-cleared"
                }
            }
            Job::ChooseProjectsDir => {
                let mut dialog = self.dialog(&i18n::t("worker-dialog-projects"));
                if let Some(dir) = self
                    .settings
                    .value
                    .projects_dir
                    .clone()
                    .or_else(dirs::document_dir)
                {
                    dialog = dialog.set_directory(dir);
                }
                let Some(path) = dialog.pick_folder() else {
                    return Ok(None);
                };
                let path = readable_dir(path)?;
                if self
                    .songs_dir()
                    .0
                    .is_some_and(|songs| is_under(&path, &songs))
                {
                    return Err(i18n::t("worker-projects-in-songs"));
                }
                self.change_settings(|settings| settings.set_projects_dir(Some(path)))?;
                "worker-projects-set"
            }
            Job::ClearProjectsDir => {
                self.change_settings(|settings| settings.set_projects_dir(None))?;
                "worker-projects-cleared"
            }
            Job::AddLibrary => {
                let Some(path) = self.dialog(&i18n::t("worker-dialog-library")).pick_folder()
                else {
                    return Ok(None);
                };
                let path = readable_dir(path)?;
                // D-195: a whole drive or the home folder is asked about first. The
                // picked folder is canonical, so the home folder is too (a symlinked
                // `/home` would otherwise slip past).
                let home = dirs::home_dir().is_some_and(|home| {
                    let home = home.canonicalize().unwrap_or(home);
                    hs_core::paths::host_key(&home) == hs_core::paths::host_key(&path)
                });
                if home || crate::platform::is_drive_root(&path) {
                    // Shown as the user knows it, without the `\\?\` `canonicalize` adds.
                    let path =
                        PathBuf::from(hs_core::paths::strip_verbatim(&path.to_string_lossy()));
                    return Ok(Some(Outcome::ConfirmLibrary { path, home }));
                }
                self.change_settings(|settings| settings.add_library(&path))?;
                "worker-library-added"
            }
            Job::AddLibraryFolder(path) => {
                let path = readable_dir(path)?;
                self.change_settings(|settings| settings.add_library(&path))?;
                "worker-library-added"
            }
            Job::RemoveLibrary(path) => {
                self.change_settings(|settings| settings.remove_library(&path))?;
                "worker-library-removed"
            }
            Job::ForgetLibraryRecent(path) => {
                self.change_settings(|settings| settings.forget_library_recent(path.as_deref()))?;
                return Ok(None);
            }
            Job::ToggleFavourite(path) => {
                self.change_settings(|settings| settings.toggle_library_favourite(&path))?;
                return Ok(None);
            }
            Job::ForgetRecent(path) => {
                self.change_settings(|settings| settings.forget_recent(&path))?;
                "worker-recent-removed"
            }
            Job::ReduceMotion(value) => {
                self.change_settings(|settings| settings.set_reduce_motion(value))?;
                return Ok(None);
            }
            Job::UpdateChecks(on) => {
                self.change_settings(|settings| settings.set_update_checks(on))?;
                return Ok(None);
            }
            Job::KeepPitch(on) => {
                // Apply first: a failed save still changes what you hear.
                if let Some(session) = slot {
                    session.set_keep_pitch(on)?;
                }
                self.change_settings(|settings| settings.set_keep_pitch(on))?;
                return Ok(None);
            }
            Job::PlainClickVolume(on) => {
                self.change_settings(|settings| settings.set_plain_click_volume(on))?;
                return Ok(None);
            }
            Job::OverviewLockPlayhead(on) => {
                self.change_settings(|settings| settings.set_overview_lock_playhead(on))?;
                return Ok(None);
            }
            Job::SetClashWarnings(on) => {
                // Not in `changes_project_view`'s list, so the layer is rebuilt.
                self.change_settings(|settings| settings.set_set_clash_warnings(on))?;
                return Ok(None);
            }
            Job::Keybinds(keybinds) => {
                self.change_settings(|settings| settings.set_keybinds(keybinds))?;
                return Ok(None);
            }
            Job::UiScale(value) => {
                self.change_settings(|settings| settings.set_ui_scale(value))?;
                return Ok(None);
            }
            Job::Language(tag) => {
                self.change_settings(|settings| settings.set_language(tag))?;
                return Ok(None);
            }
            Job::Levels(levels) => {
                // Apply first: a failed save still changes what you hear.
                if let Some(session) = slot {
                    session.set_levels(&levels)?;
                }
                self.change_settings(|settings| settings.set_levels(levels))?;
                return Ok(None);
            }
            Job::ImportStem => {
                let Some(path) = self
                    .dialog(&i18n::t("worker-dialog-stem"))
                    .add_filter(
                        i18n::t("worker-filter-audio"),
                        &["wav", "ogg", "mp3", "flac"],
                    )
                    .pick_file()
                else {
                    return Ok(None);
                };
                active(slot)?.import_audio(&path, true)?;
                "worker-stem-imported"
            }
            Job::RemoveStem => {
                active(slot)?.edit(&Edit::SetStem {
                    path: None,
                    origin: None,
                })?;
                "worker-stem-cleared"
            }
            Job::ChooseModel(path) => {
                let path = match path {
                    Some(path) => path,
                    None => {
                        let mut dialog = self
                            .dialog(&i18n::t("worker-dialog-model"))
                            .add_filter(i18n::t("worker-filter-onnx"), &["onnx"]);
                        if let Some(dir) = self
                            .settings
                            .value
                            .separation_model
                            .as_deref()
                            .and_then(Path::parent)
                        {
                            dialog = dialog.set_directory(dir);
                        }
                        let Some(path) = dialog.pick_file() else {
                            return Ok(None);
                        };
                        path
                    }
                };
                separation::check_model(&path, &runtime_path())?;
                self.change_settings(|settings| settings.set_separation_model(Some(path)))?;
                "worker-model-ready"
            }
            Job::MakeModelScript => {
                let folder = model_script_folder().ok_or_else(|| i18n::t("worker-no-app-data"))?;
                let script = write_model_scripts(&folder).map_err(|detail| {
                    i18n::tf("worker-model-script-failed", &[("detail", detail.into())])
                })?;
                crate::platform::reveal(&script);
                return Ok(Some(Outcome::Notice(crate::keys::t("worker-model-script"))));
            }
            Job::ClearModel => {
                self.change_settings(|settings| settings.set_separation_model(None))?;
                "worker-model-cleared"
            }
            Job::Separate => {
                let model = self
                    .settings
                    .value
                    .separation_model
                    .clone()
                    .ok_or_else(|| i18n::t("worker-model-missing"))?;
                let request = active(slot)?.separation_request(&model, &runtime_path())?;
                return Ok(Some(Outcome::Separate(Box::new(request))));
            }
            Job::ApplySeparation(stem) => {
                active(slot)?.apply_separation(&stem)?;
                let key = match (stem.reused, stem.scaled_db.is_some()) {
                    (true, false) => "worker-stem-reused",
                    (true, true) => "worker-stem-reused-quieter",
                    (false, false) => "worker-stem-separated",
                    (false, true) => "worker-stem-separated-quieter",
                };
                // One decimal, as a string: Fluent would drop a trailing ".0".
                let db = format!("{:.1}", -stem.scaled_db.unwrap_or_default());
                let text = i18n::tf(key, &[("db", db.into())]);
                return Ok(Some(Outcome::Notice(text)));
            }
            Job::Fallback(channel) => {
                active(slot)?.edit(&Edit::SetFallback { channel })?;
                return Ok(None);
            }
            Job::History { redo } => {
                active(slot)?.step_history(redo);
                return Ok(None);
            }
            Job::Monitor(monitor) => {
                active(slot)?.set_monitor(monitor)?;
                return Ok(None);
            }
            Job::SelectLayer(file) => {
                active(slot)?.select_diff(file)?;
                return Ok(None);
            }
            Job::Edit(edit) => {
                active(slot)?.edit(&edit)?;
                return Ok(None);
            }
            Job::AddChannel => {
                let session = active(slot)?;
                let id = session.project.next_channel_id;
                add_channel(
                    session,
                    i18n::tf("worker-channel-name", &[("id", id.into())]),
                    SampleSource::SkinDefault,
                )?;
                return Ok(Some(Outcome::SelectChannel(id)));
            }
            Job::AddStarterKit => {
                let session = active(slot)?;
                let first = session.project.next_channel_id;
                // D-155: colours the project doesn't use yet come first, so the kit stays distinct.
                let taken: Vec<String> = session
                    .project
                    .channels
                    .iter()
                    .map(|c| c.color.to_ascii_lowercase())
                    .collect();
                let (free, used): (Vec<&str>, Vec<&str>) = theme::CHANNEL_COLORS
                    .iter()
                    .copied()
                    .partition(|c| !taken.contains(&c.to_ascii_lowercase()));
                let colors = free.into_iter().chain(used);
                let edits = hs_core::channel::starter_drum_kit()
                    .into_iter()
                    .zip(colors)
                    .enumerate()
                    .map(|(offset, (starter, color))| {
                        let mut edit = new_channel(
                            first + offset as u32,
                            starter.name.to_owned(),
                            SampleSource::SkinDefault,
                            (starter.sample_set, starter.hitsound),
                        );
                        if let Edit::AddChannel { props, .. } = &mut edit {
                            props.color = color.into();
                        }
                        edit
                    })
                    .collect();
                session.edit(&Edit::Batch { edits })?;
                return Ok(Some(Outcome::SelectChannel(first)));
            }
            Job::UseSample { channel, path } => {
                let file = match path {
                    Some(path) => path,
                    None => {
                        let Some(path) = self
                            .dialog(&i18n::t("worker-dialog-channel-sample"))
                            .add_filter(
                                i18n::t("worker-filter-audio"),
                                &["wav", "ogg", "mp3", "flac"],
                            )
                            .pick_file()
                        else {
                            return Ok(None);
                        };
                        path
                    }
                };
                let session = active(slot)?;
                let target = channel
                    .map(|id| {
                        session
                            .project
                            .channel(id)
                            .map(|c| (id, ChannelProps::from(c)))
                            .ok_or_else(|| i18n::t("worker-channel-gone"))
                    })
                    .transpose()?;
                // D-45: only copy a library file when it is assigned to a channel.
                let path = session.import_audio(&file, false)?;
                self.settings.touch_library_recent(&file);
                let trimmed = session.take_trimmed();
                let sample = SampleSource::File { path };
                let id = if let Some((id, mut props)) = target {
                    props.sample = sample;
                    props.sample_fx = replaced_sample_fx(props.sample_fx); // D-203
                    session.edit(&Edit::SetChannel { id, props })?;
                    id
                } else {
                    let id = session.project.next_channel_id;
                    let name = file.file_stem().map_or_else(
                        || i18n::tf("worker-channel-name", &[("id", id.into())]),
                        |name| name.to_string_lossy().into_owned(),
                    );
                    // D-156: a new channel starts in the slot its file name suggests.
                    let slot = hs_core::channel::infer_slot(&file);
                    session.edit(&new_channel(id, name, sample, slot))?;
                    id
                };
                // D-189: a trim is said, so a sound that lost a wanted tail can be
                // chosen again whole.
                return Ok(Some(match trimmed {
                    Some(trimmed) => Outcome::Selected {
                        id,
                        notice: Some(trimmed_notice(&trimmed)),
                    },
                    None => Outcome::SelectChannel(id),
                }));
            }
            Job::UseSampleWhole(id) => {
                let Some(file) = self
                    .dialog(&i18n::t("worker-dialog-channel-sample-whole"))
                    .add_filter(
                        i18n::t("worker-filter-audio"),
                        &["wav", "ogg", "mp3", "flac"],
                    )
                    .pick_file()
                else {
                    return Ok(None);
                };
                let session = active(slot)?;
                let mut props = session
                    .project
                    .channel(id)
                    .map(ChannelProps::from)
                    .ok_or_else(|| i18n::t("worker-channel-gone"))?;
                let path = session.import_audio_whole(&file)?;
                self.settings.touch_library_recent(&file);
                props.sample = SampleSource::File { path };
                props.sample_fx = replaced_sample_fx(props.sample_fx); // D-203
                session.edit(&Edit::SetChannel { id, props })?;
                return Ok(Some(Outcome::SelectChannel(id)));
            }
            Job::AuditionFile(path) => {
                active(slot)?.audition_file(&path)?;
                return Ok(None);
            }
            Job::AuditionKit(path) => {
                let middle_c = self.settings.kit_middle_c(&path);
                active(slot)?.audition_kit(&path, middle_c)?;
                return Ok(None);
            }
            Job::AuditionChannel(id) => {
                active(slot)?.audition(id)?;
                return Ok(None);
            }
            Job::ImportDefaultHitnormal(path) => {
                let file = match path {
                    Some(path) => path,
                    None => {
                        let Some(path) = self
                            .dialog(&i18n::t("worker-dialog-default-hitnormal"))
                            .add_filter(
                                i18n::t("worker-filter-audio"),
                                &["wav", "ogg", "mp3", "flac"],
                            )
                            .pick_file()
                        else {
                            return Ok(None);
                        };
                        self.trust([&path], slot);
                        path
                    }
                };
                // D-202: copied and trimmed, and with no fallback set, empty objects
                // play it too, as one undo step.
                let session = active(slot)?;
                session.import_default_hitnormal(&file)?;
                let trimmed = session.take_trimmed();
                self.settings.touch_library_recent(&file);
                return Ok(trimmed.map(|t| Outcome::Notice(trimmed_notice(&t))));
            }
            Job::AuditionDefaultHitnormal => {
                active(slot)?.audition_default_hitnormal()?;
                return Ok(None);
            }
            // D-206: through the export's packing, as the song's preview is (D-26).
            Job::StartPatternLoop(pattern, at) => {
                active(slot)?.start_pattern_loop(pattern, at)?;
                return Ok(None);
            }
            Job::StopPatternLoop => {
                active(slot)?.stop_pattern_loop();
                return Ok(None);
            }
            Job::AuditionNote {
                channel,
                key,
                length,
            } => {
                active(slot)?.audition_note(channel, key, length)?;
                return Ok(None);
            }
            Job::UseKit { channel, path } => {
                let Some(path) =
                    path.or_else(|| self.dialog(&i18n::t("worker-dialog-kit")).pick_folder())
                else {
                    return Ok(None);
                };
                let middle_c = self.settings.kit_middle_c(&path);
                let session = active(slot)?;
                let color = theme::channel_default(session.project.next_channel_id);
                let (id, scan) = session.use_kit(channel, &path, middle_c, color)?;
                self.settings.touch_library_recent(&path);
                // Keys, not files: a key in two length variants is still one key.
                let keys = scan
                    .kit
                    .variants
                    .iter()
                    .flat_map(|v| v.keys.keys())
                    .collect::<std::collections::BTreeSet<_>>()
                    .len();
                let mut text = i18n::tf(
                    if scan.kit.variants.len() > 1 {
                        "worker-kit-loaded-variants"
                    } else {
                        "worker-kit-loaded"
                    },
                    &[
                        ("count", keys.into()),
                        ("kit", scan.kit.name.as_str().into()),
                        ("variants", scan.kit.variants.len().into()),
                    ],
                );
                if !scan.duplicates.is_empty() {
                    text = i18n::tf(
                        "worker-kit-duplicates",
                        &[
                            ("loaded", text.into()),
                            ("count", scan.duplicates.len().into()),
                        ],
                    );
                }
                // D-189: an MP3 or FLAC key keeps its name, so it can't become a
                // trimmed WAV and is copied with any silence it has (D-180).
                let whole = scan
                    .kit
                    .variants
                    .iter()
                    .flat_map(|v| v.keys.values())
                    .filter(|name| {
                        let name = name.to_ascii_lowercase();
                        name.ends_with(".mp3") || name.ends_with(".flac")
                    })
                    .count();
                if whole > 0 {
                    text = i18n::tf(
                        "worker-kit-untrimmed",
                        &[("loaded", text.into()), ("count", whole.into())],
                    );
                }
                return Ok(Some(Outcome::Selected {
                    id,
                    notice: Some(text),
                }));
            }
            Job::ImportMidi(path) => {
                let Some(path) = path.or_else(|| {
                    self.dialog(&i18n::t("worker-dialog-midi"))
                        .add_filter("MIDI", &["mid", "midi"])
                        .pick_file()
                }) else {
                    return Ok(None);
                };
                let picked = self.picked.take();
                self.trust(picked, slot);
                let session = active(slot)?;
                session.begin_import(&path, theme::channel_default)?;
                // §12.9: the last mapping used applies where its keys match.
                if let Some(map) = self.settings.last_midi_map().cloned() {
                    let settings = &self.settings;
                    let problems =
                        session.apply_midi_map(&map, &|dir| settings.kit_middle_c(dir))?;
                    return Ok(map_notice(&map.name, &problems));
                }
                return Ok(None);
            }
            Job::SaveMidiMap(name) => {
                let name = name.trim().to_owned();
                if name.is_empty() {
                    return Err(i18n::t("worker-map-needs-name"));
                }
                let session = active(slot)?;
                let pending = session
                    .import
                    .as_mut()
                    .ok_or_else(|| i18n::t("worker-no-midi-import"))?;
                let map = pending.to_map(&name, &session.project);
                pending.map = Some(name.clone());
                self.settings.save_midi_map(map)?;
                return Ok(Some(Outcome::Notice(i18n::tf(
                    "worker-map-saved",
                    &[("name", name.as_str().into())],
                ))));
            }
            Job::UseMidiMap(name) => {
                let session = active(slot)?;
                self.settings.use_midi_map(name.as_deref())?;
                let Some(map) = name
                    .as_deref()
                    .and_then(|n| self.settings.value.midi_maps.iter().find(|m| m.name == n))
                    .cloned()
                else {
                    session.clear_midi_map()?;
                    return Ok(None);
                };
                let settings = &self.settings;
                let problems = session.apply_midi_map(&map, &|dir| settings.kit_middle_c(dir))?;
                return Ok(map_notice(&map.name, &problems));
            }
            Job::MidiImport(change) => {
                active(slot)?.change_import(change)?;
                return Ok(None);
            }
            Job::MidiSample { source, path } => {
                // D-45: a library file is copied once it is used.
                active(slot)?.import_sample(source, &path)?;
                self.settings.touch_library_recent(&path);
                return Ok(None);
            }
            Job::MidiKit { source, path } => {
                let middle_c = self.settings.kit_middle_c(&path);
                let session = active(slot)?;
                let mut scan = hs_session::keysounds::scan_kit(&path, middle_c)?;
                scan.kit.name =
                    hs_session::keysounds::unique_kit_name(&session.project, &scan.kit.name, &path);
                let choice = session
                    .import
                    .as_ref()
                    .and_then(|p| p.with_instrument(source, InstrumentSource::Kit(scan.kit)))
                    .ok_or_else(|| i18n::t("midi-drop-kit-instrument"))?;
                session.change_import(ImportChange::Row { source, choice })?;
                // Only a kit that was taken goes into Recent (D-198).
                self.settings.touch_library_recent(&path);
                return Ok(None);
            }
            Job::MidiSoundFont {
                source,
                path,
                bank,
                preset,
            } => {
                let session = active(slot)?;
                let (preset, _) = hs_session::keysounds::soundfont_source(&path, bank, preset)?;
                let choice = session
                    .import
                    .as_ref()
                    .and_then(|p| p.with_instrument(source, InstrumentSource::SoundFont(preset)))
                    .ok_or_else(|| i18n::t("worker-pick-preset-row"))?;
                session.change_import(ImportChange::Row { source, choice })?;
                return Ok(None);
            }
            Job::CheckMidiLinks => {
                let changed = active(slot)?.check_links();
                return Ok((!changed.is_empty()).then_some(Outcome::LinksChanged(changed)));
            }
            Job::ReloadMidi(index) => {
                let session = active(slot)?;
                let reports = match index {
                    Some(index) => vec![session.reload_link(index)?],
                    None => {
                        let changed: Vec<usize> =
                            session.check_links().iter().map(|r| r.index).collect();
                        if changed.is_empty() {
                            return Ok(Some(Outcome::Notice(i18n::t("worker-no-link-changed"))));
                        }
                        let mut done = Vec::new();
                        for index in changed {
                            done.push(session.reload_link(index)?);
                        }
                        done
                    }
                };
                let text: Vec<String> = reports.iter().map(|r| reload_summary(r, false)).collect();
                return Ok(Some(Outcome::Notice(text.join("\n"))));
            }
            Job::EditMidiLink(index) => {
                active(slot)?.edit_link(index, theme::channel_default)?;
                return Ok(None);
            }
            Job::UnlinkMidi(index) => {
                let session = active(slot)?;
                let name = session
                    .project
                    .midi_links
                    .get(index)
                    .and_then(|l| l.path.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                session.unlink(index)?;
                return Ok(Some(Outcome::Notice(i18n::tf(
                    "worker-unlinked",
                    &[("name", name.into())],
                ))));
            }
            Job::CommitMidi => {
                let added = active(slot)?.commit_import()?;
                return Ok(Some(Outcome::SelectHits {
                    hits: added,
                    notice: None,
                }));
            }
            Job::CancelMidi => {
                active(slot)?.cancel_import();
                return Ok(None);
            }
            Job::HitsoundImport(path) => {
                let start_dir = active(slot)?.project.mapset_dir.clone();
                let Some(path) = path.or_else(|| {
                    self.dialog(&i18n::t("worker-dialog-hitsound-import"))
                        .add_filter(i18n::t("worker-filter-osu"), &["osu"])
                        .set_directory(&start_dir)
                        .pick_file()
                }) else {
                    return Ok(None);
                };
                let picked = self.picked.take();
                self.trust(picked, slot);
                // Validate and replace in one step so a bad .osu keeps any open import.
                active(slot)?.begin_hitsound_import(&path, theme::channel_default)?;
                return Ok(None);
            }
            Job::HsImport(change) => {
                active(slot)?.change_hitsound_import(change)?;
                return Ok(None);
            }
            Job::HsAudition(row) => {
                active(slot)?.audition_import_row(row)?;
                return Ok(None);
            }
            Job::HsAuditionInstrument(id) => {
                active(slot)?.audition_import_instrument(id)?;
                return Ok(None);
            }
            Job::HsAuditionMix { file, rebuilt } => {
                active(slot)?.audition_import_mix(&file, rebuilt)?;
                return Ok(None);
            }
            Job::CommitHs => {
                let session = active(slot)?;
                let (inst_count, chan_count) = session.hs_import.as_ref().map_or((0, 0), |p| {
                    let insts = p.plan.instruments.iter().filter(|i| !i.skipped).count();
                    let new_total = p.new_ids(&session.project).len();
                    (insts, new_total.saturating_sub(insts))
                });
                let added = session.commit_hitsound_import()?;
                let notice = if inst_count > 0 && chan_count > 0 {
                    Some(i18n::tf(
                        "worker-hs-imported-both",
                        &[
                            ("instruments", inst_count.into()),
                            ("channels", chan_count.into()),
                        ],
                    ))
                } else if inst_count > 0 {
                    Some(i18n::tf(
                        "worker-hs-imported-instruments",
                        &[("instruments", inst_count.into())],
                    ))
                } else {
                    None
                };
                return Ok(Some(Outcome::SelectHits {
                    hits: added,
                    notice,
                }));
            }
            Job::CancelHs => {
                active(slot)?.cancel_hitsound_import();
                return Ok(None);
            }
            Job::UseSoundFont {
                channel,
                path,
                bank,
                preset,
            } => {
                let session = active(slot)?;
                let color = theme::channel_default(session.project.next_channel_id);
                let id = session.use_soundfont(channel, &path, bank, preset, color)?;
                return Ok(Some(Outcome::SelectChannel(id)));
            }
            Job::KitMiddleC { channel, middle_c } => {
                let library = active(slot)?.set_kit_middle_c(channel, middle_c)?;
                self.settings.set_kit_middle_c(&library, middle_c)?;
                return Ok(None);
            }
            Job::AddSoundFont(target) => {
                let Some(path) = self
                    .dialog(&i18n::t("worker-dialog-soundfont"))
                    .add_filter("SoundFont", &["sf2"])
                    .pick_file()
                else {
                    return Ok(None);
                };
                self.settings.add_soundfont(&path)?;
                if let Some(target) = target {
                    return Ok(Some(Outcome::PickPreset { path, target }));
                }
                "worker-soundfont-added"
            }
            Job::RemoveSoundFont(path) => {
                self.settings.remove_soundfont(&path)?;
                "worker-soundfont-removed"
            }
            Job::AddToLibrary { folder, files } => {
                // D-124: only into a library folder, never anywhere else on disk.
                let folder = folder
                    .canonicalize()
                    .map_err(|e| format!("{}: {e}", folder.display()))?;
                if !self
                    .settings
                    .value
                    .library
                    .iter()
                    .any(|root| is_under(&folder, root))
                {
                    return Err(i18n::t("worker-not-in-library"));
                }
                let added = library::add_files(&folder, &files)?;
                // D-195: the app's scanner re-reads just this folder, so the paths go
                // back as the library has them, not as `canonicalize` gave them.
                let roots = &self.settings.value.library;
                let plain = |path: &Path| as_library_has_it(path, roots);
                return Ok(Some(Outcome::LibraryAdded {
                    notice: added_notice(&added, &plain(&folder)),
                    show: added
                        .copied
                        .first()
                        .or(added.present.first())
                        .map(|p| plain(p)),
                    folder: plain(&folder),
                }));
            }
            Job::NewChannels(files) => {
                let audio_files: Vec<PathBuf> = files
                    .into_iter()
                    .filter(|f| f.is_file() && library::is_audio(f))
                    .collect();
                if audio_files.is_empty() {
                    return Err(i18n::t("worker-choose-audio"));
                }
                let session = active(slot)?;
                let first = session.project.next_channel_id;
                let mut edits = Vec::new();
                let mut trimmed = Vec::new();
                for (offset, file) in audio_files.iter().enumerate() {
                    // D-45: a sample is copied into the project when a channel uses it.
                    let path = session.import_audio(file, false)?;
                    self.settings.touch_library_recent(file);
                    trimmed.extend(session.take_trimmed());
                    let id = first + offset as u32;
                    let name = file.file_stem().map_or_else(
                        || i18n::tf("worker-channel-name", &[("id", id.into())]),
                        |name| name.to_string_lossy().into_owned(),
                    );
                    let slot = hs_core::channel::infer_slot(file);
                    edits.push(new_channel(id, name, SampleSource::File { path }, slot));
                }
                session.edit(&Edit::Batch { edits })?;
                // D-189: what the loads trimmed, named when it was one file.
                let notice = match trimmed.as_slice() {
                    [] => None,
                    [one] => Some(trimmed_notice(one)),
                    many => Some(i18n::tf(
                        "worker-samples-trimmed",
                        &[("count", many.len().into())],
                    )),
                };
                return Ok(Some(match notice {
                    Some(notice) => Outcome::Selected {
                        id: first,
                        notice: Some(notice),
                    },
                    None => Outcome::SelectChannel(first),
                }));
            }
            Job::UseSliderDefaultSample { sound, set, path } => {
                let file = match path {
                    Some(path) => path,
                    None => {
                        let Some(path) = self
                            .dialog(&i18n::t("worker-dialog-slider-sample"))
                            .add_filter(
                                i18n::t("worker-filter-audio"),
                                &["wav", "ogg", "mp3", "flac"],
                            )
                            .pick_file()
                        else {
                            return Ok(None);
                        };
                        self.trust([&path], slot);
                        path
                    }
                };
                let session = active(slot)?;
                let rel = session.import_slider_sample(&file)?;
                let mut export = session.project.export.clone();
                let group = export.slider_samples.for_sound_mut(sound);
                let prev_vol = match set {
                    None => match &group.all {
                        hs_core::SliderSample::File { volume, .. } => *volume,
                        _ => 1.0,
                    },
                    Some(s) => match group.get(s) {
                        Some(hs_core::SliderSample::File { volume, .. }) => *volume,
                        _ => 1.0,
                    },
                };
                let next = hs_core::SliderSample::File {
                    path: rel,
                    volume: prev_vol,
                };
                match set {
                    None => group.all = next,
                    Some(s) => group.set(s, Some(next)),
                }
                session.edit(&Edit::SetExport { export })?;
                return Ok(None);
            }
            Job::UseSliderBodySample {
                file: diff_file,
                slider_times,
                sound,
                path,
            } => {
                if slider_times.is_empty() {
                    return Ok(None);
                }
                let picked = match path {
                    Some(path) => path,
                    None => {
                        let Some(path) = self
                            .dialog(&i18n::t("worker-dialog-slider-body-sample"))
                            .add_filter(
                                i18n::t("worker-filter-audio"),
                                &["wav", "ogg", "mp3", "flac"],
                            )
                            .pick_file()
                        else {
                            return Ok(None);
                        };
                        self.trust([&path], slot);
                        path
                    }
                };
                let session = active(slot)?;
                let rel = session.import_slider_sample(&picked)?;
                let diff = session
                    .project
                    .diff(&diff_file)
                    .ok_or_else(|| i18n::t("worker-diff-gone"))?;
                let times: std::collections::BTreeSet<hs_core::Ms> =
                    slider_times.into_iter().collect();
                let mut removals: Vec<usize> = Vec::new();
                let mut additions: Vec<hs_core::Override> = Vec::new();
                for &slider_time in &times {
                    let prev = diff
                        .overrides
                        .iter()
                        .enumerate()
                        .rev()
                        .find_map(|(i, o)| match o {
                            hs_core::Override::SliderBody {
                                slider_time: t,
                                sample_set,
                                whistle,
                                slide,
                                whistle_sample,
                            } if *t == slider_time => Some((
                                i,
                                *sample_set,
                                *whistle,
                                slide.clone(),
                                whistle_sample.clone(),
                            )),
                            _ => None,
                        });
                    let (sample_set, mut whistle, mut slide, mut whistle_sample) =
                        if let Some((idx, set, w, s, ws)) = prev {
                            removals.push(idx);
                            (set, w, s, ws)
                        } else {
                            (SampleSet::Auto, false, None, None)
                        };
                    match sound {
                        hs_core::packing::SliderSound::Whistle => {
                            let vol = match &whistle_sample {
                                Some(hs_core::SliderSample::File { volume, .. }) => *volume,
                                _ => 1.0,
                            };
                            whistle = true;
                            whistle_sample = Some(hs_core::SliderSample::File {
                                path: rel.clone(),
                                volume: vol,
                            });
                        }
                        _ => {
                            let vol = match &slide {
                                Some(hs_core::SliderSample::File { volume, .. }) => *volume,
                                _ => 1.0,
                            };
                            slide = Some(hs_core::SliderSample::File {
                                path: rel.clone(),
                                volume: vol,
                            });
                        }
                    }
                    additions.push(hs_core::Override::SliderBody {
                        slider_time,
                        sample_set,
                        whistle,
                        slide,
                        whistle_sample,
                    });
                }
                removals.sort_unstable_by(|a, b| b.cmp(a));
                let mut edits: Vec<Edit> = removals
                    .into_iter()
                    .map(|index| Edit::RemoveOverride {
                        file: diff_file.clone(),
                        index,
                    })
                    .collect();
                edits.extend(additions.into_iter().map(|value| Edit::AddOverride {
                    file: diff_file.clone(),
                    value,
                }));
                session.edit(&Edit::Batch { edits })?;
                return Ok(None);
            }
            Job::AuditionSliderSample { sample, set, sound } => {
                active(slot)?.audition_slider_sample(&sample, set, sound)?;
                return Ok(None);
            }
            Job::BuildExport(request) => {
                let session = active(slot)?;
                let mut export = request.settings;
                // Project settings owns these (D-78, D-142); the export page only shows them.
                export.default_hitnormal = session.project.export.default_hitnormal.clone();
                export.slider_samples = session.project.export.slider_samples.clone();
                let mut edits = vec![Edit::SetExport { export }];
                // D-94: the export view's include switches are the difficulties' own.
                for (file, enabled) in request.included {
                    if let Some(profile) = session.project.diff(&file)
                        && profile.enabled != enabled
                    {
                        let mut props = DiffProps::from(profile);
                        props.enabled = enabled;
                        edits.push(Edit::SetDiff { file, props });
                    }
                }
                session.edit(&Edit::Batch { edits })?;
                return Ok(Some(Outcome::ExportPreview(Box::new(ExportReview::new(
                    session.plan_export(),
                )))));
            }
            Job::ReadDiff(file) => {
                let diff = active(slot)?
                    .pending_export()?
                    .diffs
                    .iter()
                    .find(|diff| diff.file == file)
                    .ok_or_else(|| i18n::t("worker-diff-not-in-preview"))?;
                return Ok(Some(Outcome::ExportDiff(LineDiff::new(diff))));
            }
            Job::WriteExport => {
                let result = active(slot)?.export()?;
                return Ok(Some(Outcome::Exported(result)));
            }
            Job::RestoreBackup(id) => {
                let report = active(slot)?.restore_backup(&id)?;
                return Ok(Some(Outcome::BackupRestored(report)));
            }
        };
        // The arms above name a Fluent message (D-151).
        Ok(Some(Outcome::Notice(i18n::t(message))))
    }
}

/// The presets of a SoundFont, for Channel settings (D-100).
fn read_presets(path: &Path) -> Result<Vec<PresetInfo>, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(Font::read(&bytes).map_err(|e| e.to_string())?.presets())
}

fn add_channel(session: &mut Session, name: String, sample: SampleSource) -> Result<(), String> {
    let id = session.project.next_channel_id;
    session.edit(&new_channel(
        id,
        name,
        sample,
        (SampleSet::Soft, Hitsound::Normal),
    ))
}

/// What D-124's copy did, in words.
fn added_notice(added: &library::Added, folder: &Path) -> String {
    let folder = folder.file_name().map_or_else(
        || folder.display().to_string(),
        |n| n.to_string_lossy().into(),
    );
    let name = |path: &PathBuf| {
        path.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    };
    let mut parts = Vec::new();
    match added.copied.as_slice() {
        [] => {}
        [one] => parts.push(i18n::tf(
            "worker-copied-one",
            &[
                ("file", name(one).into()),
                ("folder", folder.as_str().into()),
            ],
        )),
        many => parts.push(i18n::tf(
            "worker-copied-many",
            &[
                ("count", many.len().into()),
                ("folder", folder.as_str().into()),
            ],
        )),
    }
    match added.present.as_slice() {
        [] => {}
        [one] => parts.push(i18n::tf(
            "worker-present-one",
            &[("file", name(one).into())],
        )),
        many => parts.push(i18n::tf(
            "worker-present-many",
            &[("count", many.len().into())],
        )),
    }
    if added.skipped > 0 {
        parts.push(i18n::tf(
            "worker-skipped-not-audio",
            &[("count", added.skipped.into())],
        ));
    }
    if parts.is_empty() {
        return i18n::t("worker-nothing-to-copy");
    }
    parts.join(" · ")
}

/// A new sample channel with the default look.
/// What a sample load trimmed, in words (D-189): `Loaded kick.wav (trimmed 14 ms start,
/// 120 ms tail)`.
fn trimmed_notice(trimmed: &hs_session::Trimmed) -> String {
    let ms = |ms: f64| ms.round() as u64;
    i18n::tf(
        "worker-sample-trimmed",
        &[
            ("file", trimmed.name.as_str().into()),
            ("start", ms(trimmed.cut.start_ms).into()),
            ("end", ms(trimmed.cut.end_ms).into()),
        ],
    )
}

fn new_channel(id: u32, name: String, sample: SampleSource, slot: (SampleSet, Hitsound)) -> Edit {
    Edit::AddChannel {
        props: ChannelProps {
            name,
            color: theme::channel_default(id).into(),
            sample_set: slot.0,
            hitsound: slot.1,
            sample,
            volume: 1.0,
            sample_fx: hs_core::SampleFx::default(),
            stacked: Default::default(),
            kind: ChannelKind::Sample,
            instrument: None,
        },
        index: None,
        events: Vec::new(),
        notes: Vec::new(),
    }
}

fn active(slot: &mut Option<Session>) -> Result<&mut Session, String> {
    slot.as_mut().ok_or_else(|| i18n::t("worker-no-project"))
}

/// `<dir>/<name>.hsproj`, or `<name> (2).hsproj` and so on when that is taken. Characters
/// Windows forbids in file names become `_`.
fn free_project_path(dir: &Path, name: &str) -> PathBuf {
    let clean: String = name
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim_end_matches(['.', ' ']);
    let clean = if clean.is_empty() {
        "New project"
    } else {
        clean
    };
    (1..)
        .map(|n| match n {
            1 => dir.join(format!("{clean}.hsproj")),
            n => dir.join(format!("{clean} ({n}).hsproj")),
        })
        .find(|path| !path.exists())
        .expect("some numbered name is free")
}

fn readable_dir(path: PathBuf) -> Result<PathBuf, String> {
    let result = path
        .canonicalize()
        .and_then(|dir| std::fs::read_dir(&dir).map(|_| dir));
    result.map_err(|e| {
        i18n::tf(
            "worker-folder-unreadable",
            &[
                ("folder", path.display().to_string().into()),
                ("detail", e.to_string().into()),
            ],
        )
    })
}

/// Whether `child` is `parent` or inside it, resolving symlinks and `..` first. The
/// comparison itself is `hs_core::paths::is_under` (D-165).
fn is_under(child: &Path, parent: &Path) -> bool {
    let resolve = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    hs_core::paths::is_under(&resolve(child), &resolve(parent))
}

/// `path`, a canonical path inside a library folder, spelled under the library root it
/// is in as the settings hold that root (D-195). `canonicalize` resolves symlinks, such
/// as macOS's `/var` to `/private/var`, and on Windows adds `\\?\`, and the scanner
/// matches the folder against its roots as written.
fn as_library_has_it(path: &Path, roots: &[PathBuf]) -> PathBuf {
    let plain = |p: &Path| PathBuf::from(hs_core::paths::strip_verbatim(&p.to_string_lossy()));
    for root in roots {
        let Ok(canonical) = root.canonicalize() else {
            continue;
        };
        if let Ok(rest) = path.strip_prefix(&canonical) {
            let spelled = if rest.as_os_str().is_empty() {
                root.clone()
            } else {
                root.join(rest)
            };
            return plain(&spelled);
        }
    }
    plain(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_paths_go_back_under_the_root_as_written() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Library");
        std::fs::create_dir_all(root.join("Kicks")).unwrap();
        let roots = vec![root.clone()];
        let kicks = root.join("Kicks").canonicalize().unwrap();
        assert_eq!(as_library_has_it(&kicks, &roots), root.join("Kicks"));
        let top = root.canonicalize().unwrap();
        assert_eq!(as_library_has_it(&top, &roots), root);
        let elsewhere = dir.path().canonicalize().unwrap();
        assert_eq!(
            as_library_has_it(&elsewhere, &roots),
            PathBuf::from(hs_core::paths::strip_verbatim(&elsewhere.to_string_lossy()))
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_library_reached_through_a_symlink_keeps_its_spelling() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("Real");
        std::fs::create_dir_all(real.join("Kicks")).unwrap();
        let link = dir.path().join("Linked");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let kicks = link.join("Kicks").canonicalize().unwrap();
        assert_eq!(
            as_library_has_it(&kicks, std::slice::from_ref(&link)),
            link.join("Kicks")
        );
    }

    #[test]
    fn model_scripts_are_written_without_touching_a_made_model() {
        for (os, arch, expected_script, expected_req) in [
            (
                "windows",
                "x86_64",
                "make-drums-model.ps1",
                "requirements.txt",
            ),
            (
                "linux",
                "x86_64",
                "make-drums-model.sh",
                "requirements-linux-x86_64.txt",
            ),
            (
                "linux",
                "aarch64",
                "make-drums-model.sh",
                "requirements-linux-aarch64.txt",
            ),
            (
                "macos",
                "aarch64",
                "make-drums-model.sh",
                "requirements-macos-arm64.txt",
            ),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let folder = dir.path().join("drums-model");
            std::fs::create_dir(&folder).unwrap();
            std::fs::write(folder.join(MADE_MODEL), b"model").unwrap();
            let bundle = model_bundle_for(os, arch).unwrap();
            let script = write_model_scripts_for(&folder, os, arch).unwrap();
            assert_eq!(script, folder.join(expected_script));
            assert_eq!(bundle.script_name, expected_script);
            assert_eq!(bundle.requirements_name, expected_req);
            assert_eq!(
                std::fs::read_to_string(&script).unwrap(),
                bundle.script_text
            );
            assert_eq!(
                std::fs::read_to_string(folder.join("export_drums_onnx.py")).unwrap(),
                EXPORT_DRUMS_PY
            );
            assert_eq!(
                std::fs::read_to_string(folder.join("reference.py")).unwrap(),
                REFERENCE_PY
            );
            let req_text = std::fs::read_to_string(folder.join(expected_req)).unwrap();
            assert_eq!(req_text, bundle.requirements_text);
            assert!(
                req_text.contains("--hash=sha256:"),
                "{expected_req} must contain SHA-256 hashes"
            );
            assert!(!req_text.contains('\r'), "{expected_req} must use LF");
            assert_eq!(std::fs::read(folder.join(MADE_MODEL)).unwrap(), b"model");
            if os == "windows" {
                // The PowerShell script must run in Windows PowerShell 5.1, which reads it as ANSI.
                assert!(bundle.script_text.is_ascii());
            } else {
                assert!(
                    !bundle.script_text.contains('\r'),
                    "{expected_script} must use LF"
                );
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mode = std::fs::metadata(&script).unwrap().permissions().mode() & 0o777;
                    assert_eq!(mode, 0o755, "{expected_script} must be executable");
                }
            }
        }
        // Unsupported OS/arch fails clearly without writing a broken bundle.
        let dir = tempfile::tempdir().unwrap();
        let err = write_model_scripts_for(dir.path(), "macos", "x86_64").unwrap_err();
        assert!(err.contains("macos") && err.contains("x86_64"), "{err}");
        assert!(!dir.path().join("make-drums-model.sh").exists());
    }

    /// The script checks its arguments before it does anything else, so an empty output
    /// path is refused at once. It runs on macOS and Linux only.
    #[cfg(unix)]
    #[test]
    fn the_model_script_refuses_an_empty_output_path() {
        use std::process::{Command, Stdio};
        let dir = tempfile::tempdir().unwrap();
        let script = write_model_scripts_for(dir.path(), "linux", "x86_64").unwrap();
        let run = |args: &[&str]| {
            Command::new("bash")
                .arg(&script)
                .args(args)
                .stdin(Stdio::null())
                .output()
                .unwrap()
        };
        for args in [
            &["--out"][..],
            &["--out", ""],
            &["--out="],
            &["--no-pause", "--out="],
        ] {
            let output = run(args);
            assert_eq!(output.status.code(), Some(2), "{args:?}");
            assert!(
                String::from_utf8_lossy(&output.stderr).contains("--out requires a path"),
                "{args:?}"
            );
        }
        // A path is accepted: `--help` then stops the script right after the arguments.
        for args in [
            &["--out=model.onnx", "-h"][..],
            &["--out", "model.onnx", "-h"],
        ] {
            assert_eq!(run(args).status.code(), Some(0), "{args:?}");
        }
    }

    #[test]
    fn runtime_path_resolves_per_os_and_macos_bundle() {
        let win_exe = PathBuf::from("app").join("hitsounds-rs.exe");
        assert_eq!(
            runtime_path_for(&win_exe, "windows"),
            Some(PathBuf::from("app").join("onnxruntime.dll"))
        );
        assert_eq!(
            runtime_path_for(Path::new("/usr/local/bin/hitsounds-rs"), "linux"),
            Some(PathBuf::from("/usr/local/bin/libonnxruntime.so"))
        );
        assert_eq!(
            runtime_path_for(Path::new("/Users/me/target/debug/hitsounds-rs"), "macos"),
            Some(PathBuf::from("/Users/me/target/debug/libonnxruntime.dylib"))
        );
        assert_eq!(
            runtime_path_for(
                Path::new("/Applications/hitsounds-rs.app/Contents/MacOS/hitsounds-rs"),
                "macos"
            ),
            Some(PathBuf::from(
                "/Applications/hitsounds-rs.app/Contents/Frameworks/libonnxruntime.dylib"
            ))
        );
        // Plain MacOS folder without a .app bundle keeps the sibling lookup.
        assert_eq!(
            runtime_path_for(Path::new("/tmp/Contents/MacOS/hitsounds-rs"), "macos"),
            Some(PathBuf::from("/tmp/Contents/MacOS/libonnxruntime.dylib"))
        );
    }

    #[test]
    fn a_library_copy_says_what_it_did() {
        let folder = Path::new("lib").join("Drums");
        let added = library::Added {
            copied: vec![folder.join("kick.wav")],
            present: vec![folder.join("hat.wav"), folder.join("clap.wav")],
            skipped: 1,
        };
        assert_eq!(
            added_notice(&added, &folder),
            "Copied kick.wav into Drums · Already there: 2 samples · Skipped 1 file that isn't audio"
        );
        let present = library::Added {
            present: vec![folder.join("hat.wav")],
            ..Default::default()
        };
        assert_eq!(added_notice(&present, &folder), "Already there: hat.wav");
        assert_eq!(
            added_notice(&library::Added::default(), &folder),
            "Nothing to copy"
        );
    }

    #[test]
    fn project_names_avoid_taken_and_forbidden_names() {
        let dir = tempfile::tempdir().unwrap();
        let first = free_project_path(dir.path(), "A: B?");
        assert_eq!(first, dir.path().join("A_ B_.hsproj"));
        std::fs::create_dir(&first).unwrap();
        assert_eq!(
            free_project_path(dir.path(), "A: B?"),
            dir.path().join("A_ B_ (2).hsproj")
        );
        assert_eq!(
            free_project_path(dir.path(), " . "),
            dir.path().join("New project.hsproj")
        );
    }

    fn make_synthetic_project(root: &Path) -> PathBuf {
        synthetic_session(root).file().to_path_buf()
    }

    /// A saved project over a one-note synthetic mapset under `root`.
    fn synthetic_session(root: &Path) -> Session {
        let mapset = root.join("1 A - B");
        std::fs::create_dir_all(&mapset).unwrap();
        std::fs::write(
            mapset.join("A - B (me) [Hard].osu"),
            "osu file format v14\n\n[General]\nMode: 0\n\n[Metadata]\nVersion:Hard\n\n[TimingPoints]\n0,500,4,2,0,100,1,0\n\n[HitObjects]\n256,192,1000,1,0,0:0:0:0:\n",
        )
        .unwrap();
        let mapset = mapset.canonicalize().unwrap();
        let mut session =
            Session::create(Arc::new(|_| {}), &mapset, &root.join("song.hsproj"), None).unwrap();
        session.save().unwrap();
        session
    }

    fn start_dirty_worker(root: &Path) -> (Worker, PathBuf, PathBuf) {
        let recovery_dir = root.join("recovery");
        let file = make_synthetic_project(root);
        let worker = Worker::start_for_test(Context::default(), recovery_dir.clone()).unwrap();
        let startup = worker
            .replies
            .recv_timeout(Duration::from_secs(10))
            .unwrap();
        assert!(startup.result.is_ok());

        worker.jobs.send(Job::OpenRecent(file.clone())).unwrap();
        let opened = worker
            .replies
            .recv_timeout(Duration::from_secs(10))
            .unwrap();
        assert!(opened.result.is_ok());

        worker.jobs.send(Job::AddChannel).unwrap();
        let edited = worker
            .replies
            .recv_timeout(Duration::from_secs(10))
            .unwrap();
        assert!(edited.result.is_ok());
        assert!(edited.snapshot.active.as_ref().is_some_and(|p| p.dirty));

        let copy = recovery::path_for(&recovery_dir, &file);
        assert!(copy.is_file(), "recovery copy should be written on edit");
        (worker, file, copy)
    }

    /// D-189: loading a sample with silence at its ends names what was cut.
    #[test]
    fn a_trimmed_sample_load_says_what_it_cut() {
        let root = tempfile::tempdir().unwrap();
        let (worker, _, _) = start_dirty_worker(root.path());
        // A 16-bit mono WAV at 44.1 kHz: 10 ms of silence, 100 ms of sound, 20 ms more.
        let mut frames = vec![0_i16; 441];
        frames.extend(vec![16_000_i16; 4410]);
        frames.extend(vec![0_i16; 882]);
        let data: Vec<u8> = frames.iter().flat_map(|f| f.to_le_bytes()).collect();
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + data.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16_u32.to_le_bytes());
        wav.extend(1_u16.to_le_bytes());
        wav.extend(1_u16.to_le_bytes());
        wav.extend(44_100_u32.to_le_bytes());
        wav.extend((44_100_u32 * 2).to_le_bytes());
        wav.extend(2_u16.to_le_bytes());
        wav.extend(16_u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend((data.len() as u32).to_le_bytes());
        wav.extend(&data);
        let file = root.path().join("kick.wav");
        std::fs::write(&file, wav).unwrap();
        worker
            .jobs
            .send(Job::UseSample {
                channel: None,
                path: Some(file),
            })
            .unwrap();
        let reply = worker
            .replies
            .recv_timeout(Duration::from_secs(10))
            .unwrap();
        match reply.result {
            Ok(Some(Outcome::Selected {
                notice: Some(text), ..
            })) => assert_eq!(text, "Loaded kick.wav (trimmed 10 ms start, 20 ms tail)"),
            Ok(_) => panic!("the trim is named"),
            Err(e) => panic!("{e}"),
        }
    }

    #[test]
    fn unapproved_exit_with_unsaved_changes_preserves_recovery_copy() {
        let root = tempfile::tempdir().unwrap();
        let (worker, file, copy) = start_dirty_worker(root.path());
        drop(worker);

        assert!(
            copy.is_file(),
            "unapproved exit must leave the recovery copy on disk"
        );
        let (loaded_file, project) = recovery::load(&copy).unwrap();
        assert_eq!(loaded_file, file);
        assert_eq!(project.channels.len(), 1);
    }

    #[test]
    fn approved_exit_with_unsaved_changes_removes_recovery_copy() {
        let root = tempfile::tempdir().unwrap();
        let (mut worker, _, copy) = start_dirty_worker(root.path());
        worker.approve_exit();
        drop(worker);

        assert!(
            !copy.exists(),
            "approved exit must remove the recovery copy"
        );
    }

    /// End to end: a save removes the copy, and the exit that follows finds nothing to
    /// remove. The shutdown branch itself is tested by
    /// `unapproved_exit_when_nothing_is_unsaved_leaves_no_recovery_copy`.
    #[test]
    fn unapproved_exit_after_a_save_leaves_no_recovery_copy() {
        let root = tempfile::tempdir().unwrap();
        let (worker, _, copy) = start_dirty_worker(root.path());
        worker.jobs.send(Job::Save).unwrap();
        let saved = worker
            .replies
            .recv_timeout(Duration::from_secs(10))
            .unwrap();
        assert!(saved.result.is_ok());
        assert!(!saved.snapshot.active.as_ref().is_some_and(|p| p.dirty));
        drop(worker);

        assert!(
            !copy.exists(),
            "clean project shutdown must leave no recovery copy"
        );
    }

    /// A worker state with a recovery folder, and a saved project open in it.
    fn state_with_open_project(root: &Path) -> (State, Option<Session>, PathBuf) {
        let ctx = Context::default();
        #[cfg(windows)]
        let opener = Owner::for_test();
        #[cfg(not(windows))]
        let (opener, _host) = file_dialog::channel(&ctx);
        let state = State::new(ctx, opener, None, Some(root.join("recovery")));
        let session = synthetic_session(root);
        let file = session.file().to_path_buf();
        (state, Some(session), file)
    }

    /// Changes the open project, which makes it unsaved.
    fn edit(slot: &mut Option<Session>, name: &str) {
        slot.as_mut().unwrap().project.name = name.into();
        assert!(slot.as_ref().unwrap().dirty());
    }

    #[test]
    fn unapproved_exit_when_nothing_is_unsaved_leaves_no_recovery_copy() {
        let root = tempfile::tempdir().unwrap();
        let (mut state, mut slot, file) = state_with_open_project(root.path());
        let copy = recovery::path_for(&root.path().join("recovery"), &file);
        edit(&mut slot, "edited");
        state.autosave(&slot, false);
        assert!(copy.is_file(), "the edit should have a recovery copy");
        // The save happens outside the autosave, so the copy is still there when the
        // exit arrives: `shut_down` itself must see that nothing is unsaved.
        slot.as_mut().unwrap().save().unwrap();
        assert!(copy.is_file());
        state.shut_down(&slot, false);

        assert!(
            !copy.exists(),
            "an exit with nothing unsaved must remove this run's recovery copy"
        );
    }

    #[test]
    fn unapproved_exit_with_unsaved_changes_writes_the_newest_project_to_the_copy() {
        let root = tempfile::tempdir().unwrap();
        let (mut state, mut slot, file) = state_with_open_project(root.path());
        let copy = recovery::path_for(&root.path().join("recovery"), &file);
        edit(&mut slot, "first");
        state.autosave(&slot, false);
        edit(&mut slot, "second");
        // The busy interval holds this one back; the exit must not leave it out.
        state.autosave(&slot, false);
        state.shut_down(&slot, false);

        let (loaded, project) = recovery::load(&copy).unwrap();
        assert_eq!(loaded, file);
        assert_eq!(project.name, "second");
    }

    #[test]
    fn unapproved_exit_flushes_an_edit_the_busy_interval_held_back() {
        let root = tempfile::tempdir().unwrap();
        let (worker, _, copy) = start_dirty_worker(root.path());
        // A second edit right after the first lands inside the busy interval.
        worker.jobs.send(Job::AddChannel).unwrap();
        let edited = worker
            .replies
            .recv_timeout(Duration::from_secs(10))
            .unwrap();
        assert!(edited.result.is_ok());
        drop(worker);

        let (_, project) = recovery::load(&copy).unwrap();
        assert_eq!(
            project.channels.len(),
            2,
            "the copy must hold the project as it was at exit"
        );
    }

    fn named(name: &str) -> Project {
        Project::new(name, "mapset")
    }

    fn open<'a>(file: &'a Path, project: &'a Project, dirty: bool) -> Option<Open<'a>> {
        Some(Open {
            file,
            dirty,
            project,
        })
    }

    /// The name of the project the copy for `file` holds, if there is a copy.
    fn copy_name(dir: &Path, file: &Path) -> Option<String> {
        let copy = recovery::path_for(dir, file);
        copy.is_file()
            .then(|| recovery::load(&copy).unwrap().1.name)
    }

    #[test]
    fn busy_edits_are_written_at_most_once_per_busy_interval() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("song.hsproj");
        let (a, b, c) = (named("a"), named("b"), named("c"));
        let mut autosave = Autosave::default();
        let t0 = Instant::now();
        let copy = || copy_name(dir.path(), &file);

        autosave.sync(dir.path(), open(&file, &a, true), false, t0);
        assert_eq!(copy().as_deref(), Some("a"));
        // Jobs keep coming: the copy waits until the interval is up.
        let nearly = t0 + AUTOSAVE_BUSY - Duration::from_millis(1);
        for at in [t0 + Duration::from_secs(1), nearly] {
            autosave.sync(dir.path(), open(&file, &b, true), false, at);
            assert_eq!(copy().as_deref(), Some("a"), "at {at:?}");
        }
        autosave.sync(dir.path(), open(&file, &b, true), false, t0 + AUTOSAVE_BUSY);
        assert_eq!(copy().as_deref(), Some("b"));
        // An idle wake writes at once, whatever the interval says.
        let soon = t0 + AUTOSAVE_BUSY + Duration::from_secs(1);
        autosave.sync(dir.path(), open(&file, &c, true), true, soon);
        assert_eq!(copy().as_deref(), Some("c"));
    }

    #[test]
    fn the_first_edit_after_a_save_gets_a_copy_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("song.hsproj");
        let (a, b) = (named("a"), named("b"));
        let mut autosave = Autosave::default();
        let t0 = Instant::now();
        let second = Duration::from_secs(1);

        autosave.sync(dir.path(), open(&file, &a, true), false, t0);
        assert_eq!(copy_name(dir.path(), &file).as_deref(), Some("a"));
        // A save cleans the project, which removes the copy.
        autosave.sync(dir.path(), open(&file, &a, false), false, t0 + second);
        assert_eq!(copy_name(dir.path(), &file), None);
        // The edit that follows must not wait for the interval of a copy that is gone.
        autosave.sync(dir.path(), open(&file, &b, true), false, t0 + 2 * second);
        assert_eq!(copy_name(dir.path(), &file).as_deref(), Some("b"));
    }

    #[test]
    fn an_unapproved_exit_leaves_the_copy_at_the_latest_project() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("song.hsproj");
        let (a, b, c) = (named("a"), named("b"), named("c"));
        let mut autosave = Autosave::default();
        let t0 = Instant::now();
        let second = Duration::from_secs(1);

        autosave.sync(dir.path(), open(&file, &a, true), false, t0);
        autosave.sync(dir.path(), open(&file, &b, true), false, t0 + second);
        assert_eq!(
            copy_name(dir.path(), &file).as_deref(),
            Some("a"),
            "the busy interval is holding the newer project back"
        );
        autosave.finish(dir.path(), open(&file, &b, true), false, t0 + 2 * second);
        assert_eq!(copy_name(dir.path(), &file).as_deref(), Some("b"));
        // After shutdown nothing is written.
        autosave.sync(dir.path(), open(&file, &c, true), true, t0 + 3 * second);
        assert_eq!(copy_name(dir.path(), &file).as_deref(), Some("b"));
    }

    #[test]
    fn an_approved_exit_removes_the_copy_without_writing_a_newer_one() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("song.hsproj");
        let (a, b) = (named("a"), named("b"));
        let mut autosave = Autosave::default();
        let t0 = Instant::now();

        autosave.sync(dir.path(), open(&file, &a, true), false, t0);
        autosave.sync(dir.path(), open(&file, &b, true), false, t0);
        autosave.finish(dir.path(), open(&file, &b, true), true, t0);
        assert_eq!(copy_name(dir.path(), &file), None);
    }

    #[test]
    fn an_exit_with_nothing_unsaved_removes_only_the_copy_this_run_wrote() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("song.hsproj");
        let a = named("a");
        let t0 = Instant::now();

        let mut ours = Autosave::default();
        ours.sync(dir.path(), open(&file, &a, true), false, t0);
        ours.finish(dir.path(), open(&file, &a, false), false, t0);
        assert_eq!(copy_name(dir.path(), &file), None);

        // A copy an earlier run left stays until the user decides about it (D-131).
        recovery::write(dir.path(), &file, &named("earlier")).unwrap();
        let mut theirs = Autosave::default();
        theirs.sync(dir.path(), open(&file, &a, false), false, t0);
        theirs.finish(dir.path(), open(&file, &a, false), false, t0);
        assert_eq!(copy_name(dir.path(), &file).as_deref(), Some("earlier"));
    }

    #[test]
    fn panic_unwinding_keeps_recovery_copy_even_when_exit_was_approved() {
        let root = tempfile::tempdir().unwrap();
        let (mut worker, _, copy) = start_dirty_worker(root.path());
        worker.approve_exit();
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _worker = worker;
            panic!("simulated UI panic");
        }));
        assert!(caught.is_err());
        assert!(
            copy.is_file(),
            "panic unwinding must keep the recovery copy"
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn unapproved_exit_with_open_dialog_preserves_recovery_copy_and_joins() {
        let root = tempfile::tempdir().unwrap();
        let (mut worker, _, copy) = start_dirty_worker(root.path());
        worker.jobs.send(Job::Open).unwrap();
        let started = std::time::Instant::now();
        while !worker.poll_pending_dialog_for_test() {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "worker did not open the file dialog"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(worker);

        assert!(
            copy.is_file(),
            "unapproved exit with an open dialog must preserve the recovery copy"
        );
    }

    // --- v1.5.0 Default hitnormal & Sample shaping ---

    /// A 16-bit mono 44.1 kHz WAV of `ms` milliseconds at `amp`, starting loud so the
    /// load keeps it whole.
    fn tone(ms: usize, amp: i16) -> Vec<u8> {
        let frames: Vec<i16> = (0..ms * 441 / 10)
            .map(|i| if i % 4 < 2 { amp } else { -amp })
            .collect();
        let data: Vec<u8> = frames.iter().flat_map(|f| f.to_le_bytes()).collect();
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + data.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16_u32.to_le_bytes());
        wav.extend(1_u16.to_le_bytes());
        wav.extend(1_u16.to_le_bytes());
        wav.extend(44_100_u32.to_le_bytes());
        wav.extend((44_100_u32 * 2).to_le_bytes());
        wav.extend(2_u16.to_le_bytes());
        wav.extend(16_u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend((data.len() as u32).to_le_bytes());
        wav.extend(&data);
        wav
    }

    fn send(worker: &Worker, job: Job) -> Reply {
        worker.jobs.send(job).unwrap();
        let reply = worker
            .replies
            .recv_timeout(Duration::from_secs(20))
            .unwrap();
        if let Err(e) = &reply.result {
            panic!("{e}");
        }
        reply
    }

    /// D-203: the view carries each sample channel's waveform, what its shaping makes
    /// of it and what that costs; replacing the sample keeps gain, clipping and speed
    /// and drops the old file's trims and fades.
    #[test]
    fn a_replaced_sample_keeps_gain_and_speed_and_drops_its_trims() {
        let root = tempfile::tempdir().unwrap();
        let (worker, _, _) = start_dirty_worker(root.path());
        let kick = root.path().join("kick.wav");
        std::fs::write(&kick, tone(100, 12_000)).unwrap();
        let reply = send(
            &worker,
            Job::UseSample {
                channel: None,
                path: Some(kick),
            },
        );
        let view = reply.snapshot.active.unwrap();
        let channel = view.project.channels.last().unwrap().clone();
        let shape = &view.samples[&channel.id];
        assert!((shape.wave.duration_ms - 100.0).abs() < 0.5);
        assert!(shape.stats.is_some_and(|s| !s.clipped));
        assert_eq!(shape.fx_file_cost, None, "an unshaped sample costs nothing");

        let shaped = hs_core::SampleFx {
            gain: 3.0,
            soft_clip: true,
            start_ms: 5,
            end_ms: Some(60),
            fade_out_ms: 10,
            anti_click_in: true,
            speed: 1.5,
            keep_pitch: true,
        };
        let mut props = ChannelProps::from(&channel);
        props.sample_fx = shaped;
        let reply = send(
            &worker,
            Job::Edit(Edit::SetChannel {
                id: channel.id,
                props,
            }),
        );
        let view = reply.snapshot.active.unwrap();
        let shape = &view.samples[&channel.id];
        let stats = shape.stats.unwrap();
        assert!(stats.clipped && stats.pre_clip_peak > 1.0, "{stats:?}");
        // Keep pitch stretches by whole grains, so the length is near, not exact.
        assert!((stats.duration_ms - 55.0 / 1.5).abs() < 5.0, "{stats:?}");
        assert!(
            shape.fx_file_cost.is_some(),
            "a shaped sample shows its cost"
        );

        let snare = root.path().join("snare.wav");
        std::fs::write(&snare, tone(80, 12_000)).unwrap();
        let reply = send(
            &worker,
            Job::UseSample {
                channel: Some(channel.id),
                path: Some(snare),
            },
        );
        let view = reply.snapshot.active.unwrap();
        let fx = view.project.channel(channel.id).unwrap().sample_fx;
        assert_eq!(
            fx,
            hs_core::SampleFx {
                gain: 3.0,
                soft_clip: true,
                speed: 1.5,
                keep_pitch: true,
                ..hs_core::SampleFx::default()
            }
        );
        assert!((view.samples[&channel.id].wave.duration_ms - 80.0).abs() < 0.5);
    }

    /// D-202: a chosen file becomes the default hitnormal, with the fallback following
    /// it when none was set, in one undo step.
    #[test]
    fn a_default_hitnormal_file_is_imported_as_one_step() {
        let root = tempfile::tempdir().unwrap();
        let (worker, _, _) = start_dirty_worker(root.path());
        let file = root.path().join("soft-hn.wav");
        std::fs::write(&file, tone(60, 6_000)).unwrap();
        let reply = send(&worker, Job::ImportDefaultHitnormal(Some(file)));
        let view = reply.snapshot.active.unwrap();
        let default = &view.project.export.default_hitnormal;
        assert!(
            default
                .file()
                .is_some_and(|p| p.file_name().unwrap() == "soft-hn.wav")
        );
        assert_eq!(
            view.project.fallback,
            hs_core::FallbackTarget::DefaultHitnormal
        );
        let reply = send(&worker, Job::History { redo: false });
        let view = reply.snapshot.active.unwrap();
        assert_eq!(view.project.export.default_hitnormal.file(), None);
        assert_eq!(view.project.fallback, hs_core::FallbackTarget::None);
    }
}
