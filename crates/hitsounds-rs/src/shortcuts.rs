//! Rebindable keyboard shortcuts (D-92).
//!
//! Every shortcut the app reacts to is a [`Shortcut`] with default bindings. The user's
//! changes are stored in `settings.json` as `keybinds` (action id to binding text, an
//! empty list meaning unbound) and installed with [`install`]. Menus, the palette,
//! tooltips and the gesture sheet read their labels from [`label`], so they always show
//! the key that works.
//!
//! A few keys stay fixed: Esc (cancel and close), Ctrl+C / Ctrl+X / Ctrl+V (egui-winit
//! turns them into clipboard events, never key presses), `?` for the gesture sheet, and
//! the About encore.

use crate::i18n;
use eframe::egui::{Event, InputState, Key, Modifiers};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashSet},
    sync::Mutex,
};

/// Every rebindable command. The id strings are stored in `settings.json`: never rename one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Shortcut {
    PlayPause,
    GoToStart,
    ToggleMonitor,
    PreviousBookmark,
    NextBookmark,
    SeekBack,
    SeekForward,
    SeekBackFar,
    SeekForwardFar,
    ToolSelect,
    ToolDraw,
    ToolPaint,
    ToolDelete,
    PlaceHit,
    SelectAll,
    DeleteSelection,
    /// Copies of the selected clips right after them (D-206).
    DuplicateClip,
    Undo,
    Redo,
    NextIssue,
    PreviousIssue,
    PanelChannel,
    PanelReview,
    PanelBrowser,
    PanelMixer,
    PanelPiano,
    ToggleWaveform,
    GroupNotes,
    NoteUp,
    NoteDown,
    OctaveUp,
    OctaveDown,
    NewProject,
    OpenProject,
    Save,
    CloseProject,
    Export,
    Palette,
    Settings,
    Help,
    ScaleUp,
    ScaleDown,
    ScaleReset,
}

