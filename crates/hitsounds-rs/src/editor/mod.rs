//! The workspace: toolbar, layer strip, timeline with its channel rack, and the docked
//! browser, channel settings, difficulty review, mixer (D-61) and piano roll (D-97).

mod browser;
mod channel_rack;
mod clips;
mod hitsound_import_tab;
mod inspector;
mod midi_import_tab;
mod mixer;
pub(crate) mod piano_roll;
pub(crate) mod preset_picker;
pub(crate) mod render_data;
pub(crate) mod ruler;
mod timeline;
mod timeline_rows;

#[cfg(test)]
mod tests;

use crate::{
    app::Intent,
    i18n,
    shortcuts::{self, Shortcut},
    theme as t,
    views::Emit,
    widgets::{self, Hint, Segment},
    worker::{Job, ProjectView, Snapshot},
};
use eframe::egui::{
    self, Align, Button, Context, Frame, Label, Layout, Margin, RichText, ScrollArea, StrokeKind,
    Ui, vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{ChannelId, EdgeKind};
use hs_session::{Clock, Transport};
pub use inspector::Tab;
pub use mixer::flush_listening;
pub use timeline::Tool;
use timeline::{Timeline, seek};

/// The dockable parts of the workspace, each with an FL-style function key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Browser,
    Channel,
    Review,
    Mixer,
    Piano,
}

impl Panel {
    pub const ALL: [Self; 5] = [
        Self::Browser,
        Self::Channel,
        Self::Review,
        Self::Mixer,
        Self::Piano,
    ];

    /// The Fluent key of the panel's name (D-151).
    fn label_key(self) -> &'static str {
        match self {
            Self::Browser => "panel-browser",
            Self::Channel => "panel-channel",
            Self::Review => "panel-review",
            Self::Mixer => "panel-mixer",
            Self::Piano => "panel-piano",
        }
    }

    /// The panel's name in the active language (D-151).
    pub fn label(self) -> String {
        i18n::t(self.label_key())
    }

    /// The panel's name in English, so an English palette search finds it (D-153).
    pub fn label_en(self) -> String {
        i18n::t_en(self.label_key())
    }

    /// The Fluent key of the panel's toolbar name (D-151).
    fn short_key(self) -> &'static str {
        match self {
            Self::Browser => "panel-short-browser",
            Self::Channel => "panel-short-channel",
            Self::Review => "panel-short-review",
            Self::Mixer => "panel-short-mixer",
            Self::Piano => "panel-short-piano",
        }
    }

    pub fn short(self) -> String {
        i18n::t(self.short_key())
    }

    /// The shortcut that shows or hides it (D-61 defaults, rebindable by D-92).
    pub fn action(self) -> Shortcut {
        match self {
            Self::Channel => Shortcut::PanelChannel,
            Self::Review => Shortcut::PanelReview,
            Self::Browser => Shortcut::PanelBrowser,
            Self::Mixer => Shortcut::PanelMixer,
            Self::Piano => Shortcut::PanelPiano,
        }
    }

    pub fn shortcut(self) -> &'static str {
        shortcuts::label(self.action())
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Browser => icons::FOLDERS,
            Self::Channel => icons::SLIDERS_HORIZONTAL,
            Self::Review => icons::LIST_CHECKS,
            Self::Mixer => icons::FADERS,
            Self::Piano => icons::PIANO_KEYS,
        }
    }

    fn summary(self) -> String {
        i18n::t(match self {
            Self::Browser => "panel-summary-browser",
            Self::Channel => "panel-summary-channel",
            Self::Review => "panel-summary-review",
            Self::Mixer => "panel-summary-mixer",
            Self::Piano => "panel-summary-piano",
        })
    }
}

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

/// How much of the toolbar is spelled out, fewest words first. Each step adds words to
/// the one before it: the Export label, then the Speed and Snap captions, then the
/// tool names, then the panel names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Words {
    /// Icons only, packed a little tighter, so the toolbar fits the smallest window
    /// (D-63).
    Bare,
    Export,
    Captions,
    Tools,
    Panels,
}

impl Words {
    const ALL: [Self; 5] = [
        Self::Bare,
        Self::Export,
        Self::Captions,
        Self::Tools,
        Self::Panels,
    ];
}

