//! Linked pattern clips on the Base layer (D-181, D-206): the Clips strip over the
//! lanes, where clips are stamped, painted, selected, moved, cloned, trimmed, stretched
//! and opened; the pattern editor, where a step changes every clip of the pattern at
//! once; and Edit in place, where a clip's first repeat is edited on the Base lanes.

use super::ruler::DIVISORS;
use super::timeline::{Canvas, Tool, Viewport, edit};
use crate::{
    i18n, shortcuts, theme as t,
    views::Emit,
    widgets::{self, Hint},
    worker::ProjectView,
};
use eframe::egui::{self, CursorIcon, Rect, RichText, Ui, WidgetInfo, WidgetType};
use hs_core::{ChannelId, Clip, ClipId, Edit, Ms, Pattern, PatternId, pattern::TICKS_PER_BEAT};
use std::collections::BTreeSet;

mod clip_commands;
mod clip_gestures;
mod clip_layout;
mod in_place;
mod paint_clips;
mod pattern_edits;
mod step_editor;
use clip_commands::Copied;
use clip_gestures::{Drag, Grip, Stroke, Sweep};
#[cfg(test)]
pub(crate) use clip_layout::pack_rows;
pub(crate) use clip_layout::{overlaps, pattern_color, strip_height, strip_shown};
pub(super) use in_place::guard_edit;
#[cfg(test)]
pub(crate) use in_place::{InPlace, in_place_edit};
pub(crate) use in_place::{ghost_steps, guard, in_place_span, owner};
pub(crate) use paint_clips::PILL_WIDTH;
#[cfg(test)]
pub(crate) use pattern_edits::{doubled_pattern, relaid};
pub(crate) use pattern_edits::{duplicate_pattern, from_selection, new_pattern};
#[cfg(test)]
pub(crate) use step_editor::{CELL, MAX_BEATS};

/// What a right-click on the strip found: a clip, or a time on empty strip.
#[derive(Clone, Copy)]
enum Menu {
    Clip(ClipId),
    Empty(Ms),
}

/// The Clips strip and the pattern editor's state, part of the timeline (D-181).
#[derive(Default)]
pub(crate) struct Clips {
    /// The clip clicked last, which the hover line and the menus speak of.
    pub selected: Option<ClipId>,
    /// Every selected clip (D-206), `selected` among them.
    pub selection: BTreeSet<ClipId>,
    /// The pattern a stamp or a paint lays (D-206): the brush.
    pub active: Option<PatternId>,
    /// The clip whose first repeat is edited on the lanes (D-206).
    pub in_place: Option<ClipId>,
    /// The pattern looping in preview and the beat it is on (D-206), from the session.
    pub looping: Option<(PatternId, f64)>,
    /// The strip owns the keyboard's selection: clicked last, and not the lanes since
    /// (D-206). Copy, cut and paste go to clips then.
    pub focused: bool,
    /// The strip as last drawn.
    pub strip: Option<Rect>,
    /// The playhead, for loops and pastes started from the strip's windows.
    playhead: f64,
    /// A time for the timeline to bring into view, such as a clip opened in place.
    pub reveal: Option<Ms>,
    clipboard: Vec<Copied>,
    /// D-204: hold Follow from the press, before egui reports a drag.
    pub(super) held: bool,
    drag: Option<Drag>,
    sweep: Option<Sweep>,
    menu: Option<Menu>,
    /// The pattern open in the pattern editor, and the snap its grid shows.
    pub editing: Option<(PatternId, u32)>,
    /// A pattern just asked for, opened in the editor once the project has it (D-183).
    pub opening: Option<PatternId>,
    /// A drag across the pattern editor's cells (D-183).
    stroke: Stroke,
    /// A channel to hear once the step edit that lit it has gone. The app runs one job
    /// at a time, so a preview sent with the edit would make it drop the edit.
    audition: Option<ChannelId>,
}

impl Clips {
    /// Opens a pattern in the pattern editor, at a snap fine enough for every step.
    pub fn open(&mut self, pattern: &Pattern) {
        let fits = |d: u32| {
            pattern
                .steps
                .iter()
                .all(|s| s.at % (TICKS_PER_BEAT / d) == 0)
        };
        let divisor = DIVISORS
            .iter()
            .copied()
            .filter(|&d| d >= 4)
            .find(|&d| fits(d))
            .unwrap_or(16);
        self.editing = Some((pattern.id, divisor));
        self.active = Some(pattern.id);
    }