impl Shortcut {
    /// In the order App settings lists them.
    pub const ALL: [Self; 43] = [
        Self::PlayPause,
        Self::GoToStart,
        Self::ToggleMonitor,
        Self::PreviousBookmark,
        Self::NextBookmark,
        Self::SeekBack,
        Self::SeekForward,
        Self::SeekBackFar,
        Self::SeekForwardFar,
        Self::ToolSelect,
        Self::ToolDraw,
        Self::ToolPaint,
        Self::ToolDelete,
        Self::PlaceHit,
        Self::SelectAll,
        Self::DeleteSelection,
        Self::DuplicateClip,
        Self::Undo,
        Self::Redo,
        Self::NextIssue,
        Self::PreviousIssue,
        Self::GroupNotes,
        Self::NoteUp,
        Self::NoteDown,
        Self::OctaveUp,
        Self::OctaveDown,
        Self::PanelChannel,
        Self::PanelReview,
        Self::PanelBrowser,
        Self::PanelMixer,
        Self::PanelPiano,
        Self::ToggleWaveform,
        Self::ScaleUp,
        Self::ScaleDown,
        Self::ScaleReset,
        Self::NewProject,
        Self::OpenProject,
        Self::Save,
        Self::CloseProject,
        Self::Export,
        Self::Palette,
        Self::Settings,
        Self::Help,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::PlayPause => "play_pause",
            Self::GoToStart => "go_to_start",
            Self::ToggleMonitor => "toggle_monitor",
            Self::PreviousBookmark => "previous_bookmark",
            Self::NextBookmark => "next_bookmark",
            Self::SeekBack => "seek_back",
            Self::SeekForward => "seek_forward",
            Self::SeekBackFar => "seek_back_far",
            Self::SeekForwardFar => "seek_forward_far",
            Self::ToolSelect => "tool_select",
            Self::ToolDraw => "tool_draw",
            Self::ToolPaint => "tool_paint",
            Self::ToolDelete => "tool_delete",
            Self::PlaceHit => "place_hit",
            Self::SelectAll => "select_all",
            Self::DeleteSelection => "delete_selection",
            Self::DuplicateClip => "duplicate_clip",
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::NextIssue => "next_issue",
            Self::PreviousIssue => "previous_issue",
            Self::PanelChannel => "panel_channel",
            Self::PanelReview => "panel_review",
            Self::PanelBrowser => "panel_browser",
            Self::PanelMixer => "panel_mixer",
            Self::PanelPiano => "panel_piano",
            Self::GroupNotes => "group_notes",
            Self::NoteUp => "note_up",
            Self::NoteDown => "note_down",
            Self::OctaveUp => "octave_up",
            Self::OctaveDown => "octave_down",
            Self::ToggleWaveform => "toggle_waveform",
            Self::NewProject => "new_project",
            Self::OpenProject => "open_project",
            Self::Save => "save",
            Self::CloseProject => "close_project",
            Self::Export => "export",
            Self::Palette => "palette",
            Self::Settings => "settings",
            Self::Help => "help",
            Self::ScaleUp => "scale_up",
            Self::ScaleDown => "scale_down",
            Self::ScaleReset => "scale_reset",
        }
    }

    /// The `keys-action-*` Fluent key of the label, built from the stored id (D-151).
    fn label_key(self) -> String {
        format!("keys-action-{}", self.id().replace('_', "-"))
    }

    /// The label in the active language (D-151).
    pub fn label(self) -> String {
        i18n::t(&self.label_key())
    }

    /// The label in English, so App settings finds an action by its English name too
    /// (D-153).
    pub fn label_en(self) -> String {
        i18n::t_en(&self.label_key())
    }

    /// The `keys-group-*` Fluent key of the group App settings lists the action under.
    fn group_key(self) -> &'static str {
        match self {
            Self::PlayPause
            | Self::GoToStart
            | Self::ToggleMonitor
            | Self::PreviousBookmark
            | Self::NextBookmark
            | Self::SeekBack
            | Self::SeekForward
            | Self::SeekBackFar
            | Self::SeekForwardFar => "keys-group-playback",
            Self::ToolSelect | Self::ToolDraw | Self::ToolPaint | Self::ToolDelete => {
                "keys-group-tools"
            }
            Self::PlaceHit
            | Self::SelectAll
            | Self::DeleteSelection
            | Self::DuplicateClip
            | Self::Undo
            | Self::Redo
            | Self::NextIssue
            | Self::PreviousIssue => "keys-group-editing",
            Self::GroupNotes
            | Self::NoteUp
            | Self::NoteDown
            | Self::OctaveUp
            | Self::OctaveDown => "keys-group-piano-roll",
            Self::PanelChannel
            | Self::PanelReview
            | Self::PanelBrowser
            | Self::PanelMixer
            | Self::PanelPiano
            | Self::ToggleWaveform
            | Self::ScaleUp
            | Self::ScaleDown
            | Self::ScaleReset => "keys-group-view",
            Self::NewProject
            | Self::OpenProject
            | Self::Save
            | Self::CloseProject
            | Self::Export
            | Self::Palette
            | Self::Settings
            | Self::Help => "keys-group-app",
        }
    }

    /// The group in the active language (D-151).
    pub fn group(self) -> String {
        i18n::t(self.group_key())
    }

    /// The group in English, for App settings' search (D-153).
    pub fn group_en(self) -> String {
        i18n::t_en(self.group_key())
    }

    pub fn defaults(self) -> Vec<Binding> {
        self.defaults_for(cfg!(target_os = "macos"))
    }

    pub fn defaults_for(self, macos: bool) -> Vec<Binding> {
        let plain = Binding::plain;
        let ctrl = Binding::ctrl;
        match self {
            Self::PlayPause => vec![plain(Key::Space)],
            Self::GoToStart => vec![plain(Key::Home)],
            Self::ToggleMonitor => vec![plain(Key::T)],
            // D-159: osu!'s editor bookmarks, stepped with the bracket keys.
            Self::PreviousBookmark => vec![plain(Key::OpenBracket)],
            Self::NextBookmark => vec![plain(Key::CloseBracket)],
            // D-174: osu!'s editor steps the playhead a snap with the arrows.
            Self::SeekBack => vec![plain(Key::ArrowLeft)],
            Self::SeekForward => vec![plain(Key::ArrowRight)],
            // D-191: four snaps, as Shift+wheel steps.
            Self::SeekBackFar => vec![plain(Key::ArrowLeft).with_shift()],
            Self::SeekForwardFar => vec![plain(Key::ArrowRight).with_shift()],
            // The tools are on the number keys, in the order of the toolbar (D-86).
            Self::ToolSelect => vec![plain(Key::Num1)],
            Self::ToolDraw => vec![plain(Key::Num2)],
            Self::ToolPaint => vec![plain(Key::Num3)],
            Self::ToolDelete => vec![plain(Key::Num4)],
            Self::PlaceHit => vec![plain(Key::Enter)],
            Self::SelectAll => vec![ctrl(Key::A)],
            // cross-platform.md §17.7: MacBooks have no Delete key, so Backspace deletes
            // there while keeping forward Delete working on full keyboards.
            Self::DeleteSelection => {
                if macos {
                    vec![plain(Key::Backspace), plain(Key::Delete)]
                } else {
                    vec![plain(Key::Delete)]
                }
            }
            // D-206: FL Studio's playlist duplicates with Ctrl+B.
            Self::DuplicateClip => vec![ctrl(Key::B)],
            Self::Undo => vec![ctrl(Key::Z)],
            Self::Redo => vec![ctrl(Key::Z).with_shift(), ctrl(Key::Y)],
            Self::NextIssue => vec![plain(Key::N)],
            Self::PreviousIssue => vec![plain(Key::N).with_shift()],
            // D-61: FL Studio's function keys for the docks.
            Self::PanelChannel => vec![plain(Key::F6)],
            Self::PanelReview => vec![plain(Key::F7)],
            Self::PanelBrowser => vec![plain(Key::F8)],
            Self::PanelMixer => vec![plain(Key::F9)],
            // keysounds.md §12.5: F10 is a system key on Windows, but winit keeps it from
            // opening the window menu, so it arrives as a plain key (checked with real
            // key presses, D-108).
            Self::PanelPiano => vec![plain(Key::F10)],
            // keysounds.md §12.5: Ctrl+G groups, and the arrows transpose while the piano
            // roll has focus. Nothing else in the app uses G or Up and Down.
            Self::GroupNotes => vec![ctrl(Key::G)],
            Self::NoteUp => vec![plain(Key::ArrowUp)],
            Self::NoteDown => vec![plain(Key::ArrowDown)],
            Self::OctaveUp => vec![plain(Key::ArrowUp).with_shift()],
            Self::OctaveDown => vec![plain(Key::ArrowDown).with_shift()],
            Self::ToggleWaveform => Vec::new(),
            Self::NewProject => vec![ctrl(Key::N)],
            Self::OpenProject => vec![ctrl(Key::O)],
            Self::Save => vec![ctrl(Key::S)],
            Self::CloseProject => vec![ctrl(Key::W)],
            Self::Export => vec![ctrl(Key::E)],
            Self::Palette => vec![ctrl(Key::K)],
            Self::Settings => vec![ctrl(Key::Comma)],
            Self::Help => vec![plain(Key::F1)],
            // The interface scales with the keys browsers zoom with (D-68).
            Self::ScaleUp => vec![ctrl(Key::Equals), ctrl(Key::Plus)],
            Self::ScaleDown => vec![ctrl(Key::Minus)],
            Self::ScaleReset => vec![ctrl(Key::Num0)],
        }
    }

    /// Held keys repeat these; every other action fires once per press.
    fn repeats(self) -> bool {
        matches!(
            self,
            Self::Undo
                | Self::Redo
                | Self::SeekBack
                | Self::SeekForward
                | Self::SeekBackFar
                | Self::SeekForwardFar
                | Self::NextIssue
                | Self::PreviousIssue
                | Self::NoteUp
                | Self::NoteDown
                | Self::OctaveUp
                | Self::OctaveDown
        )
    }

    fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|action| action.id() == id)
    }
}

