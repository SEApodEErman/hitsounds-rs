//! The workspace: toolbar, layer strip, timeline with its channel rack, and the docked
//! browser, channel settings, difficulty review, mixer (D-61) and piano roll (D-97).

mod browser;
mod channel_rack;
mod clips;
mod difficulty_tabs;
mod hitsound_import_tab;
mod inspector;
mod midi_import_tab;
mod mixer;
mod panels;
pub(crate) mod piano_roll;
pub(crate) mod preset_picker;
pub(crate) mod render_data;
pub(crate) mod ruler;
pub(crate) mod template_menu;
mod timeline;
mod timeline_rows;
mod toolbar;

#[cfg(test)]
mod tests;

use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    worker::{Job, ProjectView, Snapshot},
};
use eframe::egui::{self, Align, Context, Frame, Layout, Ui};
use egui_phosphor::regular as icons;
use hs_core::{ChannelId, EdgeKind};
use hs_session::Clock;
pub use inspector::Tab;
pub use mixer::flush_listening;
pub use panels::Panel;
pub use timeline::Tool;
use timeline::{Timeline, seek};
use toolbar::{JumpEdit, ToolbarFit};

/// Things menus, shortcuts and the command palette can ask of the workspace. They only
/// change view state or build the same edits the pointer gestures do (D-48).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EditorAction {
    Tool(Tool),
    Snap(u32),
    ZoomIn,
    ZoomOut,
    Fit,
    Follow,
    /// Keep the playhead in place while playing, or turn the page (D-122).
    KeepPlayhead,
    /// Show or hide the song waveform (D-92).
    Waveform,
    /// Show or hide the Clips strip (D-191).
    ClipsStrip,
    SelectAll,
    Deselect,
    DeleteSelection,
    Copy,
    Cut,
    Paste,
    PlaceAtPlayhead,
    Rename(ChannelId),
    Toggle(Panel),
    Show(Panel),
    /// Open the piano roll on an instrument channel at a time (keysounds.md §12.4).
    OpenPiano(ChannelId, hs_core::Ms),
    /// Go to a channel's next hit whose sample set is merged (D-134).
    NextMerge(ChannelId),
    /// Group the selected notes into moments (keysounds.md §12.5).
    GroupNotes,
    /// Seek to the song's start, and show it (D-207).
    GoToStart,
    /// Seek to the next editor bookmark after the playhead (D-159).
    NextBookmark,
    /// Seek to the last editor bookmark before the playhead (D-159).
    PreviousBookmark,
    /// Step the playhead by snaps, negative back, as the wheel does (D-174).
    StepSnap(i32),
    /// Show a channel's level curve on the Volume lane, or the hit volume again (D-179).
    EditLevel(Option<ChannelId>),
    /// Turn the selected hits into a pattern with a clip where they are (D-181, D-183).
    MakePattern,
    /// A new empty pattern with a clip at the playhead, opened in the editor (D-183).
    NewPattern,
    /// Copies of the selected clips right after them (D-206).
    DuplicateClip,
    /// Loop the active pattern in preview, or stop the loop playing (D-206).
    LoopPattern,
    /// Collapse (`true`) or expand every channel group (D-177, D-185).
    FoldGroups(bool),
    /// Put every row back to the default height (D-176, D-184).
    ResetRowHeights,
    /// Open the preset picker on the SoundFont at this place in App settings' list
    /// (D-116).
    PickPreset(usize, preset_picker::PresetFor),
}

/// A read-only summary of the workspace for the menus and the status bar.
#[derive(Clone, Copy)]
pub struct Status {
    pub tool: Tool,
    pub divisor: u32,
    pub follow: bool,
    pub keep_playhead: bool,
    pub waveform: bool,
    /// The Clips strip isn't hidden (D-191).
    pub clips: bool,
    pub browser: bool,
    pub inspector: Option<Tab>,
    pub mixer: bool,
    pub piano: bool,
    /// Edit commands currently target the piano roll (keysounds.md §12.5).
    pub editing_notes: bool,
    /// Patterns always use timeline hits (D-183).
    pub selected_hits: usize,
    /// Clips selected on the Clips strip (D-206).
    pub selected_clips: usize,
    /// A pattern loops in preview (D-206).
    pub looping: bool,
    /// Notes selected in the piano roll.
    pub notes: usize,
    /// Hits or notes available to paste on the active surface (D-88).
    pub copied: usize,
    pub channel: Option<ChannelId>,
}