    /// Selects one clip alone.
    pub fn select_only(&mut self, id: ClipId) {
        self.selected = Some(id);
        self.selection = [id].into();
        self.focused = true;
    }

    /// Adds a clip to the selection or takes it out (D-206), as Ctrl+click does on
    /// the lanes.
    pub fn toggle(&mut self, id: ClipId) {
        self.focused = true;
        if self.selection.remove(&id) {
            if self.selected == Some(id) {
                self.selected = self.selection.iter().next_back().copied();
            }
        } else {
            self.selection.insert(id);
            self.selected = Some(id);
        }
    }

    /// Lets go of every clip.
    pub fn deselect(&mut self) {
        self.selected = None;
        self.selection.clear();
    }

    /// A press on the lanes: the lanes own the selection from now on (D-183, D-206).
    pub fn release(&mut self) {
        self.deselect();
        self.focused = false;
    }

    /// Whether anything is selected on the strip.
    pub fn has_selection(&self) -> bool {
        !self.selection.is_empty()
    }

    /// Forgets clips and patterns that are gone.
    pub fn adopt(&mut self, view: &ProjectView) {
        if let Some(id) = self.opening {
            if let Some(pattern) = view.project.pattern(id) {
                let pattern = pattern.clone();
                self.open(&pattern);
                self.opening = None;
            } else if view.project.next_pattern_id > id {
                // Made and gone again before it showed.
                self.opening = None;
            }
        }
        self.selection.retain(|&id| view.project.clip(id).is_some());
        if self
            .selected
            .is_some_and(|id| view.project.clip(id).is_none())
        {
            self.selected = self.selection.iter().next_back().copied();
        }
        if let Some(id) = self.selected {
            self.selection.insert(id);
        }
        if self
            .active
            .is_none_or(|id| view.project.pattern(id).is_none())
        {
            self.active = view.project.patterns.first().map(|p| p.id);
        }
        // D-181: patterns are Base only, so a difficulty layer closes the editor and
        // ends a drag, which would otherwise lay Base hits on that layer's grid.
        let base = view.layer.file.is_none();
        if !base
            || self
                .editing
                .is_some_and(|(id, _)| view.project.pattern(id).is_none())
        {
            self.editing = None;
        }
        if !base
            || self
                .drag
                .as_ref()
                .is_some_and(|d| d.ids.iter().any(|&id| view.project.clip(id).is_none()))
        {
            self.drag = None;
        }
        if !base {
            self.sweep = None;
            self.deselect();
        }
        // D-206: Edit in place ends on a difficulty layer, or once its clip is gone.
        if !base
            || self
                .in_place
                .is_some_and(|id| view.project.clip(id).is_none())
        {
            self.in_place = None;
        }
    }