/// One key with its modifiers. Ctrl stands for Ctrl or the command key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Binding {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Binding {
    pub const fn plain(key: Key) -> Self {
        Self {
            key,
            ctrl: false,
            shift: false,
            alt: false,
        }
    }

    pub const fn ctrl(key: Key) -> Self {
        Self {
            ctrl: true,
            ..Self::plain(key)
        }
    }

    pub const fn with_shift(self) -> Self {
        Self {
            shift: true,
            ..self
        }
    }

    pub const fn with_alt(self) -> Self {
        Self { alt: true, ..self }
    }

    /// Consumes matching non-repeat presses of this binding from `input`.
    pub fn pressed(self, input: &mut InputState) -> bool {
        consume_matching(input, &[self], false)
    }

    /// The binding a key press makes. Shift is dropped for symbols that need it to be
    /// typed at all, so `Ctrl+Plus` matches however the keyboard produces `+`.
    pub fn from_press(key: Key, modifiers: Modifiers) -> Self {
        Self {
            key,
            ctrl: modifiers.ctrl || modifiers.command,
            shift: modifiers.shift && !shifted_symbol(key),
            alt: modifiers.alt,
        }
    }

    /// Exact modifiers, so `N` and `Shift+N` are different bindings.
    fn matches(self, key: Key, modifiers: Modifiers) -> bool {
        self == Self::from_press(key, modifiers)
    }

    /// Keys that never reach the app as key presses or that it keeps for itself.
    /// Why, in the active language (D-151).
    pub fn reserved(self) -> Option<String> {
        self.reserved_for(cfg!(target_os = "macos"))
    }

    pub fn reserved_for(self, macos: bool) -> Option<String> {
        let clipboard = (self.ctrl && matches!(self.key, Key::C | Key::X | Key::V | Key::Insert))
            || (self.shift && matches!(self.key, Key::Delete | Key::Insert));
        // winit's macOS app menu claims Cmd+H, Opt+Cmd+H and Cmd+Q, and macOS reserves Cmd+M.
        let macos_menu = macos
            && !self.shift
            && self.ctrl
            && ((!self.alt && matches!(self.key, Key::H | Key::M | Key::Q))
                || (self.alt && self.key == Key::H));
        if clipboard {
            return Some(t_for(
                "keys-reserved-clipboard",
                macos,
                if macos { "macos" } else { current_os() },
            ));
        }
        let key = if self.key == Key::Escape {
            "keys-reserved-escape"
        } else if self.key == Key::Tab {
            "keys-reserved-tab"
        } else if self == encore_binding() {
            "keys-reserved-encore"
        } else if macos_menu {
            "keys-reserved-macos"
        } else {
            return None;
        };
        Some(i18n::t(key))
    }

    /// The form stored in `settings.json`, such as `Ctrl+Shift+Z` or `Ctrl+Plus`.
    pub fn text(self) -> String {
        self.join(self.key.name())
    }

    /// The form shown on screen, such as `Ctrl+=` on Windows/Linux or `⌘=` on macOS.
    pub fn display(self) -> String {
        self.display_for(cfg!(target_os = "macos"))
    }

    pub fn display_for(self, macos: bool) -> String {
        if macos {
            let mut text = String::new();
            for (on, name) in [(self.alt, "⌥"), (self.shift, "⇧"), (self.ctrl, "⌘")] {
                if on {
                    text.push_str(name);
                }
            }
            text.push_str(display_key_for(self.key, true));
            text
        } else {
            self.join(display_key_for(self.key, false))
        }
    }

    /// Whether the shortcut search (D-161) finds this binding for `needle`, which is
    /// already lower case. It matches the text shown on screen, the stored form
    /// (`Ctrl+Shift+Z`) and the names of the modifiers it uses, on every OS: `cmd`,
    /// `command`, `ctrl` and `control` for [`Binding::ctrl`], `opt`, `option` and `alt`
    /// for Alt, `shift` for Shift. macOS shows only `⌘`, `⌥` and `⇧`, which nobody types.
    pub fn matches_search(self, needle: &str) -> bool {
        self.matches_search_for(needle, cfg!(target_os = "macos"))
    }

    fn matches_search_for(self, needle: &str, macos: bool) -> bool {
        // A modifier name is matched from its second letter on, so a single letter
        // still finds only what it did before (the key and the action).
        let named = needle.chars().count() >= 2
            && [
                (self.ctrl, &["ctrl", "control", "cmd", "command"][..]),
                (self.alt, &["alt", "opt", "option"]),
                (self.shift, &["shift"]),
            ]
            .iter()
            .any(|(on, names)| *on && names.iter().any(|name| name.starts_with(needle)));
        named
            || self.display_for(macos).to_lowercase().contains(needle)
            || self.text().to_lowercase().contains(needle)
    }

    fn join(self, key: &str) -> String {
        let mut text = String::new();
        for (on, name) in [
            (self.ctrl, "Ctrl+"),
            (self.shift, "Shift+"),
            (self.alt, "Alt+"),
        ] {
            if on {
                text.push_str(name);
            }
        }
        text.push_str(key);
        text
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let key = Key::from_name(parts.pop()?)?;
        let mut binding = Self::plain(key);
        for part in parts {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "cmd" | "command" => binding.ctrl = true,
                "shift" => binding.shift = true,
                "alt" => binding.alt = true,
                _ => return None,
            }
        }
        binding.shift &= !shifted_symbol(key);
        Some(binding)
    }
}