/// The toolbar's measured fit (localization.md §15.3). Words fold by the room they need
/// in the language in use rather than at fixed window widths, since a translation can
/// run 40 % longer than English. The width each step took when last drawn is kept, so
/// a step is only guessed (from its text) until it has been seen once.
struct ToolbarFit {
    locale: i18n::Locale,
    words: Words,
    /// The width the toolbar's contents took at each step, once drawn.
    seen: [Option<f32>; 5],
}

impl Default for ToolbarFit {
    fn default() -> Self {
        Self {
            locale: i18n::current_locale(),
            words: Words::Bare,
            seen: [None; 5],
        }
    }
}

impl ToolbarFit {
    /// Records that the toolbar took `used` of its `room` with the current words, and
    /// picks the most words that fit. Returns true when that changed, so the frame can
    /// be drawn again before anyone sees the overflow.
    fn settle(&mut self, ui: &Ui, used: f32, room: f32) -> bool {
        self.seen[self.words as usize] = Some(used);
        // The extra width each step's words take over Bare, from their text.
        let text = |key: &str| {
            widgets::text_width(ui, &i18n::t(key), egui::FontId::proportional(t::BODY_SIZE))
        };
        let gap = ui.spacing().icon_spacing;
        let mut extra = [0.0; 5];
        let mut total = 0.0;
        for words in Words::ALL {
            total += match words {
                Words::Bare => 0.0,
                // Bare packs its 16 gaps 2 px tighter.
                Words::Export => text("editor-export") + gap + 32.0,
                Words::Captions => text("editor-speed") + text("editor-snap") + 2.0 * 6.0,
                // A labelled segment is also padded 8 px a side instead of 6.
                Words::Tools => Tool::ALL
                    .into_iter()
                    .map(|tool| text(tool.label_key()) + gap + 4.0)
                    .sum(),
                // So is a labelled `tool_button`.
                Words::Panels => Panel::ALL
                    .into_iter()
                    .map(|panel| text(panel.short_key()) + gap + 4.0)
                    .sum(),
            };
            extra[words as usize] = total;
        }
        let base = used - extra[self.words as usize];
        let best = Words::ALL
            .into_iter()
            .rev()
            .find(|&words| {
                let needs = self.seen[words as usize].unwrap_or(base + extra[words as usize]);
                needs <= room
            })
            .unwrap_or(Words::Bare);
        let changed = best != self.words;
        self.words = best;
        changed
    }
}

/// The jump box a click on the toolbar timecode opens (D-159).
struct JumpEdit {
    text: String,
    /// The box has yet to be given the keyboard focus.
    focus: bool,
    /// The width of the timecode it replaced. The box must take exactly this: any wider
    /// and [`ToolbarFit`] folds the panel names, and remembers that they didn't fit.
    width: f32,
}

