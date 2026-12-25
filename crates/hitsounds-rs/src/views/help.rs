//! The Help dialog: how the app works, and the sheet of shortcuts and gestures.

use super::{Emit, dialogs::tab_bar};
use crate::{
    app::Intent,
    i18n,
    shortcuts::{self, Shortcut},
    theme as t, widgets,
};
use eframe::egui::{self, Id, Ui};

pub(super) fn help_tab_id() -> Id {
    Id::new("help-tab")
}

/// The tabs of the `F1` Help modal (D-161).
#[derive(Clone, Copy, PartialEq)]
pub(super) enum HelpTab {
    Shortcuts,
    HowItWorks,
}

/// D-161: the shortcut sheet and a short, plain-language guide to the core ideas.
pub(super) fn help_tab_bar(ui: &mut Ui) -> HelpTab {
    let (tab, _) = tab_bar(
        ui,
        help_tab_id(),
        HelpTab::Shortcuts,
        &[
            (
                HelpTab::Shortcuts,
                i18n::t("help-shortcuts-gestures"),
                i18n::t("help-every-key-and-mouse-gesture"),
            ),
            (
                HelpTab::HowItWorks,
                i18n::t("help-how-it-works"),
                i18n::t("help-the-four-ideas-behind-a"),
            ),
        ],
    );
    ui.add_space(t::GAP);
    tab
}

pub(super) fn help(ui: &mut Ui, tab: HelpTab, emit: Emit<'_>) {
    match tab {
        HelpTab::Shortcuts => shortcut_sheet(ui),
        HelpTab::HowItWorks => how_it_works(ui, emit),
    }
}

/// D-161: four short concept cards for someone new to hitsounding in osu!stable.
fn how_it_works(ui: &mut Ui, emit: Emit<'_>) {
    widgets::section(ui, &i18n::t("help-base-vs-difficulty-layers"), |ui| {
        // D-92: the keys come from the keymap.
        let (next, previous) = (
            shortcuts::label(Shortcut::NextIssue),
            shortcuts::label(Shortcut::PreviousIssue),
        );
        let text = if next.is_empty() || previous.is_empty() {
            i18n::t("help-layers-body")
        } else {
            i18n::tf(
                "help-layers-body-keys",
                &[("next", next.into()), ("previous", previous.into())],
            )
        };
        widgets::help(ui, &text);
    });
    widgets::section(ui, &i18n::t("help-3-4-osu-slots-priority"), |ui| {
        widgets::help(ui, &i18n::t("help-osu-has-twelve-sounds-three"));
    });
    widgets::section(ui, &i18n::t("help-three-volume-controls"), |ui| {
        widgets::help(ui, &i18n::t("help-channel-volume-sets-the-balance"));
    });
    widgets::section(ui, &i18n::t("help-safe-export-backups"), |ui| {
        widgets::help(ui, &i18n::t("help-direct-export-backs-up-every"));
    });
    if crate::update::wiki_url().is_some() {
        ui.add_space(t::SMALL);
        if ui
            .link(i18n::t("help-open-the-hitsounds-rs-wiki"))
            .clicked()
        {
            emit(Intent::OpenWiki);
        }
    }
}