    /// Draws the strip and handles its clicks, drags and menus.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        canvas: &Canvas<'_>,
        response: Option<egui::Response>,
        viewport: Viewport,
        (divisor, tool): (u32, Tool),
        emit: Emit<'_>,
    ) -> bool {
        let g = canvas.geometry;
        let view = canvas.view;
        let strip = g.clips;
        self.playhead = canvas.clock.position_ms;
        let Some(response) = response else {
            return false;
        };
        let pointer = response.interact_pointer_pos().or(response.hover_pos());
        let under = pointer.and_then(|p| self.at(view, viewport, g.plot, strip, p));
        let modifiers = ui.input(|i| i.modifiers);
        let grid = &view.layer.grid;
        if let Some(point) = pointer {
            if let Some(drag) = self.drag.as_mut() {
                drag.to_ms = viewport.time(g.plot, point.x);
            }
            match self.sweep.as_mut() {
                Some(Sweep::Box { to, .. }) => *to = point,
                Some(Sweep::Paint { to, .. }) => *to = viewport.time(g.plot, point.x),
                None => {}
            }
        }
        if response.drag_stopped() {
            self.finish_drag(view, divisor, emit);
            self.finish_sweep(view, viewport, g.plot, strip, emit);
        }
        if response.clicked() {
            self.focused = true;
            match under {
                Some((id, _)) if tool == Tool::Delete => {
                    edit(
                        emit,
                        Edit::RemoveClip {
                            id,
                            keep_hits: false,
                        },
                    );
                    self.deselect();
                }
                Some((id, _)) if modifiers.command => self.toggle(id),
                Some((id, _)) => self.select_only(id),
                // D-206: Draw and Paint stamp the active pattern on empty strip.
                None if matches!(tool, Tool::Draw | Tool::Paint) && !modifiers.command => {
                    if let Some(point) = pointer {
                        let at = grid.snap(viewport.time(g.plot, point.x), divisor);
                        self.stamp(view, at, 1, emit);
                    }
                }
                None => self.deselect(),
            }
            // Delete and Escape reach the timeline's keys from here (D-183).
            ui.memory_mut(|m| m.request_focus(super::timeline::surface_id()));
        }
        // Ctrl+clicks in a row pick clips rather than open them.
        if response.double_clicked()
            && tool != Tool::Delete
            && !modifiers.command
            && let Some((id, _)) = under
            && let Some(pattern) = view
                .project
                .clip(id)
                .and_then(|c| view.project.pattern(c.pattern))
        {
            self.open(pattern);
        }
        if response.secondary_clicked()
            && let Some(point) = pointer
        {
            ui.memory_mut(|m| m.request_focus(super::timeline::surface_id()));
            self.focused = true;
            self.menu = Some(match under {
                Some((id, _)) => {
                    if !self.selection.contains(&id) {
                        self.select_only(id);
                    }
                    self.selected = Some(id);
                    Menu::Clip(id)
                }
                None => Menu::Empty(grid.snap(viewport.time(g.plot, point.x), divisor)),
            });
        }
        if let Some(menu) = self.menu {
            response.context_menu(|ui| self.menu(ui, view, menu, emit));
        }
        self.paint(ui, canvas, viewport, divisor, under);
        if let Some((id, grip)) = under {
            ui.ctx().set_cursor_icon(if tool == Tool::Delete {
                CursorIcon::NotAllowed
            } else if grip != Grip::Body {
                CursorIcon::ResizeHorizontal
            } else if self.drag.is_some() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            });
            if let Some((clip, pattern)) = view
                .project
                .clip(id)
                .and_then(|c| Some((c, view.project.pattern(c.pattern)?)))
            {
                let overlapping = overlaps(&view.project.clips)
                    .iter()
                    .any(|&(start, end)| start < clip.end && clip.start < end);
                let key = if overlapping {
                    "clips-clip-overlap-hint"
                } else {
                    "clips-clip-hint"
                };
                widgets::hint(
                    ui.ctx(),
                    Hint::new(i18n::tf(key, &[("pattern", pattern.name.as_str().into())]))
                        .key(i18n::t("key-drag"), i18n::t("clips-do-move"))
                        .key(shortcuts::t("key-ctrl-click"), i18n::t("clips-do-toggle"))
                        .key(shortcuts::t("key-shift-drag"), i18n::t("clips-do-clone"))
                        .key(i18n::t("key-double-click"), i18n::t("clips-do-edit"))
                        .key(i18n::t("key-right-click"), i18n::t("rail-do-menu")),
                );
            }
        } else if response.hovered() {
            let hint = Hint::new(i18n::t("clips-strip-hint"));
            let hint = match tool {
                Tool::Draw => hint.key(i18n::t("key-click"), i18n::t("clips-do-stamp")),
                Tool::Paint => hint.key(i18n::t("key-drag"), i18n::t("clips-do-paint")),
                _ => hint.key(i18n::t("key-drag"), i18n::t("clips-do-box")),
            };
            widgets::hint(
                ui.ctx(),
                hint.key(i18n::t("key-right-click"), i18n::t("clips-do-place")),
            );
        }
        response.clicked() || response.drag_started() || response.secondary_clicked()
    }

    fn menu(&mut self, ui: &mut Ui, view: &ProjectView, menu: Menu, emit: Emit<'_>) {
        ui.set_min_width(t::MENU_WIDTH - 40.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        match menu {
            Menu::Clip(id) => {
                let Some(clip) = view.project.clip(id) else {
                    return;
                };
                let Some(pattern) = view.project.pattern(clip.pattern) else {
                    return;
                };
                if ui.button(i18n::t("clips-edit-pattern")).clicked() {
                    self.open(pattern);
                    ui.close();
                }
                // D-206: the clip's first repeat, edited on the lanes themselves.
                if ui.button(i18n::t("clips-edit-in-place")).clicked() {
                    self.edit_in_place(view, id);
                    ui.close();
                }
                if widgets::describe(
                    ui.button(i18n::t("clips-duplicate")),
                    "",
                    shortcuts::label(shortcuts::Shortcut::DuplicateClip),
                )
                .clicked()
                {
                    // Copies right after the selection, as long (D-206).
                    self.duplicate(view, emit);
                    ui.close();
                }
                // D-183: a pattern with one clip is already unique.
                let siblings = view
                    .project
                    .clips
                    .iter()
                    .filter(|c| c.pattern == pattern.id)
                    .count();
                if siblings > 1 && ui.button(i18n::t("clips-make-unique")).clicked() {
                    // Its own copy of the pattern, so editing it changes only this clip.
                    let name = i18n::tf(
                        "clips-copy-name",
                        &[("pattern", pattern.name.as_str().into())],
                    );
                    let unique = Pattern {
                        id: 0,
                        name,
                        ..pattern.clone()
                    };
                    // D-181: the clip keeps its hits as they are, lane exceptions included,
                    // until the new pattern's first edit lays it again.
                    let hits = clip.hits.clone();
                    edit(
                        emit,
                        Edit::Batch {
                            edits: vec![
                                Edit::RemoveClip {
                                    id,
                                    keep_hits: false,
                                },
                                Edit::PutPattern {
                                    pattern: unique,
                                    clips: vec![Clip {
                                        id: 0,
                                        pattern: 0,
                                        hits,
                                        ..clip.clone()
                                    }],
                                },
                            ],
                        },
                    );
                    ui.close();
                }
                ui.separator();
                if widgets::describe(
                    ui.button(i18n::t("clips-unlink")),
                    &i18n::t("clips-unlink-hint"),
                    "",
                )
                .clicked()
                {
                    if self.selection.contains(&id) {
                        self.remove_selected(true, emit);
                    } else {
                        edit(
                            emit,
                            Edit::RemoveClip {
                                id,
                                keep_hits: true,
                            },
                        );
                    }
                    ui.close();
                }
                if ui
                    .button(RichText::new(i18n::t("clips-delete")).color(t::ERROR))
                    .clicked()
                {
                    if self.selection.contains(&id) {
                        self.delete_selected(emit);
                    } else {
                        edit(
                            emit,
                            Edit::RemoveClip {
                                id,
                                keep_hits: false,
                            },
                        );
                    }
                    ui.close();
                }
            }
            Menu::Empty(at) => {
                // D-183: a pattern no clip uses can still be opened or deleted here.
                let unused: Vec<&Pattern> = view
                    .project
                    .patterns
                    .iter()
                    .filter(|p| view.project.clips.iter().all(|c| c.pattern != p.id))
                    .collect();
                if !unused.is_empty() {
                    ui.label(t::meta(i18n::t("clips-unused"), t::MUTED));
                    for pattern in unused {
                        ui.horizontal(|ui| {
                            let edit_label = i18n::tf(
                                "clips-edit-named",
                                &[("pattern", pattern.name.as_str().into())],
                            );
                            if ui.button(edit_label).clicked() {
                                self.open(pattern);
                                ui.close();
                            }
                            let delete = ui.add(egui::Button::new(
                                t::icon(egui_phosphor::regular::TRASH)
                                    .size(13.0)
                                    .color(t::ERROR),
                            ));
                            let label = i18n::tf(
                                "clips-delete-named",
                                &[("pattern", pattern.name.as_str().into())],
                            );
                            delete.widget_info(|| {
                                WidgetInfo::labeled(WidgetType::Button, true, &label)
                            });
                            if widgets::describe(delete, &label, "").clicked() {
                                edit(emit, Edit::RemovePattern { id: pattern.id });
                                ui.close();
                            }
                        });
                    }
                    ui.separator();
                }
                if self.owns_paste()
                    && widgets::describe(
                        ui.button(i18n::t("clips-paste-here")),
                        "",
                        shortcuts::paste_label(),
                    )
                    .clicked()
                {
                    self.paste(view, at, emit);
                    ui.close();
                }
                ui.label(t::meta(i18n::t("clips-place"), t::MUTED));
                for pattern in &view.project.patterns {
                    if ui.button(&pattern.name).clicked() {
                        self.active = Some(pattern.id);
                        self.stamp(view, at, 1, emit);
                        ui.close();
                    }
                }
            }
        }
    }
}