/// The inner margin either side of the toolbar timecode.
const TIMECODE_MARGIN: f32 = 10.0;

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
                timeline.show_wave = flag("waveform-shown", true);
                timeline.show_clips = flag("clips-shown", true);
                timeline.keep_playhead = flag("keep-playhead", true);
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
        storage.set_string("waveform-shown", self.timeline.show_wave.to_string());
        storage.set_string("clips-shown", self.timeline.show_clips.to_string());
        storage.set_string("keep-playhead", self.timeline.keep_playhead.to_string());
        // D-198: Recent and Favourites stay as they were left.
        let (recent, favourites) = self.browser.sections_closed();
        storage.set_string("library-recent-closed", recent.to_string());
        storage.set_string("library-favourites-closed", favourites.to_string());
    }

    /// Files copied in Explorer and pasted with Ctrl+V (D-124) go into a Browser folder
    /// when the pointer is over the Browser.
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

    /// Selects a file just copied into the library (D-124).
    /// The Browser has the keyboard: Left and Right are its own, not the playhead's
    /// (D-198, D-174).
    pub fn browser_has_focus(&self) -> bool {
        self.browser_open && self.browser.has_focus()
    }

    pub fn show_library_file(&mut self, path: std::path::PathBuf) {
        self.browser_open = true;
        self.browser.show_file(path);
    }

    /// Whether an editor modal (such as the SoundFont preset picker) is open.
    pub fn has_modal(&self) -> bool {
        self.presets.is_some()
    }

    pub fn new_project(&mut self) {
        let (tool, show_wave, show_clips, keep_playhead) = (
            self.timeline.tool,
            self.timeline.show_wave,
            self.timeline.show_clips,
            self.timeline.keep_playhead,
        );
        self.timeline = Timeline::default();
        self.timeline.tool = tool;
        self.timeline.show_wave = show_wave;
        self.timeline.show_clips = show_clips;
        self.timeline.keep_playhead = keep_playhead;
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
            follow: self.timeline.follow,
            keep_playhead: self.timeline.keep_playhead,
            waveform: self.timeline.show_wave,
            clips: self.timeline.show_clips,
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
            EditorAction::Follow => self.timeline.follow = !self.timeline.follow,
            EditorAction::KeepPlayhead => {
                self.timeline.keep_playhead = !self.timeline.keep_playhead
            }
            EditorAction::Waveform => self.timeline.show_wave = !self.timeline.show_wave,
            EditorAction::ClipsStrip => self.timeline.show_clips = !self.timeline.show_clips,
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
                        self.timeline.show_clips = true;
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
                    self.timeline.show_clips = true;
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
        self.timeline.plain_click_adds = state.settings.plain_click_adds_volume();
        self.timeline.lock_playhead = state.settings.locks_overview_playhead();
        self.timeline.model_ready = state.model_ready;
        self.timeline.runtime_ready = state.runtime_ready;
        self.timeline.separating = separating;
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
        layer_strip(ctx, view, ready, emit);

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
            &mut |ui| close_browser = self.browser_panel(ui, state, view, clock, ready, emit),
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

    /// The Browser and its heading. Returns whether it was closed.
    fn browser_panel(
        &mut self,
        ui: &mut Ui,
        state: &Snapshot,
        view: &ProjectView,
        clock: &Clock,
        ready: bool,
        emit: Emit<'_>,
    ) -> bool {
        let mut collapse = false;
        let close = dock_heading(ui, &Panel::Browser.label(), |ui| {
            // D-195: a rescan runs off the job worker, so it is always there.
            if t::icon_button(ui, icons::ARROWS_CLOCKWISE, &i18n::t("editor-rescan")).clicked() {
                emit(Intent::RescanLibrary(None));
            }
            if t::icon_button(
                ui,
                icons::ARROWS_IN_LINE_VERTICAL,
                &i18n::t("browser-collapse-all"),
            )
            .clicked()
            {
                collapse = true;
            }
            ui.add_enabled_ui(ready, |ui| {
                if t::icon_button(ui, icons::FOLDER_PLUS, &i18n::t("editor-add-folder")).clicked() {
                    emit(Intent::Job(Job::AddLibrary));
                }
            });
        });
        if collapse {
            self.browser.collapse_all();
        }
        // The Browser lists samples or patterns, by its tab (D-206).
        match self.browser.tabs(ui) {
            browser::BrowserTab::Samples => {
                let target = self
                    .timeline
                    .channel
                    .and_then(|id| view.project.channel(id));
                self.browser.show(ui, state, target, ready, emit);
            }
            browser::BrowserTab::Patterns => {
                self.browser.patterns(
                    ui,
                    view,
                    &mut self.timeline.clips,
                    clock.position_ms,
                    ready,
                    emit,
                );
            }
        }
        close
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

    /// Transport, time, speed, snap, tools, history, panel switches and Export.
    fn toolbar(
        &mut self,
        ctx: &Context,
        view: &ProjectView,
        clock: &Clock,
        ready: bool,
        emit: Emit<'_>,
    ) {
        // A language switch changes every width the fit has seen.
        if self.words.locale != i18n::current_locale() {
            self.words = ToolbarFit {
                words: self.words.words,
                ..ToolbarFit::default()
            };
        }
        let words = self.words.words;
        let (export_label, captions, tool_labels, panel_labels) = (
            words >= Words::Export,
            words >= Words::Captions,
            words >= Words::Tools,
            words >= Words::Panels,
        );
        let spacing = if words == Words::Bare { 4.0 } else { 6.0 };
        let status = self.status(view);
        egui::TopBottomPanel::top("toolbar")
            .exact_height(t::TOOLBAR_HEIGHT)
            .frame(
                Frame::new()
                    .fill(t::SURFACE)
                    .inner_margin(Margin::symmetric(t::SPACE as i8, 0)),
            )
            .show(ctx, |ui| {
                let bar = ui.max_rect();
                ui.painter().hline(
                    bar.expand2(vec2(t::SPACE, 0.0)).x_range(),
                    bar.bottom() - t::HAIRLINE,
                    t::stroke(t::EDGE),
                );
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = spacing;
                    transport(
                        ui,
                        view,
                        clock,
                        ready,
                        (&mut self.jump, &mut self.timeline),
                        emit,
                    );
                    widgets::divider(ui);

                    if captions {
                        ui.label(t::muted(i18n::t("editor-speed")));
                    }
                    let rate = if clock.rate > 0.0 { clock.rate } else { 1.0 };
                    let speed = egui::ComboBox::from_id_salt("playback-speed")
                        .selected_text(t::meta(format!("{rate:.2}×"), t::TEXT))
                        .width(64.0)
                        .show_ui(ui, |ui| {
                            for value in [0.25_f64, 0.5, 0.75, 1.0] {
                                if ui
                                    .selectable_label(
                                        (rate - value).abs() < 0.001,
                                        format!("{value:.2}×"),
                                    )
                                    .clicked()
                                    && ready
                                {
                                    emit(Intent::Transport(Transport::Rate { rate: value }));
                                }
                            }
                        })
                        .response;
                    widgets::describe(speed, &i18n::t("editor-speed-hint"), "");

                    if captions {
                        ui.label(t::muted(i18n::t("editor-snap")));
                    }
                    let snap = egui::ComboBox::from_id_salt("snap-divisor")
                        .selected_text(t::meta(format!("1/{}", self.timeline.divisor), t::TEXT))
                        .width(56.0)
                        .show_ui(ui, |ui| {
                            for choice in ruler::DIVISORS {
                                ui.selectable_value(
                                    &mut self.timeline.divisor,
                                    choice,
                                    format!("1/{choice}"),
                                );
                            }
                        })
                        .response;
                    widgets::describe(
                        snap,
                        &i18n::t("editor-snap-hint"),
                        &shortcuts::t("key-ctrl-wheel"),
                    );
                    widgets::divider(ui);

                    let words: Vec<_> = Tool::ALL
                        .into_iter()
                        .map(|tool| (tool.label(), tool.summary()))
                        .collect();
                    let tools: Vec<_> = Tool::ALL
                        .into_iter()
                        .zip(&words)
                        .map(|(tool, (label, hint))| Segment {
                            value: tool,
                            icon: tool_icon(tool),
                            label,
                            hint,
                            shortcut: tool.shortcut(),
                            enabled: true,
                        })
                        .collect();
                    if let Some(tool) =
                        widgets::segmented(ui, self.timeline.tool, &tools, tool_labels)
                    {
                        self.timeline.tool = tool;
                    }
                    widgets::divider(ui);

                    for (redo, enabled, glyph, label, shortcut) in [
                        (
                            false,
                            view.can_undo,
                            icons::ARROW_U_UP_LEFT,
                            i18n::t("editor-undo"),
                            shortcuts::label(Shortcut::Undo),
                        ),
                        (
                            true,
                            view.can_redo,
                            icons::ARROW_U_UP_RIGHT,
                            i18n::t("editor-redo"),
                            shortcuts::label(Shortcut::Redo),
                        ),
                    ] {
                        let response = ui
                            .add_enabled_ui(ready && enabled, |ui| {
                                widgets::tool_button(ui, glyph, &label, false, None)
                            })
                            .inner;
                        if widgets::describe(response, &label, shortcut).clicked() {
                            emit(Intent::Job(Job::History { redo }));
                        }
                    }
                    let left_end = ui.min_rect().right();

                    let right = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = i18n::t("editor-export");
                        let export = ui
                            .add_enabled_ui(ready, |ui| {
                                let icon = t::icon(icons::EXPORT);
                                if export_label {
                                    t::primary(ui, (icon, label.as_str()))
                                } else {
                                    t::primary(ui, icon)
                                }
                            })
                            .inner;
                        export.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, ready, &label)
                        });
                        if widgets::describe(
                            export,
                            &i18n::t("editor-export-hint"),
                            shortcuts::label(Shortcut::Export),
                        )
                        .clicked()
                        {
                            emit(Intent::OpenExport);
                        }
                        widgets::divider(ui);
                        for panel in Panel::ALL.into_iter().rev() {
                            let response = widgets::tool_button(
                                ui,
                                panel.icon(),
                                &panel.short(),
                                panel_labels,
                                Some(status.open(panel)),
                            );
                            if widgets::describe(response, &panel.summary(), panel.shortcut())
                                .clicked()
                            {
                                emit(Intent::Editor(EditorAction::Toggle(panel)));
                            }
                        }
                        ui.min_rect().left()
                    });
                    // Both groups and a gap between them, against the bar's width.
                    let used = (left_end - bar.left()) + (bar.right() - right.inner) + t::SPACE;
                    if self.words.settle(ui, used, bar.width()) {
                        ui.ctx().request_discard("toolbar words changed");
                    }
                });
            });
    }
}

