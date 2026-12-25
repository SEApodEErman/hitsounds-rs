//! The Ctrl+K command palette: every action the shell and editor offer, searchable by name.
//!
//! The palette only builds [`Intent`]s. It never reaches into the session, so it cannot do
//! anything the menus, buttons and shortcuts cannot (D-48: behaviour lives in `hs-session`).

use crate::{
    app::{Dialog, Intent},
    editor::{EditorAction, Panel, Tool, template_menu},
    i18n::{self, Locale},
    shortcuts::{self, Shortcut},
    theme as t,
    views::Emit,
    worker::{Job, ProjectView, TemplateSource},
};
use eframe::egui::{
    self, Align2, Button, Context, Id, Key, Modifiers, RichText, ScrollArea, TextEdit, vec2,
};
use egui_phosphor::regular as icons;
use fluent_bundle::FluentValue;
use hs_core::{BuiltinTemplate, project::Monitor};
use hs_session::template_folder::SavedTemplate;

const MAX_LIST_HEIGHT: f32 = 340.0;

pub struct Command {
    pub(crate) label: String,
    /// The English label, when the active language's differs, so English searches
    /// still find the command (D-153).
    english: Option<String>,
    shortcut: &'static str,
    icon: &'static str,
    intent: Intent,
}

impl Command {
    fn new(
        label: impl Into<String>,
        shortcut: &'static str,
        icon: &'static str,
        intent: Intent,
    ) -> Self {
        Self {
            label: label.into(),
            english: None,
            shortcut,
            icon,
            intent,
        }
    }

    /// A command named by a Fluent message, in the active language and in English
    /// (D-151, D-153).
    fn text(key: &str, shortcut: &'static str, icon: &'static str, intent: Intent) -> Self {
        Self::new(i18n::t(key), shortcut, icon, intent).english(i18n::t_en(key))
    }

