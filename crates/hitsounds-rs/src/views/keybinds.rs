//! App settings › Shortcuts: the list of actions and the row that captures a new key (D-92).

use super::Emit;
use crate::{
    app::Intent,
    i18n,
    shortcuts::{self, Shortcut},
    theme as t, widgets,
    worker::Job,
};
use eframe::egui::{self, Align, Id, Layout, RichText, Ui, vec2};
use egui_phosphor::regular as icons;

/// The action waiting for a new key, with the pass it was last drawn in, so a capture
/// left open when the dialog closed does not come back with it.
fn capture_id() -> Id {
    Id::new("keybind-capture")
}

pub(super) fn note_id() -> Id {
    Id::new("keybind-note")
}

fn capturing(ui: &Ui) -> Option<Shortcut> {
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data(|d| d.get_temp::<(Shortcut, u64)>(capture_id()))
        .filter(|&(_, seen)| seen + 1 >= pass)
        .map(|(action, _)| action)
}

pub(super) fn stop_capture(ui: &Ui) {
    ui.data_mut(|d| d.remove::<(Shortcut, u64)>(capture_id()));
}

/// While a row waits for a key, takes the next key press out of the frame's input and
/// binds it (D-92). Esc cancels; clipboard keys and other fixed keys are refused with
/// a note.
pub(super) fn capture_key(ui: &mut Ui, emit: Emit<'_>) {
    let Some(action) = capturing(ui) else {
        stop_capture(ui);
        return;
    };
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|d| d.insert_temp(capture_id(), (action, pass)));
    enum Pressed {
        Key(egui::Key, egui::Modifiers),
        Clipboard,
    }
    let pressed = ui.input_mut(|i| {
        let mut pressed = None;
        i.events.retain(|event| match event {
            egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } => {
                pressed.get_or_insert(Pressed::Key(*key, *modifiers));
                false
            }
            egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_) => {
                pressed.get_or_insert(Pressed::Clipboard);
                false
            }
            egui::Event::Key { .. } | egui::Event::Text(_) => false,
            _ => true,
        });
        pressed
    });
    let binding = match pressed {
        None => return,
        Some(Pressed::Key(egui::Key::Escape, modifiers)) if modifiers.is_none() => {
            stop_capture(ui);
            return;
        }
        Some(Pressed::Key(key, modifiers)) => shortcuts::Binding::from_press(key, modifiers),
        Some(Pressed::Clipboard) => shortcuts::Binding::ctrl(egui::Key::C),
    };
    let note = if let Some(reason) = binding.reserved() {
        i18n::tf(
            "settings-key-reserved",
            &[("key", binding.display().into()), ("reason", reason.into())],
        )
    } else {
        let mut map = shortcuts::current();
        let taken = map.assign(action, binding);
        stop_capture(ui);
        emit(Intent::Job(Job::Keybinds(map.overrides())));
        match taken {
            Some(other) => i18n::tf(
                "settings-key-moved",
                &[
                    ("key", binding.display().into()),
                    ("action", other.label().into()),
                ],
            ),
            None => String::new(),
        }
    };
    ui.data_mut(|d| d.insert_temp(note_id(), note));
}