fn tool_icon(tool: Tool) -> &'static str {
    match tool {
        Tool::Select => icons::SELECTION,
        Tool::Draw => icons::PENCIL_SIMPLE,
        Tool::Paint => icons::PAINT_BRUSH,
        Tool::Delete => icons::ERASER,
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

fn transport(
    ui: &mut Ui,
    view: &ProjectView,
    clock: &Clock,
    ready: bool,
    (jump, timeline): (&mut Option<JumpEdit>, &mut Timeline),
    emit: Emit<'_>,
) {
    ui.add_enabled_ui(ready && clock.length_ms > 0.0, |ui| {
        let (icon, label) = if clock.playing {
            (icons::PAUSE, i18n::t("editor-pause"))
        } else {
            (icons::PLAY, i18n::t("editor-play"))
        };
        let play = ui
            .scope(|ui| {
                ui.spacing_mut().button_padding = vec2(9.0, 6.0);
                t::primary(ui, t::icon(icon).size(18.0))
            })
            .inner;
        play.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &label)
        });
        if widgets::describe(play, &label, shortcuts::label(Shortcut::PlayPause)).clicked() {
            emit(Intent::TogglePlayback);
        }
        let stop = widgets::tool_button(ui, icons::STOP, &i18n::t("editor-stop"), false, None);
        if widgets::describe(
            stop,
            &i18n::t("editor-stop-hint"),
            shortcuts::label(Shortcut::GoToStart),
        )
        .clicked()
        {
            if clock.playing {
                emit(Intent::TogglePlayback);
            }
            emit(Intent::Editor(EditorAction::GoToStart));
        }
    });
    let (bar, beat) = view.layer.grid.bar_beat(clock.position_ms);
    let display = Frame::new()
        .fill(t::INSET)
        .stroke(t::stroke(t::EDGE))
        .corner_radius(t::CONTROL_RADIUS)
        .inner_margin(Margin::symmetric(TIMECODE_MARGIN as i8, 1))
        .show(ui, |ui| {
            let content = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if let Some(edit) = jump.as_mut() {
                    jump_box(ui, view, clock, edit, timeline, emit)
                } else {
                    ui.add(
                        Label::new(t::mono_time(ruler::timecode(clock.position_ms)))
                            .selectable(false),
                    );
                    ui.add(
                        Label::new(t::meta(format!("{bar:03}:{beat}"), t::MUTED)).selectable(false),
                    );
                    false
                }
            });
            (content.inner, content.response.rect.width())
        });
    let (done, width) = display.inner;
    // D-159: a click opens the box, and Enter, Escape or leaving it closes it.
    if done {
        *jump = None;
    }
    let display = display.response;
    if jump.is_none() {
        let click = ui.interact(display.rect, ui.id().with("timecode"), egui::Sense::click());
        click.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ready, i18n::t("editor-jump"))
        });
        let click = if ready {
            click.on_hover_cursor(egui::CursorIcon::Text)
        } else {
            click
        };
        if ready && click.clicked() {
            *jump = Some(JumpEdit {
                text: String::new(),
                focus: true,
                width,
            });
        }
    }
    if display.contains_pointer() {
        let hint = Hint::new(i18n::t("editor-timecode-hint"))
            .key(i18n::t("key-wheel"), i18n::t("editor-timecode-wheel"));
        widgets::hint(
            ui.ctx(),
            if ready {
                hint.key(i18n::t("key-click"), i18n::t("editor-timecode-click"))
            } else {
                hint
            },
        );
    }
}