    /// [`Command::text`] for a message with arguments, such as a channel name.
    fn args(
        key: &str,
        args: &[(&str, FluentValue<'_>)],
        shortcut: &'static str,
        icon: &'static str,
        intent: Intent,
    ) -> Self {
        Self::new(i18n::tf(key, args), shortcut, icon, intent).english(i18n::tf_en(key, args))
    }

    /// [`Command::args`] for an argument that is itself translated, such as a tool's
    /// name: `english` holds the arguments in English, so an English search finds it
    /// in every language (D-153).
    fn args_en(
        key: &str,
        args: &[(&str, FluentValue<'_>)],
        english: &[(&str, FluentValue<'_>)],
        shortcut: &'static str,
        icon: &'static str,
        intent: Intent,
    ) -> Self {
        Self::new(i18n::tf(key, args), shortcut, icon, intent).english(i18n::tf_en(key, english))
    }

    /// Lets an English search find this command too (D-153).
    fn english(mut self, english: String) -> Self {
        if english != self.label {
            self.english = Some(english);
        }
        self
    }

    /// What the search matches: the label, then the English label if different, one per
    /// line. [`rank`] scores each line on its own (D-153).
    fn search_text(&self) -> String {
        match &self.english {
            Some(english) => format!("{}\n{english}", self.label),
            None => self.label.clone(),
        }
    }
}

/// D-150: one command per language, each in its own name, plus following Windows.
fn languages(list: &mut Vec<Command>) {
    let language = |name: String| i18n::tf("palette-language", &[("language", name.into())]);
    let english = |name: String| i18n::tf_en("palette-language", &[("language", name.into())]);
    let system = i18n::system_locale();
    let following = |english_name: bool| {
        let name = if english_name {
            system.english_name()
        } else {
            system.native_name()
        };
        let args = [("language", name.into())];
        if english_name {
            english(i18n::tf_en("language-system-default", &args))
        } else {
            language(i18n::tf("language-system-default", &args))
        }
    };
    list.push(
        Command::new(
            following(false),
            "",
            icons::GLOBE,
            Intent::Job(Job::Language(None)),
        )
        .english(following(true)),
    );
    for locale in Locale::ALL {
        list.push(
            Command::new(
                language(locale.native_name().to_owned()),
                "",
                icons::GLOBE,
                Intent::Job(Job::Language(Some(locale.tag().to_owned()))),
            )
            .english(english(locale.english_name().to_owned())),
        );
    }
}

/// The palette's commands as label and editor act, for the editor's tests.
#[cfg(test)]
pub(crate) fn editor_acts(cx: &Offer<'_>) -> Vec<(String, EditorAction)> {
    commands(cx)
        .into_iter()
        .filter_map(|c| match c.intent {
            Intent::Editor(act) => Some((c.label, act)),
            _ => None,
        })
        .collect()
}

#[derive(Default)]
pub struct Palette {
    query: String,
    selected: usize,
}

/// What the palette is allowed to offer right now.
pub struct Offer<'a> {
    pub project: Option<&'a ProjectView>,
    /// False while a job runs: only dialogs are offered, since the app ignores the rest.
    pub ready: bool,
    pub exporting: bool,
    pub playing: bool,
    /// A drum separation is running (D-72).
    pub separating: bool,
    /// The next interface scale up and down that fits, if any (D-68).
    pub larger: Option<f32>,
    pub smaller: Option<f32>,
    /// Listening levels, for the mute commands (D-77).
    pub levels: hs_session::Levels,
    /// The user's hitsound templates (D-216).
    pub templates: &'a [SavedTemplate],
    /// The workspace's selection and channel, while the editor is on screen.
    pub editor: Option<crate::editor::Status>,
}

/// A command per pointer tool and per panel. Their names are translated too, so the
/// English line is built from their English names (D-153): "draw" and "mixer" find
/// them in every language.
fn tool_and_panel_commands() -> Vec<Command> {
    let tools = Tool::ALL.into_iter().map(|tool| {
        Command::args_en(
            "palette-tool",
            &[("tool", tool.label().into())],
            &[("tool", tool.label_en().into())],
            tool.shortcut(),
            icons::CURSOR,
            Intent::Editor(EditorAction::Tool(tool)),
        )
    });
    let panels = Panel::ALL.into_iter().map(|panel| {
        Command::args_en(
            "palette-toggle-panel",
            &[("panel", panel.label().into())],
            &[("panel", panel.label_en().into())],
            panel.shortcut(),
            panel.icon(),
            Intent::Editor(EditorAction::Toggle(panel)),
        )
    });
    tools.chain(panels).collect()
}

/// Every command that currently makes sense, in the order they show with an empty query.
pub fn commands(cx: &Offer<'_>) -> Vec<Command> {
    let mut list = Vec::new();
    let dialogs = |list: &mut Vec<Command>| {
        list.push(Command::text(
            "palette-app-settings",
            shortcuts::label(Shortcut::Settings),
            icons::GEAR,
            Intent::Show(Dialog::Settings),
        ));
        list.push(Command::text(
            "palette-help",
            shortcuts::label(Shortcut::Help),
            icons::QUESTION,
            Intent::Show(Dialog::Help),
        ));
        list.push(Command::text(
            "palette-about",
            "",
            icons::INFO,
            Intent::Show(Dialog::About),
        ));
    };
    // D-68: offered whenever jobs can run, in or out of a project.
    let scales = |list: &mut Vec<Command>| {
        if let Some(scale) = cx.larger {
            list.push(Command::args(
                "palette-scale-larger",
                &[("scale", t::scale_label(scale).into())],
                shortcuts::label(Shortcut::ScaleUp),
                icons::MAGNIFYING_GLASS_PLUS,
                Intent::Job(Job::UiScale(Some(scale))),
            ));
        }
        if let Some(scale) = cx.smaller {
            list.push(Command::args(
                "palette-scale-smaller",
                &[("scale", t::scale_label(scale).into())],
                shortcuts::label(Shortcut::ScaleDown),
                icons::MAGNIFYING_GLASS_MINUS,
                Intent::Job(Job::UiScale(Some(scale))),
            ));
        }
        list.push(Command::text(
            "palette-scale-reset",
            shortcuts::label(Shortcut::ScaleReset),
            icons::MAGNIFYING_GLASS,
            Intent::Job(Job::UiScale(None)),
        ));
    };
    if !cx.ready {
        dialogs(&mut list);
        return list;
    }
    let Some(project) = cx.project else {
        list.push(Command::text(
            "palette-new-project",
            shortcuts::label(Shortcut::NewProject),
            icons::FILE_PLUS,
            Intent::Job(Job::Create),
        ));
        list.push(Command::text(
            "palette-open-project",
            shortcuts::label(Shortcut::OpenProject),
            icons::FOLDER_OPEN,
            Intent::Job(Job::Open),
        ));
        list.push(Command::text(
            "palette-new-from-hitsounds",
            "",
            icons::FILE_ARROW_DOWN,
            Intent::Job(Job::ImportHitsounds(None)),
        ));
        list.push(Command::text(
            "palette-choose-skin",
            "",
            icons::FOLDER,
            Intent::Job(Job::ChooseSkin),
        ));
        list.push(Command::text(
            "palette-add-library",
            "",
            icons::FOLDER_PLUS,
            Intent::Job(Job::AddLibrary),
        ));
        list.push(Command::text(
            "palette-rescan-library",
            "",
            icons::ARROWS_CLOCKWISE,
            Intent::RescanLibrary(None),
        ));
        scales(&mut list);
        languages(&mut list);
        dialogs(&mut list);
        return list;
    };

    if cx.exporting {
        list.push(Command::text(
            "palette-back-to-editor",
            "Esc",
            icons::ARROW_LEFT,
            Intent::CloseExport,
        ));
        list.push(Command::text(
            "palette-save",
            shortcuts::label(Shortcut::Save),
            icons::FLOPPY_DISK,
            Intent::Job(Job::Save),
        ));
        dialogs(&mut list);
        return list;
    }

    playback_commands(cx, project, &mut list);
    layer_commands(project, &mut list);
    channel_commands(cx, project, &mut list);
    pattern_commands(cx, project, &mut list);
    row_commands(project, &mut list);
    list.push(Command::text(
        "palette-add-channel",
        "",
        icons::PLUS,
        Intent::Job(Job::AddChannel),
    ));
    template_commands(cx, project, &mut list);
    list.push(Command::text(
        "palette-next-bookmark",
        shortcuts::label(Shortcut::NextBookmark),
        icons::BOOKMARK_SIMPLE,
        Intent::Editor(EditorAction::NextBookmark),
    ));
    list.push(Command::text(
        "palette-previous-bookmark",
        shortcuts::label(Shortcut::PreviousBookmark),
        icons::BOOKMARK_SIMPLE,
        Intent::Editor(EditorAction::PreviousBookmark),
    ));
    list.push(Command::text(
        "palette-export",
        shortcuts::label(Shortcut::Export),
        icons::EXPORT,
        Intent::OpenExport,
    ));
    list.push(Command::text(
        "palette-save",
        shortcuts::label(Shortcut::Save),
        icons::FLOPPY_DISK,
        Intent::Job(Job::Save),
    ));
    if project.can_undo {
        list.push(Command::text(
            "palette-undo",
            shortcuts::label(Shortcut::Undo),
            icons::ARROW_COUNTER_CLOCKWISE,
            Intent::Job(Job::History { redo: false }),
        ));
    }
    if project.can_redo {
        list.push(Command::text(
            "palette-redo",
            shortcuts::label(Shortcut::Redo),
            icons::ARROW_CLOCKWISE,
            Intent::Job(Job::History { redo: true }),
        ));
    }
    list.extend(tool_and_panel_commands());
    selection_commands(cx, &mut list);
    list.push(Command::text(
        "palette-project-settings",
        "",
        icons::SLIDERS,
        Intent::Show(Dialog::Project),
    ));
    list.push(Command::text(
        "palette-refresh",
        "",
        icons::ARROWS_CLOCKWISE,
        Intent::Job(Job::Refresh { automatic: false }),
    ));
    list.push(Command::text(
        "palette-rescan-library",
        "",
        icons::ARROWS_CLOCKWISE,
        Intent::RescanLibrary(None),
    ));
    list.push(Command::text(
        "palette-change-mapset",
        "",
        icons::FOLDER_OPEN,
        Intent::Job(Job::ChangeMapset),
    ));
    if cx.separating {
        list.push(Command::text(
            "palette-cancel-separation",
            "",
            icons::STOP,
            Intent::CancelSeparation,
        ));
    } else {
        list.push(Command::text(
            if project.project.audio.stem_origin.is_some() {
                "palette-separate-again"
            } else {
                "palette-separate"
            },
            "",
            icons::WAVEFORM,
            Intent::Job(Job::Separate),
        ));
    }
    import_commands(project, &mut list);
    if !project.warnings.is_empty() {
        list.push(Command::text(
            "palette-warnings",
            "",
            icons::WARNING,
            Intent::Show(Dialog::Warnings),
        ));
    }
    list.push(Command::text(
        "palette-close-project",
        shortcuts::label(Shortcut::CloseProject),
        icons::X,
        Intent::Job(Job::Close),
    ));
    list.push(Command::text(
        "palette-new-project",
        shortcuts::label(Shortcut::NewProject),
        icons::FILE_PLUS,
        Intent::Job(Job::Create),
    ));
    list.push(Command::text(
        "palette-new-from-hitsounds",
        "",
        icons::FILE_ARROW_DOWN,
        Intent::Job(Job::ImportHitsounds(None)),
    ));
    list.push(Command::text(
        "palette-open-project",
        shortcuts::label(Shortcut::OpenProject),
        icons::FOLDER_OPEN,
        Intent::Job(Job::Open),
    ));
    scales(&mut list);
    languages(&mut list);
    dialogs(&mut list);
    list
}

/// Play, the start of the song, and what is heard.
fn playback_commands(cx: &Offer<'_>, project: &ProjectView, list: &mut Vec<Command>) {
    list.push(Command::text(
        if cx.playing {
            "palette-pause"
        } else {
            "palette-play"
        },
        shortcuts::label(Shortcut::PlayPause),
        if cx.playing {
            icons::PAUSE
        } else {
            icons::PLAY
        },
        Intent::TogglePlayback,
    ));
    list.push(Command::text(
        "palette-go-to-start",
        shortcuts::label(Shortcut::GoToStart),
        icons::SKIP_BACK,
        Intent::Editor(EditorAction::GoToStart),
    ));
    let levels = cx.levels;
    list.push(Command::text(
        if levels.hits_muted {
            "palette-unmute-channels"
        } else {
            "palette-mute-channels"
        },
        "",
        icons::SPEAKER_SIMPLE_SLASH,
        Intent::Job(Job::Levels(hs_session::Levels {
            hits_muted: !levels.hits_muted,
            ..levels
        })),
    ));
    list.push(Command::text(
        if levels.music_muted {
            "palette-unmute-music"
        } else {
            "palette-mute-music"
        },
        "",
        icons::SPEAKER_SIMPLE_SLASH,
        Intent::Job(Job::Levels(hs_session::Levels {
            music_muted: !levels.music_muted,
            ..levels
        })),
    ));
    if project.stem_ready {
        let (label, to) = match project.project.audio.monitor {
            Monitor::Original => ("palette-listen-stem", Monitor::Stems),
            Monitor::Stems => ("palette-listen-song", Monitor::Original),
        };
        list.push(Command::text(
            label,
            shortcuts::label(Shortcut::ToggleMonitor),
            icons::WAVEFORM,
            Intent::Job(Job::Monitor(to)),
        ));
    }
}

/// The next issue, and the other layers.
fn layer_commands(project: &ProjectView, list: &mut Vec<Command>) {
    let layer = project.layer.file.as_deref();
    if layer.is_some() {
        list.push(Command::text(
            "palette-next-issue",
            shortcuts::label(Shortcut::NextIssue),
            icons::ARROW_DOWN,
            Intent::StepIssue { backwards: false },
        ));
        list.push(Command::text(
            "palette-previous-issue",
            shortcuts::label(Shortcut::PreviousIssue),
            icons::ARROW_UP,
            Intent::StepIssue { backwards: true },
        ));
        list.push(Command::text(
            "palette-edit-base-layer",
            "",
            icons::STACK,
            Intent::Job(Job::SelectLayer(None)),
        ));
    }
    for diff in &project.project.diffs {
        if layer == Some(diff.file.as_str()) || !project.available_diffs.contains(&diff.file) {
            continue;
        }
        list.push(Command::args(
            "palette-edit-difficulty",
            &[("difficulty", diff.label.as_str().into())],
            "",
            icons::STACK,
            Intent::Job(Job::SelectLayer(Some(diff.file.clone()))),
        ));
    }
}

fn channel_commands(cx: &Offer<'_>, project: &ProjectView, list: &mut Vec<Command>) {
    for channel in &project.project.channels {
        list.push(Command::args(
            "palette-go-to-channel",
            &[("channel", channel.name.as_str().into())],
            "",
            icons::MUSIC_NOTES,
            Intent::SelectChannel(channel.id),
        ));
    }
    // D-179, D-185: the selected channel's volume curve.
    if let Some(channel) = cx
        .editor
        .and_then(|status| status.channel)
        .and_then(|id| project.project.channel(id))
    {
        list.push(Command::args(
            "palette-edit-volume-curve",
            &[("channel", channel.name.as_str().into())],
            "",
            icons::CHART_LINE,
            Intent::Editor(EditorAction::EditLevel(Some(channel.id))),
        ));
    }
}

/// Adding each hitsound template, saving the setup as one, and reading the folder again
/// (D-216).
fn template_commands(cx: &Offer<'_>, project: &ProjectView, list: &mut Vec<Command>) {
    for builtin in BuiltinTemplate::ALL {
        let english = match builtin {
            BuiltinTemplate::StarterDrumKit => i18n::t_en("template-starter-kit"),
        };
        list.push(Command::args_en(
            "palette-add-template",
            &[("template", template_menu::builtin_name(builtin).into())],
            &[("template", english.into())],
            "",
            icons::PLUS,
            template_menu::add(TemplateSource::Builtin(builtin)),
        ));
    }
    for saved in cx.templates {
        let name = template_menu::shown_name(&saved.template.name, &saved.dir);
        list.push(Command::args(
            "palette-add-template",
            &[("template", name.into())],
            "",
            icons::PLUS,
            template_menu::add(TemplateSource::Saved(saved.dir.clone())),
        ));
    }
    if template_menu::can_save(project, None) {
        list.push(Command::text(
            "palette-save-template",
            "",
            icons::FLOPPY_DISK,
            Intent::Job(Job::SaveTemplate { group: None }),
        ));
    }
    list.push(Command::text(
        "palette-rescan-templates",
        "",
        icons::ARROWS_CLOCKWISE,
        Intent::Job(Job::RescanTemplates),
    ));
}

/// Patterns and the Clips strip (D-181, D-206).
fn pattern_commands(cx: &Offer<'_>, project: &ProjectView, list: &mut Vec<Command>) {
    // D-191: the Clips strip, when there is one to show or hide.
    if !project.project.patterns.is_empty() {
        let shown = cx.editor.is_none_or(|status| status.clips);
        list.push(Command::text(
            if shown {
                "palette-hide-clips-strip"
            } else {
                "palette-show-clips-strip"
            },
            "",
            icons::REPEAT,
            Intent::Editor(EditorAction::ClipsStrip),
        ));
    }
    // Patterns are placed on Base only (D-183).
    if project.layer.file.is_none() {
        if cx.editor.is_some_and(|status| status.selected_hits > 0) {
            list.push(Command::text(
                "palette-make-pattern",
                "",
                icons::REPEAT,
                Intent::Editor(EditorAction::MakePattern),
            ));
        }
        list.push(Command::text(
            "palette-new-pattern",
            "",
            icons::REPEAT,
            Intent::Editor(EditorAction::NewPattern),
        ));
        // What can be done with the selected clips (D-206).
        if cx.editor.is_some_and(|status| status.selected_clips > 0) {
            list.push(Command::text(
                "palette-duplicate-clip",
                shortcuts::label(Shortcut::DuplicateClip),
                icons::COPY,
                Intent::Editor(EditorAction::DuplicateClip),
            ));
        }
    }
    if !project.project.patterns.is_empty() {
        let looping = cx.editor.is_some_and(|status| status.looping);
        list.push(Command::text(
            if looping {
                "palette-stop-pattern-loop"
            } else {
                "palette-loop-pattern"
            },
            "",
            if looping { icons::STOP } else { icons::PLAY },
            Intent::Editor(EditorAction::LoopPattern),
        ));
    }
}

/// The layout of all rack rows at once (D-185).
fn row_commands(project: &ProjectView, list: &mut Vec<Command>) {
    let groups = &project.project.groups;
    if groups.iter().any(|g| !g.folded) {
        list.push(Command::text(
            "palette-collapse-groups",
            "",
            icons::CARET_UP,
            Intent::Editor(EditorAction::FoldGroups(true)),
        ));
    }
    if groups.iter().any(|g| g.folded) {
        list.push(Command::text(
            "palette-expand-groups",
            "",
            icons::CARET_DOWN,
            Intent::Editor(EditorAction::FoldGroups(false)),
        ));
    }
    if project
        .project
        .channels
        .iter()
        .any(|c| c.row_height.is_some())
    {
        list.push(Command::text(
            "palette-reset-row-heights",
            "",
            icons::ARROWS_VERTICAL,
            Intent::Editor(EditorAction::ResetRowHeights),
        ));
    }
}

/// What to do with the selected hits, notes or clips.
fn selection_commands(cx: &Offer<'_>, list: &mut Vec<Command>) {
    list.push(Command::text(
        "palette-group-notes",
        shortcuts::label(Shortcut::GroupNotes),
        icons::PIANO_KEYS,
        Intent::Editor(EditorAction::GroupNotes),
    ));
    list.push(Command::text(
        "palette-toggle-waveform",
        shortcuts::label(Shortcut::ToggleWaveform),
        icons::WAVEFORM,
        Intent::Editor(EditorAction::Waveform),
    ));
    let (select_all, copy, cut, paste) = if cx.editor.is_some_and(|s| s.editing_notes) {
        (
            "piano-select-all",
            "piano-copy-selected",
            "piano-cut-selected",
            "piano-paste-at-playhead",
        )
    } else if cx.editor.is_some_and(|s| s.selected_clips > 0) {
        (
            "palette-select-all",
            "menu-copy-clips",
            "menu-cut-clips",
            "menu-paste-at-the-playhead",
        )
    } else {
        (
            "palette-select-all",
            "palette-copy",
            "palette-cut",
            "palette-paste",
        )
    };
    for (key, icon, act) in [
        (
            "palette-zoom-in",
            icons::MAGNIFYING_GLASS_PLUS,
            EditorAction::ZoomIn,
        ),
        (
            "palette-zoom-out",
            icons::MAGNIFYING_GLASS_MINUS,
            EditorAction::ZoomOut,
        ),
        (
            "palette-fit",
            icons::ARROWS_OUT_LINE_HORIZONTAL,
            EditorAction::Fit,
        ),
        (
            "palette-follow",
            icons::ARROW_LINE_RIGHT,
            EditorAction::Follow,
        ),
        (
            "palette-keep-playhead",
            icons::PUSH_PIN,
            EditorAction::KeepPlayhead,
        ),
        (select_all, icons::SELECTION_ALL, EditorAction::SelectAll),
        (copy, icons::COPY, EditorAction::Copy),
        (cut, icons::SCISSORS, EditorAction::Cut),
        (paste, icons::CLIPBOARD_TEXT, EditorAction::Paste),
    ] {
        list.push(Command::text(key, "", icon, Intent::Editor(act)));
    }
}

/// MIDI files, hitsounded difficulties and the drum stem.
fn import_commands(project: &ProjectView, list: &mut Vec<Command>) {
    list.push(Command::text(
        "palette-import-midi",
        "",
        icons::FILE_AUDIO,
        Intent::Job(Job::ImportMidi(None)),
    ));
    list.push(Command::text(
        "palette-import-hitsounds",
        "",
        icons::FILE_ARROW_DOWN,
        Intent::Job(Job::HitsoundImport(None)),
    ));
    if !project.links.is_empty() {
        list.push(Command::text(
            "palette-reload-midi",
            "",
            icons::ARROW_CLOCKWISE,
            Intent::Job(Job::ReloadMidi(None)),
        ));
    }
    for (index, name) in project.links.iter().enumerate() {
        list.push(Command::args(
            "palette-midi-link-settings",
            &[("name", name.as_str().into())],
            "",
            icons::FILE_AUDIO,
            Intent::Job(Job::EditMidiLink(index)),
        ));
        list.push(Command::args(
            "palette-unlink-midi",
            &[("name", name.as_str().into())],
            "",
            icons::LINK_BREAK,
            Intent::Job(Job::UnlinkMidi(index)),
        ));
    }
    list.push(Command::text(
        "palette-import-stem",
        "",
        icons::WAVEFORM,
        Intent::Job(Job::ImportStem),
    ));
    if project.project.audio.stem.is_some() {
        list.push(Command::text(
            "palette-remove-stem",
            "",
            icons::TRASH,
            Intent::Job(Job::RemoveStem),
        ));
    }
}

/// Indices of the commands matching `query`, best first. Every word must appear in the
/// label; matches at the start of the label or of a word rank higher, and ties keep the
/// list's own order so the result is predictable. A label of several lines (the
/// translated label, then the English one) scores each line on its own and keeps the
/// best, so an English search ranks the same in every language (D-153).
pub fn rank(labels: &[&str], query: &str) -> Vec<usize> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let score = |line: &str| {
        let line = line.to_lowercase();
        let mut score = 0;
        for word in &words {
            let at = line.find(word.as_str())?;
            let boundary = at == 0 || !line[..at].chars().next_back()?.is_alphanumeric();
            score += if at == 0 {
                0
            } else if boundary {
                1
            } else {
                3
            };
        }
        Some(score)
    };
    let mut scored: Vec<(usize, usize)> = labels
        .iter()
        .enumerate()
        .filter_map(|(i, label)| Some((label.split('\n').filter_map(score).min()?, i)))
        .collect();
    scored.sort_by_key(|&(score, i)| (score, i));
    scored.into_iter().map(|(_, i)| i).collect()
}

impl Palette {
    pub fn show(&mut self, ctx: &Context, cx: &Offer<'_>, reduced: bool, emit: Emit<'_>) {
        let mut list = commands(cx);
        let searched: Vec<String> = list.iter().map(Command::search_text).collect();
        let labels: Vec<&str> = searched.iter().map(String::as_str).collect();
        let matches = rank(&labels, &self.query);
        self.selected = self.selected.min(matches.len().saturating_sub(1));

        // Arrows move the selection. Take them before the text field sees them, since a
        // single-line field would otherwise use them to move its caret.
        let mut moved = false;
        let activate = ctx.input_mut(|i| {
            if !matches.is_empty() {
                if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                    self.selected = (self.selected + 1) % matches.len();
                    moved = true;
                }
                if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                    self.selected = (self.selected + matches.len() - 1) % matches.len();
                    moved = true;
                }
            }
            i.consume_key(Modifiers::NONE, Key::Enter)
        });

        let id = Id::new("command-palette");
        let width = (ctx.content_rect().width() - t::PAGE_MARGIN * 2.0).min(t::MODAL_WIDTH);
        let max_list =
            (ctx.content_rect().height() - t::SECTION * 4.0 - 80.0).clamp(120.0, MAX_LIST_HEIGHT);
        let mut chosen = activate
            .then(|| matches.get(self.selected).copied())
            .flatten();
        let modal = egui::Modal::new(id)
            .area(
                egui::Modal::default_area(id)
                    .anchor(Align2::CENTER_TOP, vec2(0.0, t::SECTION * 3.0))
                    // Give the scroll area room to grow up to `max_list` before shrinking
                    // to fit short results; a 0-height default collapses it to 2 rows.
                    .default_size(vec2(width, max_list + 80.0)),
            )
            .frame(t::overlay())
            .backdrop_color(t::SCRIM)
            .show(ctx, |ui| {
                ui.set_width(width);
                let before = self.query.clone();
                let field = ui.add(
                    TextEdit::singleline(&mut self.query)
                        .hint_text(i18n::t("palette-search-hint"))
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Body),
                );
                field.request_focus();
                if self.query != before {
                    self.selected = 0;
                }
                ui.add_space(t::GAP);
                if matches.is_empty() {
                    ui.label(t::muted(i18n::t("palette-no-match")));
                }
                ScrollArea::vertical()
                    .max_height(max_list)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (row, &index) in matches.iter().enumerate() {
                            let command = &list[index];
                            let selected = row == self.selected;
                            let button = Button::new((
                                t::icon(command.icon).color(t::MUTED),
                                RichText::new(&command.label).color(t::TEXT),
                            ))
                            .selected(selected)
                            .right_text(t::meta(command.shortcut, t::DIM))
                            .min_size(vec2(ui.available_width(), t::CONTROL_HEIGHT));
                            let response = ui.add(button);
                            if selected && moved {
                                response.scroll_to_me(None);
                            }
                            if response.clicked() {
                                chosen = Some(index);
                            }
                        }
                    });
            });
        let _ = reduced; // The palette appears instantly, so there is no motion to reduce.
        if modal.should_close() {
            emit(Intent::DismissDialog);
        } else if let Some(index) = chosen {
            emit(Intent::DismissDialog);
            emit(list.swap_remove(index).intent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_must_match_and_prefixes_rank_first() {
        let labels = [
            "Save project",
            "Go to start",
            "Show project warnings",
            "Open project",
        ];
        assert_eq!(
            rank(&labels, "pro"),
            vec![0, 2, 3],
            "word starts outrank the rest"
        );
        assert_eq!(rank(&labels, "open pro"), vec![3]);
        assert_eq!(rank(&labels, "SAVE"), vec![0]);
        assert!(rank(&labels, "zzz").is_empty());
        assert_eq!(
            rank(&labels, "  "),
            vec![0, 1, 2, 3],
            "an empty query lists everything"
        );
    }

    #[test]
    fn label_start_beats_word_start_beats_mid_word() {
        let labels = ["Re-open project", "Open project", "Reopen project"];
        assert_eq!(rank(&labels, "open"), vec![1, 0, 2]);
    }

    #[test]
    fn without_a_project_only_start_and_dialog_commands_show() {
        let cx = Offer {
            project: None,
            ready: true,
            exporting: false,
            playing: false,
            separating: false,
            larger: Some(1.1),
            smaller: None,
            levels: hs_session::Levels::default(),
            templates: &[],
            editor: None,
        };
        let labels: Vec<_> = commands(&cx).into_iter().map(|c| c.label).collect();
        assert!(labels.contains(&"New project from mapset".to_owned()));
        assert!(
            !labels
                .iter()
                .any(|l| l.contains("Save") || l.contains("export"))
        );
    }

    /// D-150, D-153: every language has a command in its own name, and an English
    /// search finds it.
    #[test]
    fn language_commands_use_native_names_and_match_english_searches() {
        let cx = Offer {
            project: None,
            ready: true,
            exporting: false,
            playing: false,
            separating: false,
            larger: None,
            smaller: None,
            levels: hs_session::Levels::default(),
            templates: &[],
            editor: None,
        };
        let list = commands(&cx);
        let tagged = |tag: Option<&str>| {
            list.iter()
                .position(
                    |c| matches!(&c.intent, Intent::Job(Job::Language(t)) if t.as_deref() == tag),
                )
                .unwrap_or_else(|| panic!("no command for {tag:?}"))
        };
        let japanese = tagged(Some("ja"));
        assert_eq!(list[japanese].label, "Language: 日本語");
        // Following Windows names the Windows language, which may itself be Japanese,
        // so it is left out to keep the test the same on every machine.
        let system = tagged(None);
        let searched: Vec<String> = list.iter().map(Command::search_text).collect();
        let labels: Vec<&str> = searched.iter().map(String::as_str).collect();
        let found = |query: &str| -> Vec<usize> {
            rank(&labels, query)
                .into_iter()
                .filter(|&i| i != system)
                .collect()
        };
        assert_eq!(found("japanese"), vec![japanese]);
        assert_eq!(found("日本"), vec![japanese]);
        // Every language plus following Windows.
        assert_eq!(rank(&labels, "language").len(), Locale::ALL.len() + 1);
    }

    /// D-153: in another language, every ordinary command still answers to its English
    /// name, while the translated name finds it too.
    #[test]
    fn english_searches_find_translated_app_and_editor_commands() {
        let cx = Offer {
            project: None,
            ready: true,
            exporting: false,
            playing: false,
            separating: false,
            larger: Some(1.1),
            smaller: None,
            levels: hs_session::Levels::default(),
            templates: &[],
            editor: None,
        };
        // A synthetic catalog, so the test doesn't depend on the shipped translations.
        let source = "palette-open-project = Ouvrir un projet\n\
                      palette-app-settings = Réglages de l'appli\n\
                      palette-scale-larger = Agrandir l'interface ({ $scale })\n";
        let list = i18n::with_test_catalog(Locale::Es, source, || commands(&cx));
        let searched: Vec<String> = list.iter().map(Command::search_text).collect();
        let labels: Vec<&str> = searched.iter().map(String::as_str).collect();
        let find = |intent: fn(&Intent) -> bool| list.iter().position(|c| intent(&c.intent));
        let open = find(|i| matches!(i, Intent::Job(Job::Open))).unwrap();
        let settings = find(|i| matches!(i, Intent::Show(Dialog::Settings))).unwrap();
        let larger = find(|i| matches!(i, Intent::Job(Job::UiScale(Some(_))))).unwrap();
        assert_eq!(list[open].label, "Ouvrir un projet");
        assert_eq!(list[open].english.as_deref(), Some("Open project"));
        assert_eq!(rank(&labels, "open project"), vec![open]);
        assert_eq!(rank(&labels, "ouvrir"), vec![open]);
        assert_eq!(rank(&labels, "app settings"), vec![settings]);
        assert_eq!(rank(&labels, "réglages"), vec![settings]);
        assert!(list[larger].label.starts_with("Agrandir"));
        assert_eq!(rank(&labels, "interface scale larger"), vec![larger]);
        // An untranslated message reads in English and keeps no second line.
        let skin = find(|i| matches!(i, Intent::Job(Job::ChooseSkin))).unwrap();
        assert_eq!(list[skin].label, "Choose skin folder");
        assert!(list[skin].english.is_none());
        // Back in English, nothing carries a second line.
        assert!(
            commands(&cx).iter().all(|c| {
                c.english.is_none() || matches!(c.intent, Intent::Job(Job::Language(_)))
            })
        );
    }

    /// D-153: tools and panels have translated names inside a translated message, and
    /// still answer to their English names.
    #[test]
    fn english_searches_find_translated_tools_and_panels() {
        let source = "palette-tool = Herramienta: { $tool }\n\
                      palette-toggle-panel = Mostrar u ocultar: { $panel }\n\
                      tool-draw = Dibujar\n\
                      panel-mixer = Mezclador\n";
        let list = i18n::with_test_catalog(Locale::Es, source, tool_and_panel_commands);
        let searched: Vec<String> = list.iter().map(Command::search_text).collect();
        let labels: Vec<&str> = searched.iter().map(String::as_str).collect();
        let find = |act: EditorAction| {
            list.iter()
                .position(|c| matches!(c.intent, Intent::Editor(a) if a == act))
                .unwrap()
        };
        let draw = find(EditorAction::Tool(Tool::Draw));
        let mixer = find(EditorAction::Toggle(Panel::Mixer));
        assert_eq!(list[draw].label, "Herramienta: Dibujar");
        assert_eq!(list[draw].english.as_deref(), Some("Tool: Draw"));
        assert_eq!(rank(&labels, "draw"), vec![draw]);
        assert_eq!(rank(&labels, "dibujar"), vec![draw]);
        assert_eq!(list[mixer].label, "Mostrar u ocultar: Mezclador");
        assert_eq!(rank(&labels, "mixer"), vec![mixer]);
        // A tool whose name isn't translated still reads in English.
        let paint = find(EditorAction::Tool(Tool::Paint));
        assert_eq!(list[paint].label, "Herramienta: Paint");
        assert_eq!(rank(&labels, "paint"), vec![paint]);
    }

    /// D-153: the English line of a translated label ranks a start-of-label match as
    /// high as the translated line would.
    #[test]
    fn english_lines_rank_like_the_label_itself() {
        // Listed first, but "open" only starts a word here, not the label.
        let labels = ["Recent: open project", "Ouvrir le projet\nOpen project"];
        assert_eq!(rank(&labels, "open"), vec![1, 0]);
        assert_eq!(rank(&labels, "open project"), vec![1, 0]);
        assert_eq!(rank(&labels, "projet"), vec![1]);
        // Every word must match within one line.
        assert!(rank(&labels, "ouvrir open").is_empty());
    }

    #[test]
    fn a_running_job_leaves_only_dialogs() {
        let cx = Offer {
            project: None,
            ready: false,
            exporting: false,
            playing: false,
            separating: false,
            larger: Some(1.1),
            smaller: None,
            levels: hs_session::Levels::default(),
            templates: &[],
            editor: None,
        };
        let list = commands(&cx);
        assert!(list.iter().all(|c| matches!(c.intent, Intent::Show(_))));
        assert!(!list.is_empty());
    }

    fn run(keys: &[(Key, Modifiers)], text: &str) -> Vec<String> {
        use egui_kittest::Harness;
        let mut installed = false;
        let mut state = (Palette::default(), Vec::<String>::new());
        let mut harness = Harness::builder()
            .with_size(vec2(920.0, 560.0))
            .build_state(
                move |ctx, (palette, got): &mut (Palette, Vec<String>)| {
                    if !installed {
                        t::install(ctx);
                        installed = true;
                        return;
                    }
                    let offer = Offer {
                        project: None,
                        ready: true,
                        exporting: false,
                        playing: false,
                        separating: false,
                        larger: Some(1.1),
                        smaller: None,
                        levels: hs_session::Levels::default(),
                        templates: &[],
                        editor: None,
                    };
                    let mut intents = Vec::new();
                    palette.show(ctx, &offer, true, &mut |intent| intents.push(intent));
                    for intent in intents {
                        got.push(match intent {
                            Intent::DismissDialog => "dismiss".to_owned(),
                            Intent::Show(Dialog::Settings) => "settings".to_owned(),
                            Intent::Show(Dialog::Help) => "help".to_owned(),
                            Intent::Job(Job::Create) => "create".to_owned(),
                            Intent::Job(Job::Open) => "open".to_owned(),
                            _ => "other".to_owned(),
                        });
                    }
                },
                std::mem::take(&mut state),
            );
        harness.run_steps(2);
        if !text.is_empty() {
            harness.event(egui::Event::Text(text.to_owned()));
            harness.step();
        }
        for &(key, modifiers) in keys {
            harness.event_modifiers(
                egui::Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: true,
                    repeat: false,
                    modifiers,
                },
                modifiers,
            );
            harness.step();
        }
        harness.state().1.clone()
    }

    #[test]
    fn typing_then_enter_runs_the_best_match() {
        assert_eq!(
            run(&[(Key::Enter, Modifiers::NONE)], "sett"),
            ["dismiss", "settings"]
        );
    }

    #[test]
    fn arrows_move_the_selection_and_wrap() {
        // Empty query lists: New, Open, ... so one Down then Enter runs "Open project".
        assert_eq!(
            run(
                &[
                    (Key::ArrowDown, Modifiers::NONE),
                    (Key::Enter, Modifiers::NONE)
                ],
                ""
            ),
            ["dismiss", "open"]
        );
        // Up from the first row wraps to the last command (About), which is a dialog.
        assert_eq!(
            run(
                &[
                    (Key::ArrowUp, Modifiers::NONE),
                    (Key::Enter, Modifiers::NONE)
                ],
                ""
            ),
            ["dismiss", "other"]
        );
    }

    #[test]
    fn enter_with_no_match_does_nothing() {
        assert!(run(&[(Key::Enter, Modifiers::NONE)], "zzzzzz").is_empty());
    }

    #[test]
    fn many_matches_expand_past_two_rows() {
        use egui_kittest::Harness;
        let mut installed = false;
        let mut harness = Harness::builder()
            .with_size(vec2(920.0, 560.0))
            .build_state(
                move |ctx, palette: &mut Palette| {
                    if !installed {
                        t::install(ctx);
                        installed = true;
                        return;
                    }
                    let offer = Offer {
                        project: None,
                        ready: true,
                        exporting: false,
                        playing: false,
                        separating: false,
                        larger: Some(1.1),
                        smaller: None,
                        levels: hs_session::Levels::default(),
                        templates: &[],
                        editor: None,
                    };
                    palette.show(ctx, &offer, true, &mut |_| {});
                },
                Palette::default(),
            );
        harness.run_steps(4);
        let area = harness
            .ctx
            .memory(|m| m.area_rect(Id::new("command-palette")))
            .expect("palette modal rect");
        assert!(
            area.height() > 220.0,
            "palette should expand for a full list, got {} pt",
            area.height()
        );
    }
}