impl Status {
    pub fn selected(&self) -> usize {
        if self.editing_notes {
            self.notes
        } else if self.selected_clips > 0 {
            self.selected_clips
        } else {
            self.selected_hits
        }
    }

    pub fn open(&self, panel: Panel) -> bool {
        match panel {
            Panel::Browser => self.browser,
            Panel::Channel => self.inspector == Some(Tab::Channel),
            Panel::Review => self.inspector == Some(Tab::Review),
            Panel::Mixer => self.mixer,
            Panel::Piano => self.piano,
        }
    }
}

/// Files dropped on the window from another app, such as Explorer (D-124), and where.
pub struct OsDrop {
    pub pos: egui::Pos2,
    pub files: Vec<std::path::PathBuf>,
}

pub struct Editor {
    pub timeline: Timeline,
    /// Where files from another app are being dragged over the window (D-124).
    pub os_drag: Option<egui::Pos2>,
    /// Files from another app dropped this frame (D-124).
    pub os_drop: Option<OsDrop>,
    pub piano: piano_roll::PianoRoll,
    inspector: inspector::Inspector,
    browser: browser::Browser,
    pub browser_open: bool,
    pub inspector_open: bool,
    pub mixer_open: bool,
    pub piano_open: bool,
    difficulty: bool,
    /// The SoundFont preset picker, while it's open (D-116).
    presets: Option<preset_picker::PresetPicker>,
    /// The toolbar timecode while a time is being typed into it (D-159).
    jump: Option<JumpEdit>,
    /// How many words the toolbar has room for (D-63, localization.md §15.3).
    words: ToolbarFit,
}