/// The text box in the toolbar's timecode (D-159). Returns true once it is done: a time
/// was entered and sought to, or Escape or leaving the box cancelled it.
fn jump_box(
    ui: &mut Ui,
    view: &ProjectView,
    clock: &Clock,
    edit: &mut JumpEdit,
    timeline: &mut Timeline,
    emit: Emit<'_>,
) -> bool {
    let response = ui.add(
        egui::TextEdit::singleline(&mut edit.text)
            .id(egui::Id::new("timecode-jump"))
            .font(egui::FontId::monospace(t::TIME_SIZE))
            .hint_text(t::meta(i18n::t("editor-jump-placeholder"), t::DIM))
            .desired_width(edit.width)
            .margin(Margin::ZERO)
            .frame(false),
    );
    let just_opened = edit.focus;
    if just_opened {
        edit.focus = false;
        response.request_focus();
        return false;
    }
    let (enter, escape) = ui.input(|input| {
        (
            input.key_pressed(egui::Key::Enter),
            input.key_pressed(egui::Key::Escape),
        )
    });
    if escape || (response.lost_focus() && !enter) {
        return true;
    }
    if enter {
        match ruler::parse_jump_target(&edit.text, &view.layer.grid) {
            Some(ms) => {
                let ms = ms.clamp(0.0, clock.length_ms.max(0.0));
                timeline.jump(view, ms.round() as hs_core::Ms);
                seek(emit, ms);
                return true;
            }
            None => {
                // Keep the box so the typo can be fixed.
                emit(Intent::Notice(i18n::t("editor-jump-invalid")));
                response.request_focus();
            }
        }
    }
    false
}