/// D-92: every shortcut, rebindable. A key in use elsewhere moves to the new action.
pub(super) fn keybinds_section(ui: &mut Ui, emit: Emit<'_>) {
    let map = shortcuts::current();
    let waiting = capturing(ui);
    // D-161: a live filter over the action, its group and its key text.
    let search_id = Id::new("shortcut-search");
    let mut query: String = ui.data(|d| d.get_temp(search_id)).unwrap_or_default();
    widgets::section(ui, &i18n::t("settings-keyboard-shortcuts"), |ui| {
        ui.horizontal(|ui| {
            let clear_width = t::CONTROL_HEIGHT + ui.spacing().item_spacing.x;
            // `desired_width` is the text's width; the box's margin comes on top, and
            // without it the row outgrows the page once the clear button shows,
            // widening the whole modal.
            let margin = egui::Margin::symmetric(4, 2);
            let response = ui.add(
                egui::TextEdit::singleline(&mut query)
                    .id(Id::new("shortcut-search-box"))
                    .hint_text(i18n::t("settings-search-shortcuts"))
                    .margin(margin)
                    .desired_width(
                        (ui.available_width() - clear_width - margin.sum().x)
                            .max(t::MIN_ROW_LABEL_WIDTH),
                    ),
            );
            if response.gained_focus() {
                // Typing here must not be taken as the new key of a waiting row.
                stop_capture(ui);
            }
            if !query.is_empty()
                && t::icon_button(ui, icons::X, &i18n::t("settings-clear-the-search")).clicked()
            {
                query.clear();
            }
        });
        ui.data_mut(|d| d.insert_temp(search_id, query.clone()));
        let needle = query.trim().to_lowercase();
        // D-153: the active language's names and the English ones both match.
        let matches = |action: Shortcut| {
            needle.is_empty()
                || [
                    action.label(),
                    action.label_en(),
                    action.group(),
                    action.group_en(),
                ]
                .iter()
                .any(|text| text.to_lowercase().contains(&needle))
                // Also the modifier names, which macOS doesn't show in words.
                || map
                    .get(action)
                    .iter()
                    .any(|binding| binding.matches_search(&needle))
        };
        ui.add_space(t::SMALL);
        widgets::help(ui, &shortcuts::t("settings-click-change-and-press-the"));
        let note: String = ui.data(|d| d.get_temp(note_id())).unwrap_or_default();
        if !note.is_empty() {
            ui.label(t::meta(note, t::FALLBACK));
        }
        let mut group = String::new();
        let mut shown = 0;
        for action in Shortcut::ALL.into_iter().filter(|&action| matches(action)) {
            shown += 1;
            if action.group() != group {
                group = action.group();
                ui.add_space(t::SMALL);
                ui.label(t::meta(&group, t::DIM));
            }
            ui.push_id(action.id(), |ui| {
                ui.horizontal(|ui| keybind_row(ui, &map, action, waiting, emit));
            });
        }
        if shown == 0 {
            ui.add_space(t::SMALL);
            ui.label(t::muted(i18n::t(
                "settings-no-shortcut-matches-that-search",
            )));
        }
        if !map.overrides().is_empty() {
            ui.add_space(t::SMALL);
            if ui
                .button(i18n::t("settings-reset-every-shortcut"))
                .clicked()
            {
                ui.data_mut(|d| d.remove::<String>(note_id()));
                emit(Intent::Job(Job::Keybinds(Default::default())));
            }
        }
    });
}

const KEYBIND_LABEL_WIDTH: f32 = 196.0;

fn keybind_row(
    ui: &mut Ui,
    map: &shortcuts::Keymap,
    action: Shortcut,
    waiting: Option<Shortcut>,
    emit: Emit<'_>,
) {
    let bindings = map.get(action);
    let listening = waiting == Some(action);
    ui.allocate_ui_with_layout(
        vec2(KEYBIND_LABEL_WIDTH, t::CONTROL_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_width(KEYBIND_LABEL_WIDTH);
            ui.add(
                egui::Label::new(
                    RichText::new(action.label())
                        .size(t::BODY_SIZE)
                        .color(t::MUTED),
                )
                .truncate(),
            );
        },
    );
    if listening {
        widgets::tag(ui, i18n::t("settings-press-a-key-esc-cancels"), t::ACCENT);
    } else if bindings.is_empty() {
        ui.label(t::meta(i18n::t("settings-no-key"), t::DIM));
    } else {
        for (i, binding) in bindings.iter().enumerate() {
            if i > 0 {
                ui.label(t::meta(i18n::t("settings-or"), t::DIM));
            }
            t::keycaps(ui, &binding.display());
        }
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let mut changed = None;
        let response = ui.button(if listening {
            i18n::t("dialog-cancel")
        } else {
            i18n::t("settings-change")
        });
        if response.clicked() {
            // Space or Enter on the focused button would press it again.
            response.surrender_focus();
            let pass = ui.ctx().cumulative_pass_nr();
            ui.data_mut(|d| {
                d.remove::<String>(note_id());
                if listening {
                    d.remove::<(Shortcut, u64)>(capture_id());
                } else {
                    d.insert_temp(capture_id(), (action, pass));
                }
            });
        }
        if !bindings.is_empty()
            && t::icon_button(ui, icons::X, &i18n::t("settings-remove-the-key")).clicked()
        {
            let mut next = map.clone();
            next.clear(action);
            changed = Some(next);
        }
        if !map.is_default(action) {
            let defaults: Vec<_> = action.defaults().iter().map(|b| b.display()).collect();
            let hint = if defaults.is_empty() {
                i18n::t("settings-back-to-no-key-as")
            } else {
                let or = format!(" {} ", i18n::t("settings-or"));
                i18n::tf(
                    "settings-back-to-default",
                    &[("keys", defaults.join(&or).into())],
                )
            };
            if t::icon_button(ui, icons::ARROW_COUNTER_CLOCKWISE, &hint).clicked() {
                let mut next = map.clone();
                next.reset(action);
                changed = Some(next);
            }
        }
        if let Some(next) = changed {
            ui.data_mut(|d| d.remove::<String>(note_id()));
            emit(Intent::Job(Job::Keybinds(next.overrides())));
        }
    });
}
