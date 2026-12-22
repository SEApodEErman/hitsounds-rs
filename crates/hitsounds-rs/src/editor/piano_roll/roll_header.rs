//! The bar over the notes: the channel, its source, and the roll's controls.

use super::{
    LEGEND_GLYPH, PianoRoll,
    roll_layout::{HEADER_HEIGHT, source_label},
};
use crate::editor::{channel_rack, timeline::Timeline};
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets,
    worker::{Job, ProjectView},
};
use eframe::egui::{self, Align, Layout, Rect, Sense, StrokeKind, Ui, pos2, vec2};
use egui_phosphor::regular as icons;
use hs_core::{Channel, NoteKey};
use std::collections::BTreeSet;

/// The fewest points a channel's name or sound is cut to in the header (localization.md
/// localization.md §15.3).
const SHORTEST_NAME: f32 = 48.0;

/// How much of the piano roll header's right-hand group is folded away, fewest words
/// first: the hollow-note legend, then the *Check against* caption, then the Fold
/// button's word. Like the toolbar, it folds by the room the words need in the language
/// in use, so a long translation never runs into the panel beside it (localization.md
/// localization.md §15.3).
pub(super) struct HeaderFit {
    /// What the widths in `seen` were measured for ([`HeaderKey`]).
    key: HeaderKey,
    /// 0 shows everything; [`HeaderFit::MOST`] folds every step.
    pub(super) level: usize,
    /// The width the right-hand group took at each level, once drawn.
    seen: [Option<f32>; 4],
}

/// What the right-hand group's widths depend on: the language in use, whether the
/// Guide picker and its legend are shown (the Base layer with difficulties), and
/// whether an instrument, and with it the Fold button, is shown. A change to any of
/// them makes every width seen so far stale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HeaderKey {
    locale: crate::i18n::Locale,
    guided: bool,
    channel: bool,
}

impl HeaderFit {
    const MOST: usize = 3;
}

impl Default for HeaderFit {
    fn default() -> Self {
        Self {
            key: HeaderKey {
                locale: crate::i18n::current_locale(),
                guided: false,
                channel: false,
            },
            level: 0,
            seen: [None; 4],
        }
    }
}