/// Which layer edits go to: the base (all difficulties) or one difficulty (D-50).
fn layer_strip(ctx: &Context, view: &ProjectView, ready: bool, emit: Emit<'_>) {
    let diff = view
        .layer
        .file
        .as_deref()
        .and_then(|file| view.project.diff(file));
    let fill = if diff.is_some() {
        t::CHROME.lerp_to_gamma(t::DIFFICULTY, 0.07)
    } else {
        t::CHROME
    };
    egui::TopBottomPanel::top("layer-bar")
        .exact_height(t::LAYER_BAR_HEIGHT)
        .frame(
            Frame::new()
                .fill(fill)
                .inner_margin(Margin::symmetric(t::SPACE as i8, 0)),
        )
        .show(ctx, |ui| {
            let bar = ui.max_rect();
            ui.painter().hline(
                bar.expand2(vec2(t::SPACE, 0.0)).x_range(),
                bar.bottom() - t::HAIRLINE,
                t::stroke(t::EDGE),
            );
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = t::SMALL;
                ui.label(t::muted(i18n::t("editor-editing")));
                ui.add_space(t::SMALL);
                let tabs = (ui.available_width() * 0.6).max(200.0);
                ui.allocate_ui_with_layout(
                    vec2(tabs, t::LAYER_BAR_HEIGHT),
                    Layout::left_to_right(Align::Center),
                    |ui| layer_tabs(ui, view, ready, emit),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(diff) = diff {
                        let issues = view.layer.issues.len();
                        if issues > 0 {
                            for (glyph, label, shortcut, backwards) in [
                                (
                                    icons::CARET_DOWN,
                                    i18n::t("editor-next-issue"),
                                    shortcuts::label(Shortcut::NextIssue),
                                    false,
                                ),
                                (
                                    icons::CARET_UP,
                                    i18n::t("editor-previous-issue"),
                                    shortcuts::label(Shortcut::PreviousIssue),
                                    true,
                                ),
                            ] {
                                let response = ui
                                    .add_enabled_ui(ready, |ui| {
                                        widgets::tool_button(ui, glyph, &label, false, None)
                                    })
                                    .inner;
                                if widgets::describe(response, &label, shortcut).clicked() {
                                    emit(Intent::StepIssue { backwards });
                                }
                            }
                            widgets::tag(
                                ui,
                                i18n::tf("editor-to-review", &[("count", issues.into())]),
                                t::EMPTY_HIT,
                            );
                        } else {
                            widgets::tag(ui, i18n::t("editor-nothing-to-review"), t::MATCHED);
                        }
                        ui.add(
                            Label::new(
                                RichText::new(i18n::tf(
                                    "editor-changes-apply-to",
                                    &[("difficulty", diff.label.as_str().into())],
                                ))
                                .color(t::DIFFICULTY),
                            )
                            .truncate(),
                        );
                    } else {
                        ui.add(
                            Label::new(t::muted(i18n::t("editor-base-plays-everywhere")))
                                .truncate(),
                        );
                    }
                });
            });
        });
}