fn shortcut_sheet(ui: &mut Ui) {
    // D-92: keys come from the keymap, so the sheet shows the user's own bindings.
    // (what to show, whether it is key notation).
    let k = |action| (shortcuts::label(action).to_owned(), true);
    let both = |a: Shortcut, b: Shortcut| {
        let (a, b) = (shortcuts::label(a), shortcuts::label(b));
        let keys = match (a.is_empty(), b.is_empty()) {
            (false, false) => format!("{a} / {b}"),
            _ => format!("{a}{b}"),
        };
        (keys, true)
    };
    let text = |s: String| (s, false);
    let keycap = |s: &str| (s.to_owned(), true);
    // A mouse gesture with a key, such as Ctrl+click: shown as a keycap, but its words
    // translate.
    let gesture = |key: &str| (shortcuts::t(key), true);
    for (group, shortcuts) in [
        (
            i18n::t("help-sheet-placing-hits"),
            vec![
                (
                    i18n::t("help-sheet-place-a-hit"),
                    text(i18n::t("help-sheet-click-a-step")),
                ),
                (
                    i18n::t("help-sheet-delete-a-hit"),
                    text(i18n::t("help-sheet-right-click-it")),
                ),
                (
                    i18n::t("help-sheet-move-hits"),
                    text(i18n::t("help-sheet-drag-across-time-or-channels")),
                ),
                (
                    i18n::t("help-sheet-select-hits"),
                    text(i18n::t("help-sheet-drag-a-box")),
                ),
                (
                    i18n::t("help-sheet-add-to-the-selection"),
                    gesture("help-sheet-ctrl-click"),
                ),
                (
                    i18n::t("help-sheet-place-at-the-playhead"),
                    k(Shortcut::PlaceHit),
                ),
                (
                    i18n::t("help-sheet-delete-the-selection"),
                    k(Shortcut::DeleteSelection),
                ),
                (i18n::t("help-sheet-select-all"), k(Shortcut::SelectAll)),
                (i18n::t("help-sheet-clear-the-selection"), keycap("Esc")),
                (
                    i18n::t("help-sheet-copy-cut-the-selection"),
                    keycap(&format!(
                        "{} / {}",
                        shortcuts::copy_label(),
                        shortcuts::cut_label()
                    )),
                ),
                (
                    i18n::t("help-sheet-paste-at-the-playhead"),
                    keycap(shortcuts::paste_label()),
                ),
            ],
        ),
        (
            i18n::t("help-sheet-tools"),
            vec![
                (
                    i18n::t("help-sheet-select-box-select-only"),
                    k(Shortcut::ToolSelect),
                ),
                (
                    i18n::t("help-sheet-draw-place-and-move"),
                    k(Shortcut::ToolDraw),
                ),
                (
                    i18n::t("help-sheet-paint-drag-to-fill-every"),
                    k(Shortcut::ToolPaint),
                ),
                (
                    i18n::t("help-sheet-delete-click-or-drag-over"),
                    k(Shortcut::ToolDelete),
                ),
            ],
        ),
        (
            i18n::t("help-sheet-listening"),
            vec![
                (i18n::t("help-sheet-play-pause"), k(Shortcut::PlayPause)),
                (
                    i18n::t("help-sheet-go-to-the-start"),
                    k(Shortcut::GoToStart),
                ),
                // The arrow keys step the playhead (D-174).
                (
                    i18n::t("help-sheet-step-one-snap"),
                    both(Shortcut::SeekBack, Shortcut::SeekForward),
                ),
                // With Shift they step further (D-191).
                (
                    i18n::t("help-sheet-step-four-snaps"),
                    both(Shortcut::SeekBackFar, Shortcut::SeekForwardFar),
                ),
                // The osu! editor's bookmarks (D-159).
                (
                    i18n::t("help-sheet-previous-next-bookmark"),
                    both(Shortcut::PreviousBookmark, Shortcut::NextBookmark),
                ),
                (
                    i18n::t("help-sheet-bookmark-keys-on-another-keyboard"),
                    text(i18n::t("help-sheet-rebind-in-app-settings-shortcuts")),
                ),
                (
                    i18n::t("help-sheet-song-or-drum-stem"),
                    k(Shortcut::ToggleMonitor),
                ),
                (
                    i18n::t("help-sheet-seek"),
                    text(i18n::t("help-sheet-click-the-ruler-or-waveform")),
                ),
                (
                    i18n::t("help-sheet-step-by-snap-four-steps"),
                    text(shortcuts::t("help-sheet-wheel-shift-wheel")),
                ),
                (
                    i18n::t("help-sheet-zoom-at-the-pointer"),
                    gesture("help-sheet-alt-wheel"),
                ),
                (
                    i18n::t("help-sheet-change-the-snap-divisor"),
                    gesture("help-sheet-ctrl-wheel"),
                ),
            ],
        ),
        (
            i18n::t("help-sheet-channels"),
            vec![
                (
                    i18n::t("help-sheet-mute-solo"),
                    text(i18n::t("help-sheet-click-right-click-the-light")),
                ),
                (
                    i18n::t("help-sheet-volume"),
                    text(i18n::t("help-sheet-drag-the-knob")),
                ),
                // The volume knob: typed values and the wheel (D-200, D-205).
                (
                    i18n::t("rail-set-volume"),
                    text(i18n::t("help-sheet-volume-entry")),
                ),
                (
                    i18n::t("help-sheet-volume-steps"),
                    text(shortcuts::t("help-sheet-fine-volume")),
                ),
                (
                    i18n::t("help-sheet-nudge-a-mixer-level"),
                    text(shortcuts::t("help-sheet-wheel-over-a-fader")),
                ),
                (
                    i18n::t("help-sheet-rename"),
                    text(i18n::t("help-sheet-double-click-the-name")),
                ),
                (
                    i18n::t("help-sheet-change-priority"),
                    text(i18n::t("help-sheet-drag-the-row-handle")),
                ),
                (
                    i18n::t("help-sheet-channel-menu"),
                    text(i18n::t("help-sheet-right-click-the-name")),
                ),
                (
                    i18n::t("help-sheet-scroll-channels"),
                    text(i18n::t("help-sheet-wheel-over-the-rack")),
                ),
                // Row heights (D-176).
                (
                    i18n::t("help-sheet-resize-a-row"),
                    text(i18n::t("help-sheet-drag-its-bottom-edge")),
                ),
                (
                    i18n::t("help-sheet-reset-a-row"),
                    text(i18n::t("help-sheet-double-click-its-bottom-edge")),
                ),
            ],
        ),
        // Channel groups (D-177, D-185).
        (
            i18n::t("help-sheet-groups"),
            vec![
                (
                    i18n::t("help-sheet-new-group"),
                    text(i18n::t("help-sheet-right-click-its-name")),
                ),
                (
                    i18n::t("help-sheet-collapse-expand-group"),
                    text(i18n::t("help-sheet-click-its-header")),
                ),
                (
                    i18n::t("help-sheet-join-group"),
                    text(i18n::t("help-sheet-drag-it-onto-the-header")),
                ),
                (
                    i18n::t("help-sheet-group-menu"),
                    text(i18n::t("help-sheet-right-click-the-header")),
                ),
            ],
        ),
        // Hitsound templates (D-216, D-185).
        (
            i18n::t("browser-tab-templates"),
            vec![
                (
                    i18n::t("template-save-setup"),
                    text(i18n::t("help-sheet-template-save")),
                ),
                (
                    i18n::t("rail-save-group-template"),
                    text(i18n::t("help-sheet-right-click-the-header")),
                ),
                (
                    i18n::t("template-add"),
                    text(i18n::t("help-sheet-template-add")),
                ),
                (
                    i18n::t("help-sheet-template-add-channel"),
                    text(i18n::t("help-sheet-template-open-and-add")),
                ),
                (i18n::t("template-search"), gesture("key-find")),
                (
                    i18n::t("help-sheet-template-hear"),
                    text(i18n::t("help-sheet-template-open-and-click")),
                ),
                (
                    i18n::t("help-sheet-template-change"),
                    text(i18n::t("help-sheet-right-click-it")),
                ),
            ],
        ),
        // Patterns and clips (D-181, D-183).
        (
            i18n::t("channel-sample"),
            vec![
                (
                    i18n::t("channel-fx-wave"),
                    text(i18n::t("channel-fx-wave-hint")),
                ),
                (
                    i18n::t("channel-fx-expand"),
                    text(i18n::t("help-sheet-expand-wave")),
                ),
                (i18n::t("channel-fx-gain"), text(i18n::t("help-sheet-gain"))),
                (
                    i18n::t("channel-fx-normalize"),
                    text(i18n::t("channel-fx-normalize-hint")),
                ),
                (
                    i18n::t("channel-fx-trim-speed"),
                    text(i18n::t("help-sheet-trim-speed")),
                ),
            ],
        ),
        (
            i18n::t("help-sheet-patterns"),
            vec![
                (
                    i18n::t("help-sheet-pattern-picker"),
                    text(i18n::t("help-sheet-picker-location")),
                ),
                (
                    i18n::t("clips-do-box"),
                    text(shortcuts::t("help-sheet-clip-select")),
                ),
                (
                    i18n::t("help-sheet-clip-clipboard"),
                    keycap(&format!(
                        "{} / {} / {}",
                        shortcuts::copy_label(),
                        shortcuts::cut_label(),
                        shortcuts::paste_label()
                    )),
                ),
                (i18n::t("menu-delete-clips"), k(Shortcut::DeleteSelection)),
                (i18n::t("pattern-loop"), text(i18n::t("pattern-loop-hint"))),
                (
                    i18n::t("clips-edit-in-place"),
                    text(i18n::t("help-sheet-in-place")),
                ),
                (
                    i18n::t("pattern-double"),
                    text(i18n::t("pattern-double-hint")),
                ),
                (
                    i18n::t("pattern-clear"),
                    text(i18n::t("pattern-clear-hint")),
                ),
                (
                    i18n::t("help-sheet-make-pattern"),
                    text(i18n::t("help-sheet-select-then-right-click")),
                ),
                (
                    i18n::t("help-sheet-new-pattern"),
                    text(i18n::t("help-sheet-in-the-edit-menu")),
                ),
                (
                    i18n::t("help-sheet-edit-pattern"),
                    text(i18n::t("help-sheet-double-click-its-clip")),
                ),
                (
                    i18n::t("help-sheet-move-clip"),
                    text(i18n::t("help-sheet-drag-it-or-its-end")),
                ),
                (
                    i18n::t("help-sheet-place-pattern"),
                    text(i18n::t("help-sheet-right-click-the-clips-strip")),
                ),
                // Placing the active pattern on the Clips strip (D-206).
                (
                    i18n::t("help-sheet-stamp-pattern"),
                    text(i18n::t("help-sheet-click-or-paint-the-clips-strip")),
                ),
                (i18n::t("help-sheet-clone-clip"), gesture("key-shift-drag")),
                (
                    i18n::t("help-sheet-duplicate-clip"),
                    k(Shortcut::DuplicateClip),
                ),
                (
                    i18n::t("help-sheet-trim-clip"),
                    text(i18n::t("help-sheet-drag-its-left-edge")),
                ),
            ],
        ),
        (
            i18n::t("help-sheet-hit-volume"),
            vec![
                (
                    i18n::t("help-sheet-add-a-point"),
                    gesture("help-sheet-ctrl-click"),
                ),
                (
                    i18n::t("canvas-do-type-value"),
                    text(i18n::t("key-double-click")),
                ),
                (i18n::t("rail-do-fine"), gesture("key-shift-drag")),
                (
                    i18n::t("help-sheet-move-a-point"),
                    text(i18n::t("help-sheet-drag-it")),
                ),
                (
                    i18n::t("help-sheet-switch-ramp-and-step"),
                    text(i18n::t("help-sheet-click-a-point")),
                ),
                (
                    i18n::t("help-sheet-delete-a-point"),
                    text(i18n::t("help-sheet-right-click-it")),
                ),
                // A channel's own volume curve (D-179).
                (
                    i18n::t("help-sheet-volume-curve"),
                    text(i18n::t("help-sheet-channel-settings-volume-curve")),
                ),
            ],
        ),
        (
            i18n::t("help-sheet-difficulties"),
            vec![
                (
                    i18n::t("help-sheet-next-previous-issue"),
                    both(Shortcut::NextIssue, Shortcut::PreviousIssue),
                ),
                (
                    i18n::t("help-sheet-add-a-hit-on-an"),
                    text(i18n::t("help-sheet-right-click-the-objects-lane")),
                ),
                (
                    i18n::t("help-sheet-mute-or-replace-a-channel"),
                    text(i18n::t("help-sheet-right-click-its-name")),
                ),
            ],
        ),
        (
            i18n::t("help-sheet-panels-and-files"),
            vec![
                (
                    i18n::t("help-sheet-channel-settings"),
                    k(Shortcut::PanelChannel),
                ),
                (
                    i18n::t("help-sheet-difficulty-review"),
                    k(Shortcut::PanelReview),
                ),
                (i18n::t("help-sheet-browser"), k(Shortcut::PanelBrowser)),
                (i18n::t("help-sheet-mixer"), k(Shortcut::PanelMixer)),
                (i18n::t("help-sheet-piano-roll"), k(Shortcut::PanelPiano)),
                (
                    i18n::t("help-sheet-show-or-hide-the-waveform"),
                    k(Shortcut::ToggleWaveform),
                ),
                (i18n::t("help-sheet-export"), k(Shortcut::Export)),
                (i18n::t("help-sheet-command-palette"), k(Shortcut::Palette)),
                (
                    i18n::t("help-sheet-new-open-project"),
                    both(Shortcut::NewProject, Shortcut::OpenProject),
                ),
                (
                    i18n::t("help-sheet-save-close-project"),
                    both(Shortcut::Save, Shortcut::CloseProject),
                ),
                (
                    i18n::t("help-sheet-undo-redo"),
                    both(Shortcut::Undo, Shortcut::Redo),
                ),
                (i18n::t("help-sheet-app-settings"), k(Shortcut::Settings)),
                (
                    i18n::t("help-sheet-interface-scale-larger-smaller"),
                    both(Shortcut::ScaleUp, Shortcut::ScaleDown),
                ),
                (
                    i18n::t("help-sheet-interface-scale-100"),
                    k(Shortcut::ScaleReset),
                ),
                (i18n::t("help-sheet-this-sheet"), k(Shortcut::Help)),
            ],
        ),
    ] {
        ui.label(t::display(group, t::TITLE_SIZE));
        for (action, (shortcut, notation)) in shortcuts {
            ui.columns(2, |columns| {
                columns[0].add(egui::Label::new(t::muted(action)).wrap());
                if shortcut.is_empty() {
                    columns[1].label(t::meta(i18n::t("help-sheet-no-key"), t::DIM));
                } else if !notation || shortcut.contains(' ') {
                    columns[1].add(egui::Label::new(t::meta(shortcut, t::MUTED)).wrap());
                } else {
                    t::keycaps(&mut columns[1], &shortcut);
                }
            });
        }
        ui.add_space(t::SPACE);
    }
    widgets::help(ui, &i18n::t("help-sheet-change-any-key-in-app"));
}