fn shifted_symbol(key: Key) -> bool {
    matches!(
        key,
        Key::Plus
            | Key::Questionmark
            | Key::Exclamationmark
            | Key::Colon
            | Key::Pipe
            | Key::OpenCurlyBracket
            | Key::CloseCurlyBracket
    )
}

/// Key names as the menus have always shown them. On Windows/Linux `+` is spelled out
/// because it joins the parts; on macOS modifiers use glyphs without `+` so `+` renders
/// directly. Arrows stay words because the UI fonts lack those glyph names.
fn display_key_for(key: Key, macos: bool) -> &'static str {
    match key {
        Key::Plus if macos => "+",
        Key::Plus | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp => key.name(),
        Key::Minus => "-",
        _ => key.symbol_or_name(),
    }
}

/// The fixed About encore shortcut (`Ctrl+Shift+Alt+H` / `⌥⇧⌘H`, D-56).
pub const fn encore_binding() -> Binding {
    Binding::ctrl(Key::H).with_shift().with_alt()
}

pub fn exit_label() -> &'static str {
    exit_label_for(cfg!(target_os = "macos"))
}

pub const fn exit_label_for(macos: bool) -> &'static str {
    if macos { "⌘Q" } else { "Alt+F4" }
}

pub const fn copy_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘C"
    } else {
        "Ctrl+C"
    }
}

pub const fn cut_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘X"
    } else {
        "Ctrl+X"
    }
}

pub const fn paste_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘V"
    } else {
        "Ctrl+V"
    }
}

pub const fn mod_ctrl(macos: bool) -> &'static str {
    if macos { "⌘" } else { "Ctrl" }
}

pub const fn mod_alt(macos: bool) -> &'static str {
    if macos { "⌥" } else { "Alt" }
}

pub const fn mod_shift(macos: bool) -> &'static str {
    if macos { "⇧" } else { "Shift" }
}

pub const fn current_os() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

/// Formats an OS-aware Fluent message using the current platform's modifier and file
/// manager labels (cross-platform.md §17.7, §17.10).
pub fn t(key: &str) -> String {
    t_for(key, cfg!(target_os = "macos"), current_os())
}