fn layer_tabs(ui: &mut Ui, view: &ProjectView, ready: bool, emit: Emit<'_>) {
    ScrollArea::horizontal()
        .id_salt("layer-tabs")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let base = view.layer.file.is_none();
                let response = layer_tab(ui, &i18n::t("editor-base"), None, base, t::ACCENT, ready);
                if widgets::describe(response, &i18n::t("editor-base-hint"), "").clicked() && !base
                {
                    emit(Intent::Job(Job::SelectLayer(None)));
                }
                for diff in &view.project.diffs {
                    let exists = view.available_diffs.contains(&diff.file);
                    let active = view.layer.file.as_ref() == Some(&diff.file);
                    let (badge, note) = if !exists {
                        (
                            Some((icons::WARNING.to_owned(), t::WARNING, true)),
                            "editor-diff-missing",
                        )
                    } else if !diff.enabled {
                        (None, "editor-diff-left-out")
                    } else {
                        match view.layer.badges.get(&diff.file).copied() {
                            Some(0) => (
                                Some((icons::CHECK.to_owned(), t::MATCHED, true)),
                                "editor-diff-nothing-left",
                            ),
                            Some(count) => (
                                Some((count.to_string(), t::EMPTY_HIT, false)),
                                "editor-diff-still-to-review",
                            ),
                            None => (None, "editor-diff-not-checked"),
                        }
                    };
                    let colour = if !diff.enabled || !exists {
                        t::DIM
                    } else {
                        t::DIFFICULTY
                    };
                    let response = layer_tab(ui, &diff.label, badge, active, colour, ready);
                    if response.contains_pointer() {
                        widgets::hint(
                            ui.ctx(),
                            Hint::new(i18n::tf(
                                note,
                                &[("difficulty", diff.label.as_str().into())],
                            ))
                            .key(i18n::t("key-click"), i18n::t("editor-diff-click")),
                        );
                    }
                    if response.on_hover_text(&diff.file).clicked() && !active {
                        emit(Intent::Job(Job::SelectLayer(Some(diff.file.clone()))));
                    }
                }
            });
        });
}

/// One layer tab: its name and, for a difficulty, a badge with its open issues.
fn layer_tab(
    ui: &mut Ui,
    title: &str,
    badge: Option<(String, egui::Color32, bool)>,
    active: bool,
    colour: egui::Color32,
    ready: bool,
) -> egui::Response {
    let text = RichText::new(title).color(if active { colour } else { t::MUTED });
    let button = match &badge {
        Some((label, tint, true)) => Button::selectable(
            active,
            (text, t::icon(label.as_str()).size(12.0).color(*tint)),
        ),
        Some((label, tint, false)) => {
            Button::selectable(active, (text, t::meta(label.as_str(), *tint)))
        }
        None => Button::selectable(active, text),
    };
    let fill = if active {
        colour.gamma_multiply(0.16)
    } else {
        egui::Color32::TRANSPARENT
    };
    let response = ui.add_enabled(
        ready,
        button
            .fill(fill)
            .frame_when_inactive(active)
            .min_size(vec2(0.0, t::CONTROL_HEIGHT)),
    );
    if active {
        let rect = response.rect;
        ui.painter().rect_stroke(
            rect,
            t::CONTROL_RADIUS,
            t::stroke(colour.gamma_multiply(0.6)),
            StrokeKind::Inside,
        );
    }
    response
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