impl PianoRoll {
    pub(super) fn header(
        &mut self,
        ui: &mut Ui,
        view: &ProjectView,
        channel: Option<&Channel>,
    ) -> bool {
        let mut close = false;
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), HEADER_HEIGHT), Sense::hover());
        ui.painter().rect_filled(rect, 0, t::CHROME);
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - t::HAIRLINE,
            t::stroke(t::EDGE),
        );
        // A grip on the top edge, which the panel is resized by.
        ui.painter().rect_filled(
            Rect::from_center_size(pos2(rect.center().x, rect.top() + 4.0), vec2(32.0, 3.0)),
            2,
            t::EDGE_STRONG,
        );
        let mut header = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(vec2(t::SPACE, 0.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        let ui = &mut header;
        ui.spacing_mut().item_spacing.x = t::GAP;
        let full = ui.max_rect();
        let gap = t::GAP;
        let body = |ui: &Ui, text: &str| {
            widgets::text_width(ui, text, egui::FontId::proportional(t::BODY_SIZE))
        };
        // The fewest points the left-hand group can take: the title, and the channel's
        // icon, name and sound cut short.
        let title = i18n::t("panel-piano");
        let source = channel.map(source_label);
        let title_width = widgets::text_width(
            ui,
            &title,
            egui::FontId::new(t::TITLE_SIZE, t::display_family()),
        );
        let left_min = title_width
            + channel.map_or(0.0, |channel| {
                let name = body(ui, &channel.name).min(SHORTEST_NAME);
                let source = body(ui, source.as_deref().unwrap_or_default()).min(SHORTEST_NAME);
                // A gap after the title, the icon and the name.
                3.0 * gap + t::ICON_SIZE + name + source
            });
        let guided =
            channel.is_some() && view.layer.file.is_none() && !view.project.diffs.is_empty();
        // A language switch, or a layer or instrument that shows other controls,
        // changes every width the fit has seen. It starts over with every word shown and
        // folds from what it measures, as a new header does: a width measured folded is
        // no guide to unfolding, since the difficulty tag widens into any room it is
        // given and so looks as if the words it gave up could not fit.
        let key = HeaderKey {
            locale: i18n::current_locale(),
            guided,
            channel: channel.is_some(),
        };
        if self.header.key != key {
            self.header = HeaderFit {
                key,
                level: 0,
                seen: [None; 4],
            };
        }
        let level = self.header.level;
        // The right-hand group goes first, in the room the left-hand group can spare,
        // so a long caption folds or ends in "…" instead of running under the title.
        let right_room = Rect::from_min_max(
            pos2((full.left() + left_min + gap).min(full.right()), full.top()),
            full.max,
        );
        let right = ui
            .scope_builder(
                egui::UiBuilder::new()
                    .max_rect(right_room)
                    .layout(Layout::right_to_left(Align::Center)),
                |ui| {
                    self.header_right(ui, view, channel, level, &mut close);
                    ui.min_rect().left()
                },
            )
            .inner;
        // Then the left-hand group, up to the right-hand one.
        let left_room = Rect::from_min_max(
            full.min,
            pos2((right - gap).max(full.left()), full.bottom()),
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(left_room)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.label(t::display(title, t::TITLE_SIZE));
                if let (Some(channel), Some(source)) = (channel, source) {
                    ui.label(t::icon(icons::PIANO_KEYS).color(t::channel_color(&channel.color)));
                    // The name keeps what it needs unless the sound would then be cut
                    // below its shortest; both end in "…" when short of room.
                    let room = ui.available_width() - gap;
                    let wants = body(ui, &source).min(SHORTEST_NAME);
                    // Never more than the room left, so the sound stays inside it too.
                    let name = body(ui, &channel.name)
                        .min((room - wants).max(SHORTEST_NAME))
                        .min(room.max(0.0));
                    ui.allocate_ui_with_layout(
                        vec2(name.max(0.0), t::CONTROL_HEIGHT),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.add(
                                egui::Label::new(egui::RichText::new(&channel.name).color(t::TEXT))
                                    .truncate(),
                            );
                        },
                    );
                    ui.add(egui::Label::new(t::muted(source)).truncate());
                }
            },
        );
        // Fold or unfold to the most words that fit, measured as drawn.
        let used = full.right() - right;
        self.header.seen[level] = Some(used);
        // What each level saves over the one before it.
        let saves = [
            0.0,
            if guided {
                body(ui, &i18n::t("piano-not-heard")) + 2.0 * gap + LEGEND_GLYPH.x
            } else {
                0.0
            },
            if guided {
                body(ui, &i18n::t("piano-check-against")) + gap
            } else {
                0.0
            },
            if channel.is_some() {
                body(ui, &i18n::t("piano-fold")) + ui.spacing().icon_spacing
            } else {
                0.0
            },
        ];
        let needs = |at: usize| {
            self.header.seen[at].unwrap_or_else(|| {
                let shift: f32 = if at < level {
                    saves[at + 1..=level].iter().sum()
                } else {
                    -saves[level + 1..=at].iter().sum::<f32>()
                };
                used + shift
            })
        };
        let best = (0..=HeaderFit::MOST)
            .find(|&at| left_min + gap + needs(at) <= full.width())
            .unwrap_or(HeaderFit::MOST);
        if best != level {
            self.header.level = best;
            ui.ctx().request_discard("piano roll header fold changed");
        }
        close
    }

    /// The right-hand group of the header, drawn right to left: Close, Fold, then the
    /// difficulty tag or the Guide picker, with `level` of them folded away
    /// ([`HeaderFit`]).
    fn header_right(
        &mut self,
        ui: &mut Ui,
        view: &ProjectView,
        channel: Option<&Channel>,
        level: usize,
        close: &mut bool,
    ) {
        {
            *close = t::icon_button(ui, icons::X, &i18n::t("editor-hide-panel")).clicked();
            let Some(channel) = channel else {
                return;
            };
            let folded = self
                .fold
                .get(&channel.id)
                .copied()
                .unwrap_or(!channel.notes.is_empty());
            let word = i18n::t("piano-fold");
            let icon = t::icon(icons::ARROWS_IN_LINE_VERTICAL);
            let fold = if level >= 3 {
                ui.add(egui::Button::selectable(folded, icon))
            } else {
                ui.add(egui::Button::selectable(folded, (icon, word.as_str())))
            };
            fold.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::Button, true, folded, &word)
            });
            if widgets::describe(fold, &i18n::t("piano-fold-hint"), "").clicked() {
                self.fold.insert(channel.id, !folded);
                self.scroll = f32::NAN;
            }
            if let Some(file) = view.layer.file.as_deref() {
                // D-117: a short tag here; the notes area says the rest in a strip.
                let label = view.project.diff(file).map_or(file, |d| d.label.as_str());
                ui.add(
                    egui::Label::new(t::meta(
                        i18n::tf("piano-remove-only", &[("difficulty", label.into())]),
                        t::DIFFICULTY,
                    ))
                    .truncate(),
                );
            } else if !view.project.diffs.is_empty() {
                // D-117: what a hollow note means, beside the choice it depends on. It
                // folds away first; the notes keep their hover hint.
                if level < 1 {
                    let legend = ui.label(t::muted(i18n::t("piano-not-heard")));
                    let (glyph, _) = ui.allocate_exact_size(LEGEND_GLYPH, Sense::hover());
                    ui.painter()
                        .rect_stroke(glyph, 2, t::stroke(t::MUTED), StrokeKind::Inside);
                    widgets::describe(legend, &i18n::t("piano-hollow-hint"), "");
                }
                let current = self.guide_file(view);
                let shown = current
                    .as_deref()
                    .and_then(|file| view.project.diff(file))
                    .map_or_else(|| i18n::t("piano-objects-none"), |d| d.label.clone());
                let picker = egui::ComboBox::from_id_salt("piano-objects-from")
                    .selected_text(shown)
                    .width(110.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(current.is_none(), i18n::t("piano-objects-none"))
                            .clicked()
                        {
                            self.objects_from = Some(String::new());
                        }
                        for diff in &view.project.diffs {
                            let on = current.as_deref() == Some(diff.file.as_str());
                            if ui.selectable_label(on, &diff.label).clicked() {
                                self.objects_from = Some(diff.file.clone());
                            }
                        }
                    })
                    .response;
                let hint = i18n::t("piano-check-against-hint");
                if level < 2 {
                    let label = ui.label(t::muted(i18n::t("piano-check-against")));
                    widgets::describe(label, &hint, "");
                } else {
                    // The caption folded away; the picker says what it is on hover.
                    widgets::describe(picker, &hint, "");
                }
            }
        }
    }
}