pub fn t_for(key: &str, macos: bool, os: &str) -> String {
    let copy = Binding::ctrl(Key::C).display_for(macos);
    let cut = Binding::ctrl(Key::X).display_for(macos);
    let paste = Binding::ctrl(Key::V).display_for(macos);
    let find = Binding::ctrl(Key::F).display_for(macos);
    let undo = Binding::ctrl(Key::Z).display_for(macos);
    let larger = Binding::ctrl(Key::Equals).display_for(macos);
    let smaller = Binding::ctrl(Key::Minus).display_for(macos);
    i18n::tf(
        key,
        &[
            ("ctrl", mod_ctrl(macos).into()),
            ("alt", mod_alt(macos).into()),
            ("shift", mod_shift(macos).into()),
            ("copy", copy.into()),
            ("cut", cut.into()),
            ("paste", paste.into()),
            ("find", find.into()),
            ("undo", undo.into()),
            ("larger", larger.into()),
            ("smaller", smaller.into()),
            ("os", os.into()),
        ],
    )
}

/// Every action's current bindings.
#[derive(Clone, Debug, PartialEq)]
pub struct Keymap {
    bindings: BTreeMap<Shortcut, Vec<Binding>>,
}

impl Default for Keymap {
    fn default() -> Self {
        Self::default_for(cfg!(target_os = "macos"))
    }
}

impl Keymap {
    pub fn default_for(macos: bool) -> Self {
        Self {
            bindings: Shortcut::ALL
                .into_iter()
                .map(|action| (action, action.defaults_for(macos)))
                .collect(),
        }
    }

    /// Defaults with the stored changes applied. Unknown ids and unreadable bindings are
    /// skipped, so a settings file from a newer version still loads.
    pub fn from_overrides(overrides: &BTreeMap<String, Vec<String>>) -> Self {
        Self::from_overrides_for(overrides, cfg!(target_os = "macos"))
    }

    pub fn from_overrides_for(overrides: &BTreeMap<String, Vec<String>>, macos: bool) -> Self {
        let mut map = Self::default_for(macos);
        for (id, texts) in overrides {
            if let Some(action) = Shortcut::from_id(id) {
                let bindings = texts.iter().filter_map(|t| Binding::parse(t)).collect();
                map.bindings.insert(action, bindings);
            }
        }
        map
    }

    /// Only what differs from the defaults, for `settings.json`.
    pub fn overrides(&self) -> BTreeMap<String, Vec<String>> {
        self.overrides_for(cfg!(target_os = "macos"))
    }

    pub fn overrides_for(&self, macos: bool) -> BTreeMap<String, Vec<String>> {
        self.bindings
            .iter()
            .filter(|(action, bindings)| **bindings != action.defaults_for(macos))
            .map(|(action, bindings)| {
                (
                    action.id().to_owned(),
                    bindings.iter().map(|b| b.text()).collect(),
                )
            })
            .collect()
    }

    pub fn get(&self, action: Shortcut) -> &[Binding] {
        self.bindings.get(&action).map_or(&[], Vec::as_slice)
    }

    /// Gives `binding` to `action` alone, taking it from any other action. Returns the
    /// action it was taken from.
    pub fn assign(&mut self, action: Shortcut, binding: Binding) -> Option<Shortcut> {
        let mut taken = None;
        for (&other, bindings) in &mut self.bindings {
            if other != action && bindings.contains(&binding) {
                bindings.retain(|b| *b != binding);
                taken = Some(other);
            }
        }
        self.bindings.insert(action, vec![binding]);
        taken
    }

    pub fn clear(&mut self, action: Shortcut) {
        self.bindings.insert(action, Vec::new());
    }

    /// Back to the default keys, taking them from any action that has them now.
    pub fn reset(&mut self, action: Shortcut) {
        let defaults = action.defaults();
        for (&other, bindings) in &mut self.bindings {
            if other != action {
                bindings.retain(|b| !defaults.contains(b));
            }
        }
        self.bindings.insert(action, defaults);
    }

    pub fn is_default(&self, action: Shortcut) -> bool {
        self.get(action) == action.defaults()
    }

    pub fn label(&self, action: Shortcut) -> String {
        self.get(action)
            .first()
            .map(|b| b.display())
            .unwrap_or_default()
    }

    /// Whether a bare press of `key` triggers `action`.
    pub fn has_plain(&self, action: Shortcut, key: Key) -> bool {
        self.get(action).contains(&Binding::plain(key))
    }

    /// Whether a press of `action` is waiting in `input`. Matching presses are consumed,
    /// including key repeats of actions that fire once per press.
    pub fn pressed(&self, input: &mut InputState, action: Shortcut) -> bool {
        consume_matching(input, self.get(action), action.repeats())
    }

