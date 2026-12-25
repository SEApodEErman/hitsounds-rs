//! What the interface can ask the worker to do, and how the app describes a running job.

use crate::{export_view::ExportRequest, i18n};
use hs_core::{
    BuiltinTemplate, ChannelId, Edit, GroupId, instrument::MiddleC, midi::SourceKey,
    project::Monitor,
};
use hs_session::midi_import::ImportChange;
use hs_session::{Levels, separation::SeparatedStem};
use osu_format::SampleSet;
use std::path::PathBuf;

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
    AddingTemplate,
    SavingTemplate,
    UpdatingTemplates,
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
            Self::AddingTemplate => "busy-adding-template",
            Self::SavingTemplate => "busy-saving-template",
            Self::UpdatingTemplates => "busy-updating-templates",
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

/// Which hitsound template: one that comes with the app, or one the user saved, known by
/// its folder (D-216).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TemplateSource {
    Builtin(BuiltinTemplate),
    Saved(PathBuf),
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
    /// for, with the hitsound import tab open on it. Its mapset is the folder it is in,
    /// or the one folder beside it with the same set number (D-66).
    ImportHitsounds(Option<PathBuf>),
    /// Read a hitsounded difficulty into the open project's hitsound import tab
    /// (D-139); `None` asks for it.
    HitsoundImport(Option<PathBuf>),
    /// A change made in the hitsound import tab.
    HsImport(hs_session::hitsound_import::HsChange),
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
    /// Add a template's channels below the project's, as one undo step (D-216).
    ApplyTemplate {
        template: TemplateSource,
        /// Off: the layout alone, on the skin's samples.
        with_samples: bool,
    },
    /// Add one channel of a template the same way: its place in the template (D-216).
    ApplyTemplateChannel {
        template: TemplateSource,
        channel: usize,
        with_samples: bool,
    },
    /// Save the project's sample channels, or one group's, as a new template (D-216).
    SaveTemplate {
        group: Option<GroupId>,
    },
    /// Replace what the template in this folder holds with the project's sample channels.
    UpdateTemplate(PathBuf),
    RenameTemplate {
        dir: PathBuf,
        name: String,
    },
    /// Delete the template in this folder, samples and all.
    DeleteTemplate(PathBuf),
    /// Read the templates folder again, after files were put in it by hand.
    RescanTemplates,
    /// Play a template's channel once, as it would sound in the project (D-203, D-216).
    AuditionTemplateChannel {
        dir: PathBuf,
        channel: usize,
    },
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
    AddSoundFont(Option<crate::editor::preset_picker::PresetFor>),
    /// Read a MIDI file into the import tab (D-101); `None` asks for it.
    ImportMidi(Option<PathBuf>),
    /// A change made in the MIDI import tab.
    MidiImport(ImportChange),
    /// Use a library sample for a drum source of the pending import (keysounds.md §12.9).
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
    /// Save the import's mapping under a name, for the next imports (keysounds.md §12.9).
    SaveMidiMap(String),
    /// Start the import's rows from a saved mapping, or from the defaults with `None`.
    UseMidiMap(Option<String>),
    /// See which linked MIDI files changed since they were imported (D-104).
    CheckMidiLinks,
    /// Reload one linked MIDI file, or every changed one with `None` (keysounds.md
    /// keysounds.md §12.12).
    ReloadMidi(Option<usize>),
    /// Open the import tab on a link's stored settings (keysounds.md §12.12).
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
    /// Sets a custom slide or whistle file on one or more sliders in a difficulty (D-144,
    /// D-147).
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
    pub(super) fn chosen_paths(&self) -> Vec<PathBuf> {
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
            Self::HsImport(hs_session::hitsound_import::HsChange::Settings(_)) => {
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
            Self::ApplyTemplate { .. } | Self::ApplyTemplateChannel { .. } => Busy::AddingTemplate,
            Self::SaveTemplate { .. } | Self::UpdateTemplate(_) => Busy::SavingTemplate,
            Self::RenameTemplate { .. } | Self::DeleteTemplate(_) | Self::RescanTemplates => {
                Busy::UpdatingTemplates
            }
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
            | Self::AuditionSliderSample { .. }
            | Self::AuditionTemplateChannel { .. } => Busy::Auditioning,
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

    pub(super) fn changes_project_view(&self) -> bool {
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
                | Self::AuditionTemplateChannel { .. }
                | Self::SaveTemplate { .. }
                | Self::UpdateTemplate(_)
                | Self::RenameTemplate { .. }
                | Self::DeleteTemplate(_)
                | Self::RescanTemplates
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

    pub(super) fn invalidates_guides(&self) -> bool {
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

    pub(super) fn invalidates_backups(&self) -> bool {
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

    pub(super) fn invalidates_badges(&self) -> bool {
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