pub(super) fn toggle(selection: &mut BTreeSet<NoteKey>, id: NoteKey) {
    if !selection.remove(&id) {
        selection.insert(id);
    }
}

/// The body when the selected channel isn't an instrument: it says so and lists the
/// instrument channels to pick from (keysounds.md §12.5). Returns whether an instrument
/// was picked.
pub(super) fn choose_channel(
    ui: &mut Ui,
    body: Rect,
    view: &ProjectView,
    timeline: &mut Timeline,
    emit: Emit<'_>,
) -> bool {
    ui.painter().rect_filled(body, 0, t::BASE);
    let instruments: Vec<&Channel> = view
        .project
        .channels
        .iter()
        .filter(|c| c.is_instrument())
        .collect();
    let mut inner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body.shrink(t::SPACE))
            .layout(Layout::top_down(Align::Min)),
    );
    let ui = &mut inner;
    if instruments.is_empty() {
        // D-115: an empty state you can act on, not only read.
        ui.label(t::display(i18n::t("piano-no-instruments"), t::TITLE_SIZE));
        widgets::help(ui, &i18n::t("piano-no-instruments-help"));
        ui.add_space(t::SMALL);
        ui.horizontal_wrapped(|ui| {
            channel_rack::kit_menu(
                ui,
                timeline.rack.library.as_deref(),
                None,
                &i18n::t("piano-new-from-kit"),
                emit,
            );
            channel_rack::soundfont_menu(
                ui,
                &timeline.rack.soundfonts,
                crate::editor::preset_picker::PresetFor::Channel(None),
                &i18n::t("piano-new-from-soundfont"),
                emit,
            );
            if ui
                .button((
                    t::icon(icons::FILE_ARROW_DOWN),
                    i18n::t("canvas-import-midi"),
                ))
                .clicked()
            {
                emit(Intent::Job(Job::ImportMidi(None)));
            }
        });
        ui.add_space(t::SMALL);
        widgets::help(ui, &i18n::t("piano-drag-kit-help"));
        return false;
    }
    ui.label(t::muted(i18n::t("piano-pick-instrument")));
    ui.add_space(t::SMALL);
    let mut picked = false;
    ui.horizontal_wrapped(|ui| {
        for channel in instruments {
            let button = ui.button((
                t::icon(icons::PIANO_KEYS).color(t::channel_color(&channel.color)),
                channel.name.as_str(),
            ));
            if button.clicked() {
                timeline.channel = Some(channel.id);
                timeline.editing_notes = true;
                picked = true;
                emit(Intent::SelectChannel(channel.id));
            }
        }
    });
    picked
}