    /// Whether any action uses this key, ignoring modifiers.
    pub fn uses(&self, key: Key) -> bool {
        self.bindings.values().flatten().any(|b| b.key == key)
    }
}

fn consume_matching(input: &mut InputState, bindings: &[Binding], repeats: bool) -> bool {
    if bindings.is_empty() {
        return false;
    }
    let mut fired = false;
    input.events.retain(|event| match *event {
        Event::Key {
            key,
            pressed: true,
            repeat,
            modifiers,
            ..
        } if bindings.iter().any(|b| b.matches(key, modifiers)) => {
            fired |= !repeat || repeats;
            false
        }
        _ => true,
    });
    fired
}

thread_local! {
    /// The keymap of this UI thread, with the overrides it was built from.
    static CURRENT: RefCell<(BTreeMap<String, Vec<String>>, Keymap)> =
        RefCell::new((BTreeMap::new(), Keymap::default()));
}

/// Builds the keymap from the stored overrides when they changed.
pub fn install(overrides: &BTreeMap<String, Vec<String>>) {
    CURRENT.with_borrow_mut(|(source, map)| {
        if source != overrides {
            *map = Keymap::from_overrides(overrides);
            source.clone_from(overrides);
        }
    });
}

pub fn with<R>(f: impl FnOnce(&Keymap) -> R) -> R {
    CURRENT.with_borrow(|(_, map)| f(map))
}

pub fn current() -> Keymap {
    with(Clone::clone)
}

pub fn pressed(input: &mut InputState, action: Shortcut) -> bool {
    with(|map| map.pressed(input, action))
}