impl Editor {
    pub fn new(storage: Option<&dyn eframe::Storage>) -> Self {
        let flag = |key, default| {
            storage
                .and_then(|s| s.get_string(key))
                .and_then(|s| s.parse().ok())
                .unwrap_or(default)
        };
        Self {
            os_drag: None,
            os_drop: None,
            timeline: {
                let mut timeline = Timeline::default();
                timeline.options.show_wave = flag("waveform-shown", true);
                timeline.options.show_clips = flag("clips-shown", true);
                timeline.options.keep_playhead = flag("keep-playhead", true);
                timeline
            },
            inspector: inspector::Inspector::default(),
            browser: browser::Browser::with_sections_closed(
                flag("library-recent-closed", false),
                flag("library-favourites-closed", false),
            ),
            browser_open: flag("library-open", true),
            inspector_open: flag("inspector-open", true),
            mixer_open: flag("mixer-open", false),
            piano_open: flag("piano-open", false),
            piano: piano_roll::PianoRoll::default(),
            difficulty: false,
            presets: None,
            jump: None,
            words: ToolbarFit::default(),
        }
    }

    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        storage.set_string("library-open", self.browser_open.to_string());
        storage.set_string("inspector-open", self.inspector_open.to_string());
        storage.set_string("mixer-open", self.mixer_open.to_string());
        storage.set_string("piano-open", self.piano_open.to_string());
        storage.set_string(
            "waveform-shown",
            self.timeline.options.show_wave.to_string(),
        );
        storage.set_string("clips-shown", self.timeline.options.show_clips.to_string());
        storage.set_string(
            "keep-playhead",
            self.timeline.options.keep_playhead.to_string(),
        );
        // D-198: Recent and Favourites stay as they were left.
        let (recent, favourites) = self.browser.sections_closed();
        storage.set_string("library-recent-closed", recent.to_string());
        storage.set_string("library-favourites-closed", favourites.to_string());
    }

    /// Files copied in Explorer and pasted with Ctrl+V (D-124) go into a Browser folder
    /// when the pointer is over the Browser's library. Its other tabs take no files.
    pub fn paste_files(
        &mut self,
        files: Vec<std::path::PathBuf>,
        pointer: Option<egui::Pos2>,
        roots: &[std::path::PathBuf],
        emit: Emit<'_>,
    ) {
        if !self.browser_open || !pointer.is_some_and(|at| self.browser.contains(at)) {
            return;
        }
        match self.browser.paste_target(roots) {
            Some(folder) => emit(Intent::Job(Job::AddToLibrary { folder, files })),
            None if roots.is_empty() => {
                emit(Intent::Notice(i18n::t("editor-paste-needs-folder")));
            }
            None => emit(Intent::Notice(i18n::t("editor-paste-pick-folder"))),
        }
    }

    /// The Browser has the keyboard: Left and Right are its own, not the playhead's
    /// (D-198, D-174).
    pub fn browser_has_focus(&self) -> bool {
        self.browser_open && self.browser.has_focus()
    }

    /// Selects a file just copied into the library (D-124).
    pub fn show_library_file(&mut self, path: std::path::PathBuf) {
        self.browser_open = true;
        self.browser.tab = browser::BrowserTab::Samples;
        self.browser.show_file(path);
    }

    /// Shows a hitsound template that was just saved, with its name ready to be typed over
    /// (D-216).
    pub fn show_template(&mut self, dir: std::path::PathBuf, name: &str) {
        self.browser_open = true;
        self.browser.show_template(dir, name);
    }

    /// Goes on showing a renamed hitsound template, whose folder moved with it (D-216).
    pub fn template_renamed(&mut self, old: &std::path::Path, new: std::path::PathBuf) {
        self.browser.template_renamed(old, new);
    }

    /// Whether an editor modal (such as the SoundFont preset picker) is open.
    pub fn has_modal(&self) -> bool {
        self.presets.is_some()
    }

    /// Whether any inline text field (timecode jump, channel/group/pattern/template
    /// rename) is open, so Esc cancels it before editor shortcuts run.
    pub fn is_renaming(&self) -> bool {
        self.jump.is_some() || self.timeline.rack.is_renaming() || self.browser.is_renaming()
    }

    pub fn new_project(&mut self) {
        let (tool, options) = (self.timeline.tool, self.timeline.options.for_new_project());
        self.timeline = Timeline::default();
        self.timeline.tool = tool;
        self.timeline.options = options;
        self.inspector = inspector::Inspector::default();
        self.piano = piano_roll::PianoRoll::default();
        self.presets = None;
        self.jump = None;
        self.difficulty = false;
    }

    /// The pattern looping in preview and its beat, from the session each frame
    /// (D-206).
    pub fn set_pattern_loop(&mut self, looping: Option<(hs_core::PatternId, f64)>) {
        self.timeline.clips.looping = looping;
    }

    /// Whether a pattern loops in preview, so Space stops it (D-206).
    pub fn pattern_looping(&self) -> bool {
        self.timeline.clips.looping.is_some()
    }

    /// A new view arrived: drop selections of things that are gone.
    pub fn adopt(&mut self, view: &ProjectView) {
        self.timeline.adopt(view);
        self.piano.adopt(view);
    }

    /// The piano roll gets first refusal on the shared shortcuts (keysounds.md §12.5).
    pub fn keys(&mut self, ctx: &Context, view: &ProjectView, clock: &Clock, emit: Emit<'_>) {
        // egui drops a TextEdit's focus on Esc before this runs; let the inline rename
        // box see Esc first rather than stealing it to deselect hits.
        if self.is_renaming() {
            return;
        }
        if self.browser_open
            && self.browser.has_template_confirm()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.browser.cancel_template_confirm();
            return;
        }
        if self.piano_open {
            self.piano.keys(ctx, view, clock, &self.timeline, emit);
        }
        self.timeline.keys(ctx, view, clock, emit);
    }

    pub fn layer_changed(&mut self, difficulty: bool) {
        self.timeline.reset_layer();
        self.piano.reset();
        self.difficulty = difficulty;
        self.inspector.tab = if difficulty {
            Tab::Review
        } else {
            Tab::Channel
        };
    }

    pub fn select_channel(&mut self, id: ChannelId) {
        self.timeline.channel = Some(id);
        // The Volume lane shows the selected channel's curve only while it is the one
        // opened: another channel goes back to the hit volume (D-179).
        if self.timeline.level.is_some_and(|level| level != id) {
            self.timeline.show_level(None);
        }
        // While reviewing a difficulty, placing hits must not flip the panel away.
        if !self.difficulty {
            self.inspector.tab = Tab::Channel;
        }
    }

    /// Selects a channel picked away from its row (the mixer, the command palette) and
    /// brings the row into view, opening its folded group (D-177).
    pub fn pick_channel(&mut self, view: &ProjectView, id: ChannelId, emit: Emit<'_>) {
        self.select_channel(id);
        self.timeline.reveal(view, id, false, emit);
        if self.note_target(view).is_some() {
            self.piano.request_focus();
        } else if self.timeline.instrument(view).is_none() {
            self.timeline.editing_notes = false;
        }
    }

    pub fn show_difficulty(&mut self) {
        self.inspector.tab = Tab::Review;
    }

    /// Selects what an import added (D-101).
    pub fn select_hits(&mut self, hits: Vec<render_data::Hit>) {
        self.timeline.editing_notes = false;
        self.timeline.selection = hits.into_iter().collect();
    }

    /// Opens the preset picker on a SoundFont (D-116), as after adding one.
    pub fn pick_preset(&mut self, path: std::path::PathBuf, target: preset_picker::PresetFor) {
        self.presets = Some(preset_picker::PresetPicker::new(path, target));
    }

    /// A MIDI import started: its tab opens in the right dock (keysounds.md §12.9).
    pub fn show_import(&mut self) {
        self.inspector_open = true;
        self.inspector.tab = Tab::Midi;
    }

    /// A hitsound import started: its tab opens in the right dock (hitsound-import.md
    /// hitsound-import.md §13.5).
    pub fn show_hs_import(&mut self) {
        self.inspector_open = true;
        self.inspector.tab = Tab::Hitsounds;
    }

    /// The hitsound import was done or cancelled, so its tab is gone.
    pub fn hs_import_closed(&mut self) {
        if self.inspector.tab == Tab::Hitsounds {
            self.inspector.tab = if self.difficulty {
                Tab::Review
            } else {
                Tab::Channel
            };
        }
    }

    /// The import was done or cancelled, so its tab is gone.
    pub fn import_closed(&mut self) {
        if self.inspector.tab == Tab::Midi {
            self.inspector.tab = if self.difficulty {
                Tab::Review
            } else {
                Tab::Channel
            };
        }
    }

    fn note_target<'a>(&self, view: &'a ProjectView) -> Option<&'a hs_core::Channel> {
        self.timeline
            .instrument(view)
            .filter(|_| self.piano_open && self.timeline.editing_notes)
    }

    pub fn status(&self, view: &ProjectView) -> Status {
        let editing_notes = self.note_target(view).is_some();
        Status {
            tool: self.timeline.tool,
            divisor: self.timeline.divisor,
            follow: self.timeline.options.follow,
            keep_playhead: self.timeline.options.keep_playhead,
            waveform: self.timeline.options.show_wave,
            clips: self.timeline.options.show_clips,
            browser: self.browser_open,
            inspector: self.inspector_open.then_some(self.inspector.tab),
            mixer: self.mixer_open,
            piano: self.piano_open,
            editing_notes,
            selected_hits: self.timeline.selection.len(),
            selected_clips: self.timeline.clips.selection.len(),
            looping: self.timeline.clips.looping.is_some(),
            notes: self.piano.selection.len(),
            copied: match (editing_notes, view.layer.file.is_some()) {
                // D-206: clips copied on the strip used last paste as clips.
                (false, _) if self.timeline.clips.owns_paste() => {
                    self.timeline.clips.clipboard_len()
                }
                (false, _) => self.timeline.clipboard_len(),
                (true, false) => self.piano.clipboard_len(),
                // A difficulty only allows removing moments (keysounds.md §12.13).
                (true, true) => 0,
            },
            channel: self.timeline.channel,
        }
    }

    pub fn act(
        &mut self,
        act: EditorAction,
        view: &ProjectView,
        clock: &Clock,
        now: f64,
        reduced: bool,
        emit: Emit<'_>,
    ) {
        let piano_channel = self.note_target(view);
        if let Some(channel) = piano_channel {
            self.piano.switch_channel(channel.id);
        }
        // D-206: while a clip is edited in place, lane edits become pattern steps.
        let in_place = self.timeline.clips.in_place;
        let guarded = &mut |intent| clips::guard(view, in_place, intent, emit);
        let emit: Emit<'_> = guarded;
        match act {
            EditorAction::Tool(tool) => self.timeline.tool = tool,
            EditorAction::GoToStart => {
                seek(emit, 0.0);
                self.timeline.show_start();
            }
            // D-159: the song's editor bookmarks, wrapping round at its ends.
            EditorAction::NextBookmark => {
                self.timeline
                    .step_bookmark(view, clock.position_ms, false, emit);
            }
            EditorAction::PreviousBookmark => {
                self.timeline
                    .step_bookmark(view, clock.position_ms, true, emit);
            }
            EditorAction::StepSnap(steps) => self.timeline.step_snap(view, clock, now, steps, emit),
            EditorAction::Snap(divisor) => self.timeline.divisor = divisor,
            EditorAction::ZoomIn => self.timeline.zoom_center(view, 1.34, now, reduced),
            EditorAction::ZoomOut => self.timeline.zoom_center(view, 0.75, now, reduced),
            EditorAction::Fit => self.timeline.fit(view, now, reduced),
            EditorAction::Follow => self.timeline.options.follow = !self.timeline.options.follow,
            EditorAction::KeepPlayhead => {
                self.timeline.options.keep_playhead = !self.timeline.options.keep_playhead
            }
            EditorAction::Waveform => {
                self.timeline.options.show_wave = !self.timeline.options.show_wave
            }
            EditorAction::ClipsStrip => {
                self.timeline.options.show_clips = !self.timeline.options.show_clips
            }
            EditorAction::SelectAll => match piano_channel {
                Some(ch) => self.piano.select_all(view, ch),
                None => self.timeline.select_all(view),
            },
            EditorAction::Deselect => {
                self.piano.selection.clear();
                self.timeline.clips.deselect();
                self.timeline.reset_layer();
            }
            EditorAction::DeleteSelection => match piano_channel {
                Some(ch) => self.piano.delete_selection(view, ch, emit),
                None if self.timeline.clips.has_selection() => {
                    self.timeline.clips.delete_selected(emit)
                }
                None => self.timeline.delete_selection(view, emit),
            },
            // D-206: clips when the Clips strip owns the selection.
            EditorAction::Copy => match piano_channel {
                Some(ch) => self.piano.copy_selection(ch),
                None => self.timeline.copy_any(view),
            },
            EditorAction::Cut => match piano_channel {
                Some(ch) => self.piano.cut_selection(view, ch, emit),
                None => self.timeline.cut_any(view, emit),
            },
            EditorAction::Paste => match piano_channel {
                Some(ch) => self.piano.paste(view, ch, clock, &self.timeline, emit),
                None => self.timeline.paste_any(view, clock, emit),
            },
            EditorAction::PlaceAtPlayhead => match piano_channel {
                Some(ch) => self
                    .piano
                    .place_at_playhead(view, ch, clock, &self.timeline, emit),
                None => self.timeline.place_at_playhead(view, clock, emit),
            },
            EditorAction::EditLevel(channel) => {
                if let Some(id) = channel {
                    self.select_channel(id);
                }
                self.timeline.show_level(channel);
            }
            EditorAction::MakePattern => {
                let selected: Vec<render_data::Hit> =
                    self.timeline.selection.iter().copied().collect();
                match clips::from_selection(view, &selected) {
                    Some(change) => {
                        timeline::edit(emit, change);
                        self.timeline.selection.clear();
                        // The new pattern is what the strip's clicks place next (D-206).
                        self.timeline.clips.active = Some(view.project.next_pattern_id.max(1));
                        // The new clip must be seen (D-191).
                        self.timeline.options.show_clips = true;
                    }
                    None => emit(Intent::Notice(i18n::t("notice-pattern-needs-hits"))),
                }
            }
            EditorAction::NewPattern => match clips::new_pattern(view, clock.position_ms) {
                Some((change, id)) => {
                    timeline::edit(emit, change);
                    self.timeline.clips.opening = Some(id);
                    // The new pattern is what the strip's clicks place next (D-206).
                    self.timeline.clips.active = Some(id);
                    self.timeline.options.show_clips = true;
                }
                None => emit(Intent::Notice(i18n::t("notice-pattern-needs-base"))),
            },
            EditorAction::DuplicateClip => self.timeline.clips.duplicate(view, emit),
            EditorAction::LoopPattern => {
                match (self.timeline.clips.looping, self.timeline.clips.active) {
                    (Some(_), _) => emit(Intent::Job(Job::StopPatternLoop)),
                    (None, Some(id)) => {
                        emit(Intent::Job(Job::StartPatternLoop(id, clock.position_ms)))
                    }
                    (None, None) => emit(Intent::Notice(i18n::t("notice-pick-a-pattern"))),
                }
            }
            EditorAction::FoldGroups(folded) => {
                let edits: Vec<hs_core::Edit> = view
                    .project
                    .groups
                    .iter()
                    .filter(|g| g.folded != folded)
                    .map(|g| hs_core::Edit::FoldGroup { id: g.id, folded })
                    .collect();
                if !edits.is_empty() {
                    timeline::edit(emit, hs_core::Edit::Batch { edits });
                }
            }
            EditorAction::ResetRowHeights => {
                let edits: Vec<hs_core::Edit> = view
                    .project
                    .channels
                    .iter()
                    .filter(|c| c.row_height.is_some())
                    .map(|c| hs_core::Edit::SetRowHeight {
                        id: c.id,
                        height: None,
                    })
                    .collect();
                if !edits.is_empty() {
                    timeline::edit(emit, hs_core::Edit::Batch { edits });
                }
            }
            EditorAction::Rename(id) => {
                if let Some(channel) = view.project.channel(id) {
                    self.timeline.channel = Some(id);
                    self.timeline.rack.start_rename(channel);
                }
            }
            EditorAction::Toggle(panel) => {
                let open = self.panel_open(panel);
                self.set_panel(panel, !open);
            }
            EditorAction::Show(panel) => self.set_panel(panel, true),
            EditorAction::PickPreset(font, target) => {
                if let Some((path, _)) = self.timeline.rack.soundfonts.get(font) {
                    self.presets = Some(preset_picker::PresetPicker::new(path.clone(), target));
                }
            }
            EditorAction::OpenPiano(channel, time) => {
                self.timeline.channel = Some(channel);
                emit(Intent::SelectChannel(channel));
                self.piano.reveal(channel, time);
                self.set_panel(Panel::Piano, true);
            }
            EditorAction::NextMerge(channel) => {
                self.timeline
                    .next_merge(view, clock.position_ms, channel, emit);
            }
            EditorAction::GroupNotes => {
                if let Some(channel) = self.timeline.instrument(view) {
                    self.piano.group(view, channel, emit);
                }
            }
        }
    }

    fn panel_open(&self, panel: Panel) -> bool {
        match panel {
            Panel::Browser => self.browser_open,
            Panel::Mixer => self.mixer_open,
            Panel::Piano => self.piano_open,
            Panel::Channel => self.inspector_open && self.inspector.tab == Tab::Channel,
            Panel::Review => self.inspector_open && self.inspector.tab == Tab::Review,
        }
    }

    fn set_panel(&mut self, panel: Panel, open: bool) {
        match panel {
            Panel::Browser => self.browser_open = open,
            Panel::Mixer => self.mixer_open = open,
            Panel::Piano => {
                self.piano_open = open;
                self.timeline.editing_notes = open;
                if open {
                    self.piano.request_focus();
                }
            }
            Panel::Channel | Panel::Review => {
                self.inspector_open = open;
                if open {
                    self.inspector.tab = if panel == Panel::Channel {
                        Tab::Channel
                    } else {
                        Tab::Review
                    };
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)] // Frame inputs are passed flat, as in the other views.
    pub fn show(
        &mut self,
        ctx: &Context,
        state: &Snapshot,
        view: &ProjectView,
        clock: &Clock,
        ready: bool,
        reduced: bool,
        separating: bool,
        emit: Emit<'_>,
    ) {
        let width = ctx.content_rect().width();
        self.timeline.all_muted = state.settings.levels.hits_muted;
        self.timeline.options.plain_click_adds = state.settings.plain_click_adds_volume();
        self.timeline.options.lock_playhead = state.settings.locks_overview_playhead();
        self.timeline.stem.model_ready = state.model_ready;
        self.timeline.stem.runtime_ready = state.runtime_ready;
        self.timeline.stem.separating = separating;
        // The piano roll draws before the timeline, with the same view.
        self.timeline.advance(ctx, view, clock, reduced);
        if !self.piano_open {
            self.timeline.editing_notes = false;
        }
        // D-124: the Browser takes a drop on one of its folders, the rack one on a row.
        let mut os_drop = self.os_drop.take();
        self.browser.drag = self.os_drag.filter(|_| self.browser_open);
        self.browser.drop = if self.browser_open {
            os_drop.take()
        } else {
            None
        };
        self.timeline.rack.drag = self.os_drag;
        self.toolbar(ctx, view, clock, ready, emit);
        difficulty_tabs::layer_strip(ctx, view, ready, emit);

        let frame = || Frame::new().fill(t::SURFACE).inner_margin(t::SPACE);
        let mut close_mixer = false;
        let mixer = egui::TopBottomPanel::bottom("mixer-pane")
            .resizable(false)
            .exact_height(t::MIXER_HEIGHT)
            .frame(Frame::new().fill(t::CHROME).inner_margin(t::GAP));
        let mut draw_mixer = |ui: &mut Ui| {
            close_mixer = dock_heading(ui, &Panel::Mixer.label(), |_| {});
            mixer::show(
                ui,
                view,
                &state.settings.levels,
                self.timeline.channel,
                clock,
                ready,
                emit,
            );
        };
        if reduced {
            if self.mixer_open {
                mixer.show(ctx, &mut draw_mixer);
            }
        } else {
            mixer.show_animated(ctx, self.mixer_open, &mut draw_mixer);
        }
        if close_mixer {
            self.mixer_open = false;
        }

        // Leave the rack and a strip of timeline visible however narrow the window is.
        // A transient tiny viewport can put the 30% cap below EDITOR_PANEL_MIN.
        // Let the minimum shrink too, so neither calculation nor panel range can panic.
        let max = ((width - t::RAIL_WIDTH - 280.0) / 2.0)
            .max(t::EDITOR_PANEL_MIN)
            .min(width * 0.3);
        let min = t::EDITOR_PANEL_MIN.min(max);
        let show_panel = |panel: egui::SidePanel, open, show: &mut dyn FnMut(&mut Ui)| {
            if reduced {
                if open {
                    panel.show(ctx, show);
                }
            } else {
                panel.show_animated(ctx, open, show);
            }
        };
        let mut close_browser = false;
        show_panel(
            egui::SidePanel::left("library-pane")
                .default_width(t::LIBRARY_WIDTH.min(max))
                .width_range(min..=max)
                .frame(frame()),
            self.browser_open,
            &mut |ui| {
                close_browser =
                    self.browser
                        .dock(ui, state, view, &mut self.timeline, clock, ready, emit);
            },
        );
        if close_browser {
            self.browser_open = false;
        }
        self.timeline.rack.drop = self.browser.drop.take().or(os_drop);
        let names = state.settings.midi_maps.iter().map(|m| &m.name);
        if !names.clone().eq(self.inspector.midi_maps.iter()) {
            self.inspector.midi_maps = names.cloned().collect();
        }
        let mut close_inspector = false;
        show_panel(
            egui::SidePanel::right("inspector-pane")
                .default_width(t::INSPECTOR_WIDTH.min(max))
                .width_range(t::INSPECTOR_WIDTH.min(max)..=max.max(t::INSPECTOR_WIDTH))
                .frame(frame()),
            self.inspector_open,
            &mut |ui| {
                close_inspector = self.inspector.show(
                    ui,
                    view,
                    &state.soundfonts,
                    &mut self.timeline,
                    clock,
                    ready,
                    emit,
                );
            },
        );
        if close_inspector {
            self.inspector_open = false;
        }

        if !std::sync::Arc::ptr_eq(&self.timeline.rack.soundfonts, &state.soundfonts) {
            self.timeline.rack.soundfonts = state.soundfonts.clone();
        }
        self.timeline.rack.library = state.library.clone();
        self.timeline.rack.templates = state.templates.clone();
        // D-106 (8): the piano roll's own panel goes after the side panels, so it spans
        // the timeline's column and its time axis lines up with the timeline's.
        let mut close_piano = false;
        let height = ctx.content_rect().height();
        let piano = egui::TopBottomPanel::bottom("piano-roll")
            .resizable(true)
            .default_height(piano_roll::DEFAULT_HEIGHT)
            .height_range(160.0..=(height * 0.6).max(200.0))
            .frame(Frame::new().fill(t::BASE));
        let mut draw_piano = |ui: &mut Ui| {
            close_piano =
                self.piano
                    .show(ui, &mut self.timeline, view, clock, ready, reduced, emit);
        };
        if reduced {
            if self.piano_open {
                piano.show(ctx, &mut draw_piano);
            }
        } else {
            piano.show_animated(ctx, self.piano_open, &mut draw_piano);
        }
        if close_piano {
            self.set_panel(Panel::Piano, false);
        }
        egui::CentralPanel::default()
            .frame(Frame::new().fill(t::BASE))
            .show(ctx, |ui| {
                self.timeline.show(ui, view, clock, ready, reduced, emit);
            });
        if self.timeline.rack.drop.take().is_some() {
            emit(Intent::Notice(i18n::t("editor-drop-where")));
        }
        self.show_preset_picker(ctx, state, view, emit);
    }

    /// The SoundFont preset picker, while it is open (D-116).
    fn show_preset_picker(
        &mut self,
        ctx: &Context,
        state: &Snapshot,
        view: &ProjectView,
        emit: Emit<'_>,
    ) {
        if let Some(picker) = &mut self.presets {
            let (title, current, suggested) = match picker.target {
                preset_picker::PresetFor::Channel(Some(id)) => {
                    let channel = view.project.channel(id);
                    let current = channel.and_then(|c| match &c.instrument {
                        Some(hs_core::InstrumentSource::SoundFont(sf))
                            if sf.path == picker.path =>
                        {
                            Some((sf.bank, sf.preset))
                        }
                        _ => None,
                    });
                    (
                        match channel {
                            Some(c) => i18n::tf(
                                "presets-for-channel",
                                &[("channel", c.name.as_str().into())],
                            ),
                            None => i18n::t("presets-for-this-channel"),
                        },
                        current,
                        None,
                    )
                }
                preset_picker::PresetFor::Channel(None) => {
                    (i18n::t("presets-for-new-channel"), None, None)
                }
                preset_picker::PresetFor::Import(source) => (
                    i18n::t("presets-for-midi-track"),
                    None,
                    match source {
                        hs_core::midi::SourceKey::Instrument { bank, program, .. } => {
                            Some((bank, program))
                        }
                        hs_core::midi::SourceKey::Drum { .. } => None,
                    },
                ),
            };
            if picker.show(ctx, &state.soundfonts, &title, current, suggested, emit) {
                self.presets = None;
            }
        }
    }

    /// The piano roll's waiting key, for the app to send once a frame's jobs are under
    /// way and it is still free (see [`piano_roll::PianoRoll::take_audition`]).
    pub fn take_audition(&mut self) -> Option<Job> {
        self.piano.take_audition()
    }
}

/// The title row of a dock: its name, any extra buttons, and the close button.
fn dock_heading(ui: &mut Ui, title: &str, extra: impl FnOnce(&mut Ui)) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        ui.label(t::display(title, t::TITLE_SIZE));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            close = t::icon_button(ui, icons::X, &i18n::t("editor-hide-panel")).clicked();
            extra(ui);
        });
    });
    ui.add_space(2.0);
    close
}

pub fn edge_name(kind: EdgeKind) -> String {
    i18n::t(match kind {
        EdgeKind::Circle => "edge-circle",
        EdgeKind::SliderHead => "edge-slider-head",
        EdgeKind::SliderRepeat => "edge-slider-repeat",
        EdgeKind::SliderTail => "edge-slider-end",
        EdgeKind::SpinnerEnd => "edge-spinner-end",
    })
}
