//! The SoundFont preset picker (D-116): one SoundFont's presets in a searchable list,
//! for a channel, a new instrument channel, or an instrument row of the MIDI import.
//! It replaces long nested menus, and opens on its own after a SoundFont is added.

use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets,
    worker::{Job, SoundFonts},
};
use eframe::egui::{self, Align, Context, Id, Key, Layout, Modifiers, TextEdit, vec2};
use egui_phosphor::regular as icons;
use hs_core::{ChannelId, midi::SourceKey};
use std::path::PathBuf;

/// What the chosen preset is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PresetFor {
    /// This instrument channel, or a new one when `None`.
    Channel(Option<ChannelId>),
    /// An instrument row of the pending MIDI import (keysounds.md §12.9).
    Import(SourceKey),
}

pub struct PresetPicker {
    pub path: PathBuf,
    pub target: PresetFor,
    query: String,
    /// The highlighted row in the filtered list, for the arrow keys and Enter.
    cursor: usize,
    /// Focus the search box once when the modal opens, without fighting Tab/clicks.
    just_opened: bool,
}

const WIDTH: f32 = 460.0;

impl PresetPicker {
    pub fn new(path: PathBuf, target: PresetFor) -> Self {
        Self {
            path,
            target,
            query: String::new(),
            cursor: 0,
            just_opened: true,
        }
    }

    /// Draws the picker. `current` is the preset in use, `suggested` one to list
    /// first (an import row's own program). Returns whether it closed.
    pub fn show(
        &mut self,
        ctx: &Context,
        soundfonts: &SoundFonts,
        title: &str,
        current: Option<(u16, u8)>,
        suggested: Option<(u16, u8)>,
        emit: Emit<'_>,
    ) -> bool {
        let entry = soundfonts.iter().find(|(path, _)| *path == self.path);
        let name = self.path.file_stem().map_or_else(
            || self.path.display().to_string(),
            |s| s.to_string_lossy().into_owned(),
        );
        let terms: Vec<String> = self
            .query
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        let mut rows: Vec<(u16, u8, String)> = match entry {
            Some((_, Ok(presets))) => presets
                .iter()
                .map(|p| (p.bank, p.preset, p.name.clone()))
                .filter(|(bank, preset, name)| {
                    let text = format!("{bank:03}:{preset:03} {preset} {}", name.to_lowercase());
                    terms.iter().all(|term| text.contains(term))
                })
                .collect(),
            _ => Vec::new(),
        };
        if let Some(own) = suggested
            && let Some(at) = rows.iter().position(|(b, p, _)| (*b, *p) == own)
        {
            let row = rows.remove(at);
            rows.insert(0, row);
        }
        self.cursor = self.cursor.min(rows.len().saturating_sub(1));
        let mut chosen = None;
        let (up, down, enter) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::Enter),
            )
        });
        if up {
            self.cursor = self.cursor.saturating_sub(1);
        }
        if down && self.cursor + 1 < rows.len() {
            self.cursor += 1;
        }

        let id = Id::new("preset-picker");
        let content = ctx.content_rect();
        let width = (content.width() - t::PAGE_MARGIN * 2.0).min(WIDTH);
        let list_height = (content.height() * 0.6 - 120.0).max(120.0);
        let mut close = false;
        let modal = egui::Modal::new(id)
            .area(egui::Modal::default_area(id).default_size(vec2(width, 0.0)))
            .frame(t::overlay())
            .backdrop_color(t::SCRIM)
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.label(t::display(i18n::t("presets-title"), t::HEADING_SIZE));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if t::icon_button(ui, icons::X, &i18n::t("dialog-close-esc")).clicked() {
                            close = true;
                        }
                    });
                });
                widgets::help(
                    ui,
                    &i18n::tf(
                        "presets-help",
                        &[
                            ("soundfont", name.as_str().into()),
                            ("target", title.into()),
                        ],
                    ),
                );
                ui.add_space(t::GAP);
                let field = ui.add(
                    TextEdit::singleline(&mut self.query)
                        .hint_text(i18n::t("presets-search"))
                        .desired_width(f32::INFINITY),
                );
                if field.changed() {
                    self.cursor = 0;
                    // Re-filter before Enter chooses so typing+Enter picks the new match.
                    let terms: Vec<String> = self
                        .query
                        .split_whitespace()
                        .map(str::to_lowercase)
                        .collect();
                    rows = match entry {
                        Some((_, Ok(presets))) => presets
                            .iter()
                            .map(|p| (p.bank, p.preset, p.name.clone()))
                            .filter(|(bank, preset, name)| {
                                let text = format!(
                                    "{bank:03}:{preset:03} {preset} {}",
                                    name.to_lowercase()
                                );
                                terms.iter().all(|term| text.contains(term))
                            })
                            .collect(),
                        _ => Vec::new(),
                    };
                    if let Some(own) = suggested
                        && let Some(at) = rows.iter().position(|(b, p, _)| (*b, *p) == own)
                    {
                        let row = rows.remove(at);
                        rows.insert(0, row);
                    }
                    self.cursor = self.cursor.min(rows.len().saturating_sub(1));
                }
                if self.just_opened {
                    self.just_opened = false;
                    field.request_focus();
                }
                if enter && let Some((bank, preset, _)) = rows.get(self.cursor) {
                    chosen = Some((*bank, *preset));
                }
                ui.add_space(t::SMALL);
                egui::Frame::new()
                    .fill(t::INSET)
                    .stroke(t::stroke(t::EDGE))
                    .corner_radius(t::CONTROL_RADIUS)
                    .inner_margin(t::SMALL)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        match entry {
                            None => {
                                ui.label(t::muted(i18n::t("presets-not-listed")));
                            }
                            Some((_, Err(error))) => {
                                ui.label(t::meta(error, t::WARNING));
                            }
                            Some(_) if rows.is_empty() => {
                                ui.label(t::muted(i18n::t("presets-no-match")));
                            }
                            Some(_) => {
                                egui::ScrollArea::vertical()
                                    .max_height(list_height)
                                    // A long list fills the room it has; egui would
                                    // otherwise scroll it in a strip two rows tall.
                                    .min_scrolled_height(list_height)
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        for (index, (bank, preset, name)) in rows.iter().enumerate()
                                        {
                                            let mut text = format!("{bank:03}:{preset:03}  {name}");
                                            if suggested == Some((*bank, *preset)) {
                                                text = i18n::tf(
                                                    "presets-track-program",
                                                    &[("preset", text.into())],
                                                );
                                            }
                                            let on = current == Some((*bank, *preset));
                                            let row = ui.add(
                                                egui::Button::selectable(
                                                    on || index == self.cursor,
                                                    text,
                                                )
                                                .min_size(vec2(ui.available_width(), 0.0)),
                                            );
                                            if index == self.cursor && (up || down) {
                                                row.scroll_to_me(None);
                                            }
                                            if row.clicked() {
                                                chosen = Some((*bank, *preset));
                                            }
                                        }
                                    });
                            }
                        }
                    });
            });
        if modal.should_close() {
            close = true;
        }
        if let Some((bank, preset)) = chosen {
            let path = self.path.clone();
            emit(Intent::Job(match self.target {
                PresetFor::Channel(channel) => Job::UseSoundFont {
                    channel,
                    path,
                    bank,
                    preset,
                },
                PresetFor::Import(source) => Job::MidiSoundFont {
                    source,
                    path,
                    bank,
                    preset,
                },
            }));
            close = true;
        }
        close
    }
}