/// The first binding of `action` as the menus show it, or `""` when it has none.
///
/// Labels are interned, so each distinct label is allocated once for the life of the
/// app and the many `&'static str` shortcut fields keep working.
pub fn label(action: Shortcut) -> &'static str {
    static LABELS: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let text = with(|map| map.label(action));
    let mut labels = LABELS.lock().unwrap_or_else(|e| e.into_inner());
    let labels = labels.get_or_insert_with(HashSet::new);
    if let Some(&label) = labels.get(text.as_str()) {
        return label;
    }
    let label: &'static str = Box::leak(text.into_boxed_str());
    labels.insert(label);
    label
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: Key, modifiers: Modifiers, repeat: bool) -> Event {
        Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat,
            modifiers,
        }
    }

    fn input(events: Vec<Event>) -> InputState {
        let mut input = InputState::default();
        input.events = events;
        input
    }

    #[test]
    fn every_action_and_group_has_english_text() {
        // D-151: a missing key would show the key itself.
        for action in Shortcut::ALL {
            let (label, group) = (action.label_key(), action.group_key());
            assert_ne!(i18n::t_en(&label), label, "{action:?}");
            assert_ne!(i18n::t_en(group), group, "{action:?}");
            assert_eq!(action.label(), action.label_en(), "tests run in English");
        }
        assert_eq!(Shortcut::Export.label(), "Review and export");
        assert_eq!(Shortcut::PlayPause.group_en(), "Playback");
    }

    #[test]
    fn settings_list_each_group_once() {
        let mut groups: Vec<_> = Shortcut::ALL.iter().map(|a| a.group()).collect();
        groups.dedup();
        let count = groups.len();
        groups.sort_unstable();
        groups.dedup();
        assert_eq!(groups.len(), count, "a group is split in two");
    }

    #[test]
    fn defaults_have_no_shared_binding() {
        for macos in [false, true] {
            let map = Keymap::default_for(macos);
            let mut seen = HashSet::new();
            for action in Shortcut::ALL {
                for binding in map.get(action) {
                    assert!(
                        seen.insert(*binding),
                        "macos={macos}: {binding:?} is bound twice"
                    );
                    assert!(
                        binding.reserved_for(macos).is_none(),
                        "macos={macos}: {binding:?} is reserved"
                    );
                }
            }
        }
        let ids: HashSet<_> = Shortcut::ALL.iter().map(|a| a.id()).collect();
        assert_eq!(ids.len(), Shortcut::ALL.len());
    }

    #[test]
    fn bindings_round_trip_through_their_stored_text() {
        for macos in [false, true] {
            for action in Shortcut::ALL {
                for binding in action.defaults_for(macos) {
                    assert_eq!(Binding::parse(&binding.text()), Some(binding));
                }
            }
        }
        assert_eq!(Binding::ctrl(Key::Plus).text(), "Ctrl+Plus");
        assert_eq!(Binding::ctrl(Key::Equals).display_for(false), "Ctrl+=");
        assert_eq!(Binding::ctrl(Key::Equals).display_for(true), "⌘=");
        assert_eq!(Binding::ctrl(Key::Plus).display_for(false), "Ctrl+Plus");
        assert_eq!(Binding::ctrl(Key::Plus).display_for(true), "⌘+");
        assert_eq!(
            Binding::ctrl(Key::Z).with_shift().display_for(false),
            "Ctrl+Shift+Z"
        );
        assert_eq!(Binding::ctrl(Key::Z).with_shift().display_for(true), "⇧⌘Z");
        assert_eq!(encore_binding().display_for(false), "Ctrl+Shift+Alt+H");
        assert_eq!(encore_binding().display_for(true), "⌥⇧⌘H");
        for action in Shortcut::ALL {
            for binding in action.defaults() {
                assert_eq!(
                    binding.display(),
                    binding.display_for(cfg!(target_os = "macos"))
                );
            }
        }
        assert_eq!(
            Binding::parse("ctrl+shift+Plus"),
            Some(Binding::ctrl(Key::Plus))
        );
        assert_eq!(Binding::parse("Cmd+S"), Some(Binding::ctrl(Key::S)));
        assert_eq!(
            Binding::parse("Command+Shift+Z"),
            Some(Binding::ctrl(Key::Z).with_shift())
        );
        assert_eq!(Binding::parse("Hyper+A"), None);
        assert_eq!(Binding::parse(""), None);
    }

    #[test]
    fn mac_defaults_include_backspace_and_keep_delete_without_changing_other_oses() {
        assert_eq!(
            Shortcut::DeleteSelection.defaults_for(true),
            vec![Binding::plain(Key::Backspace), Binding::plain(Key::Delete)]
        );
        assert_eq!(
            Shortcut::DeleteSelection.defaults_for(false),
            vec![Binding::plain(Key::Delete)]
        );

        let mac = Keymap::default_for(true);
        let mut i = input(vec![press(Key::Backspace, Modifiers::NONE, false)]);
        assert!(mac.pressed(&mut i, Shortcut::DeleteSelection));
        let mut i = input(vec![press(Key::Delete, Modifiers::NONE, false)]);
        assert!(mac.pressed(&mut i, Shortcut::DeleteSelection));

        let other = Keymap::default_for(false);
        let mut i = input(vec![press(Key::Backspace, Modifiers::NONE, false)]);
        assert!(!other.pressed(&mut i, Shortcut::DeleteSelection));
        let mut i = input(vec![press(Key::Delete, Modifiers::NONE, false)]);
        assert!(other.pressed(&mut i, Shortcut::DeleteSelection));
    }

    #[test]
    fn reserved_checks_clipboard_and_macos_app_menu_per_os() {
        assert_eq!(
            encore_binding().reserved_for(false),
            Some(i18n::t("keys-reserved-encore"))
        );
        assert_eq!(
            encore_binding().reserved_for(true),
            Some(i18n::t("keys-reserved-encore"))
        );

        let cmd_c_win = Binding::ctrl(Key::C).reserved_for(false).unwrap();
        let cmd_c_mac = Binding::ctrl(Key::C).reserved_for(true).unwrap();
        assert!(cmd_c_win.contains("Ctrl+C"), "{cmd_c_win}");
        assert!(cmd_c_mac.contains("⌘C"), "{cmd_c_mac}");

        let opt_cmd_h = Binding::ctrl(Key::H).with_alt();
        for binding in [
            Binding::ctrl(Key::H),
            Binding::ctrl(Key::M),
            Binding::ctrl(Key::Q),
            opt_cmd_h,
        ] {
            assert_eq!(binding.reserved_for(false), None, "{binding:?}");
            assert_eq!(
                binding.reserved_for(true),
                Some(i18n::t("keys-reserved-macos")),
                "{binding:?}"
            );
        }
        assert_eq!(exit_label_for(false), "Alt+F4");
        assert_eq!(exit_label_for(true), "⌘Q");
    }

    #[test]
    fn encore_binding_matches_ctrl_and_command() {
        let mut i = input(vec![press(
            Key::H,
            Modifiers::CTRL | Modifiers::SHIFT | Modifiers::ALT,
            false,
        )]);
        assert!(encore_binding().pressed(&mut i));
        assert!(i.events.is_empty());

        let mut i = input(vec![press(
            Key::H,
            Modifiers::COMMAND | Modifiers::SHIFT | Modifiers::ALT,
            false,
        )]);
        assert!(encore_binding().pressed(&mut i));
        assert!(i.events.is_empty());

        let mut i = input(vec![press(
            Key::H,
            Modifiers::COMMAND | Modifiers::SHIFT,
            false,
        )]);
        assert!(!encore_binding().pressed(&mut i));
        assert_eq!(i.events.len(), 1);
    }

    #[test]
    fn modifiers_match_exactly_except_for_typed_symbols() {
        let map = Keymap::default();
        let mut i = input(vec![press(Key::N, Modifiers::SHIFT, false)]);
        assert!(!map.pressed(&mut i, Shortcut::NextIssue));
        assert!(map.pressed(&mut i, Shortcut::PreviousIssue));
        let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;
        let mut i = input(vec![press(Key::Plus, ctrl_shift, false)]);
        assert!(map.pressed(&mut i, Shortcut::ScaleUp));
        let mut i = input(vec![press(Key::Z, ctrl_shift, false)]);
        assert!(!map.pressed(&mut i, Shortcut::Undo));
        assert!(map.pressed(&mut i, Shortcut::Redo));
    }

    /// D-191: Shift+arrows step four snaps, plain arrows one, and both repeat.
    #[test]
    fn shift_arrows_step_four_snaps() {
        let map = Keymap::default();
        let mut i = input(vec![press(Key::ArrowLeft, Modifiers::SHIFT, true)]);
        assert!(!map.pressed(&mut i, Shortcut::SeekBack));
        assert!(map.pressed(&mut i, Shortcut::SeekBackFar));
        let mut i = input(vec![press(Key::ArrowRight, Modifiers::NONE, false)]);
        assert!(!map.pressed(&mut i, Shortcut::SeekForwardFar));
        assert!(map.pressed(&mut i, Shortcut::SeekForward));
    }

    #[test]
    fn a_held_key_fires_once_unless_the_action_repeats() {
        let map = Keymap::default();
        let mut i = input(vec![press(Key::Space, Modifiers::NONE, true)]);
        assert!(!map.pressed(&mut i, Shortcut::PlayPause));
        assert!(
            i.events.is_empty(),
            "the repeat is consumed, not left for widgets"
        );
        let mut i = input(vec![press(Key::Z, Modifiers::CTRL, true)]);
        assert!(map.pressed(&mut i, Shortcut::Undo));
    }

    #[test]
    fn assigning_takes_the_key_from_its_old_action_and_overrides_store_only_changes() {
        let mut map = Keymap::default();
        assert!(map.overrides().is_empty());
        // osu!'s editor plays and pauses with X and C; here, X on play/pause.
        assert_eq!(
            map.assign(Shortcut::PlayPause, Binding::plain(Key::X)),
            None
        );
        assert_eq!(
            map.assign(Shortcut::Save, Binding::plain(Key::Num1)),
            Some(Shortcut::ToolSelect)
        );
        assert!(map.get(Shortcut::ToolSelect).is_empty());
        map.clear(Shortcut::Help);
        let overrides = map.overrides();
        assert_eq!(overrides["play_pause"], ["X"]);
        assert_eq!(overrides["save"], ["1"]);
        assert_eq!(overrides["tool_select"], Vec::<String>::new());
        assert_eq!(overrides["help"], Vec::<String>::new());
        assert_eq!(overrides.len(), 4);
        assert_eq!(Keymap::from_overrides(&overrides), map);

        map.reset(Shortcut::ToolSelect);
        assert!(map.is_default(Shortcut::ToolSelect));
        assert!(
            map.get(Shortcut::Save).is_empty(),
            "reset takes its key back"
        );
    }

    #[test]
    fn unknown_actions_and_bad_bindings_in_settings_are_skipped() {
        let overrides = BTreeMap::from([
            ("from_the_future".to_owned(), vec!["Ctrl+Q".to_owned()]),
            (
                "save".to_owned(),
                vec!["Nonsense".to_owned(), "F2".to_owned()],
            ),
        ]);
        let map = Keymap::from_overrides(&overrides);
        assert_eq!(map.get(Shortcut::Save), [Binding::plain(Key::F2)]);
        assert!(map.is_default(Shortcut::Undo));
    }

    #[test]
    fn shortcut_search_finds_a_binding_by_the_names_of_its_modifiers_on_every_os() {
        let save_as = Binding::ctrl(Key::S).with_shift();
        let encore = encore_binding();
        let space = Binding::plain(Key::Space);
        for macos in [false, true] {
            let found = |binding: Binding, needle: &str| binding.matches_search_for(needle, macos);
            for needle in [
                "cmd", "command", "comm", "ctrl", "control", "ctr", "shift", "sh",
            ] {
                assert!(found(save_as, needle), "macos {macos}: {needle}");
                assert!(found(encore, needle), "macos {macos}: {needle}");
                assert!(!found(space, needle), "macos {macos}: {needle}");
            }
            for needle in ["opt", "option", "alt", "al", "op"] {
                assert!(found(encore, needle), "macos {macos}: {needle}");
                assert!(!found(save_as, needle), "macos {macos}: {needle}");
                assert!(!found(space, needle), "macos {macos}: {needle}");
            }
            // The text on screen, the stored form and the key still match.
            assert!(found(save_as, &save_as.display_for(macos).to_lowercase()));
            assert!(found(save_as, "ctrl+shift+s"));
            assert!(found(space, "space"));
            // One letter finds the key, not every binding that has a modifier.
            assert!(!found(save_as, "o") && !found(save_as, "n") && !found(save_as, "m"));
            assert!(found(save_as, "s"));
        }
        // What macOS shows is still searchable.
        assert!(save_as.matches_search_for("⇧⌘s", true));
        assert!(save_as.matches_search_for("⌘", true));
        assert!(!save_as.matches_search_for("⌥", true));
    }
}
