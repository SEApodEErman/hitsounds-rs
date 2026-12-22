//! The Difficulty review tab: what is empty, orphaned or merged in one difficulty.

use super::{Inspector, difficulty::diff_settings, empty, slider_bodies::selected_slider_bodies};
use crate::editor::{
    channel_rack::set_name,
    render_data::{Issue, IssueKind},
    ruler::timecode,
    timeline::{Timeline, edit, paint::issue_color, seek},
};
use crate::{
    app::Intent,
    i18n,
    shortcuts::{self, Shortcut},
    theme as t,
    views::Emit,
    widgets,
    worker::{Job, ProjectView},
};
use eframe::egui::{
    self, Align, Button, Color32, ComboBox, Label, Layout, RichText, ScrollArea, Sense, StrokeKind,
    Ui, vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{ChannelId, DiffProfile, Edit, HitKind, Ms, Override, TimeRange};

impl Inspector {
    pub(super) fn review(
        &mut self,
        ui: &mut Ui,
        view: &ProjectView,
        profile: &DiffProfile,
        timeline: &mut Timeline,
        ready: bool,
        emit: Emit<'_>,
    ) {
        ui.horizontal(|ui| {
            ui.add(Label::new(t::display(&profile.label, 16.0).color(t::DIFFICULTY)).truncate());
        });
        ui.horizontal_wrapped(|ui| {
            if profile.enabled {
                widgets::tag(ui, i18n::t("review-included"), t::MATCHED);
            } else {
                widgets::tag(ui, i18n::t("review-left-out"), t::DIM);
            }
        });
        if !view.available_diffs.contains(&profile.file) {
            ui.colored_label(t::WARNING, i18n::t("review-osu-missing"));
            // D-190: the difficulty can leave the project from its own panel too.
            let remove = ui.add_enabled(
                ready,
                Button::new((
                    t::icon(icons::TRASH).size(13.0).color(t::ERROR),
                    RichText::new(i18n::t("review-remove-this-difficulty")).color(t::ERROR),
                )),
            );
            if widgets::describe(remove, &i18n::t("review-remove-difficulty"), "").clicked() {
                edit(
                    emit,
                    Edit::RemoveDiff {
                        file: profile.file.clone(),
                    },
                );
            }
        }

        widgets::section(ui, &i18n::t("review-how-base-lands"), |ui| {
            let (mut matched, mut fallback, mut muted, mut empty) = (0, 0, 0, 0);
            let mut ticks = 0;
            if let Some(objects) = &view.layer.objects {
                for kind in &objects.edges {
                    match kind {
                        HitKind::Matched => matched += 1,
                        HitKind::Fallback => fallback += 1,
                        HitKind::Muted => muted += 1,
                        HitKind::Empty => empty += 1,
                    }
                }
                ticks = objects.ticks.iter().filter(|&&custom| custom).count();
            }
            let orphaned = view.layer.issue_groups[2].len();
            // D-158: a row whose count is a kind of issue filters the Issues list below.
            let mut filter = self.filter;
            ui.columns(2, |columns| {
                for (i, (mark, label, count, colour, what, kind)) in [
                    (
                        icons::CHECK,
                        i18n::t("review-matched"),
                        matched,
                        t::MATCHED,
                        i18n::t("review-matched-hint"),
                        None,
                    ),
                    (
                        icons::X,
                        i18n::t("review-empty"),
                        empty,
                        t::EMPTY_HIT,
                        i18n::t("review-empty-hint"),
                        Some(IssueKind::Empty),
                    ),
                    (
                        icons::CARET_RIGHT,
                        i18n::t("review-fallback"),
                        fallback,
                        t::FALLBACK,
                        i18n::t("review-fallback-hint"),
                        Some(IssueKind::Fallback),
                    ),
                    (
                        icons::DIAMOND,
                        i18n::t("review-orphaned"),
                        orphaned,
                        t::ORPHAN_HIT,
                        i18n::t("review-orphaned-hint"),
                        Some(IssueKind::Orphaned),
                    ),
                    (
                        icons::MINUS,
                        i18n::t("review-muted-ends"),
                        muted,
                        t::MUTED_HIT,
                        i18n::t("review-muted-ends-hint"),
                        None,
                    ),
                    (
                        icons::DOT,
                        i18n::t("review-custom-ticks"),
                        ticks,
                        t::TICK_HIT,
                        i18n::t("review-custom-ticks-hint"),
                        Some(IssueKind::Tick),
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let ui = &mut columns[i % 2];
                    let active = kind.is_some() && filter == kind;
                    let backdrop = ui.painter().add(egui::Shape::Noop);
                    let row = ui
                        .horizontal(|ui| {
                            ui.label(t::icon(mark).size(12.0).color(colour));
                            // The name gives way to the count: a half-width column is
                            // narrow, and one row too wide would widen the whole panel
                            // (§15.3).
                            let count_text = count.to_string();
                            let room = ui.available_width()
                                - widgets::text_width(
                                    ui,
                                    &count_text,
                                    egui::FontId::monospace(t::META_SIZE),
                                )
                                - ui.spacing().item_spacing.x;
                            ui.allocate_ui_with_layout(
                                vec2(room.max(0.0), ui.spacing().interact_size.y),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.add(
                                        Label::new(RichText::new(&label).color(if active {
                                            t::TEXT
                                        } else {
                                            t::MUTED
                                        }))
                                        .truncate(),
                                    );
                                },
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(t::meta(
                                    count_text,
                                    if count > 0 { t::TEXT } else { t::DIM },
                                ));
                            });
                        })
                        .response;
                    let Some(kind) = kind else {
                        widgets::describe(row, &what, "");
                        continue;
                    };
                    // A kind with nothing to show can't be filtered to, unless it is the
                    // filter in force, which the mapper may still want to clear.
                    let inert = count == 0 && !active;
                    let response = ui.interact(
                        row.rect.expand2(vec2(3.0, 1.0)),
                        // By position, not the localized label, so a language switch
                        // keeps the id (D-151).
                        ui.id().with(("review-stat", i)),
                        if inert {
                            Sense::hover()
                        } else {
                            Sense::click()
                        },
                    );
                    let enabled = ui.is_enabled() && !inert;
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Button,
                            enabled,
                            active,
                            i18n::tf("review-filter-to", &[("kind", label.as_str().into())]),
                        )
                    });
                    let rect = response.rect;
                    let shape = if active {
                        egui::Shape::rect_stroke(
                            rect,
                            t::SMALL,
                            t::stroke(colour),
                            StrokeKind::Inside,
                        )
                    } else {
                        egui::Shape::Noop
                    };
                    let fill = if active {
                        colour.gamma_multiply(0.16)
                    } else if response.hovered() {
                        t::HOVER
                    } else {
                        Color32::TRANSPARENT
                    };
                    ui.painter().set(
                        backdrop,
                        egui::Shape::Vec(vec![
                            egui::Shape::rect_filled(rect, t::SMALL, fill),
                            shape,
                        ]),
                    );
                    let response = if inert {
                        response
                    } else {
                        response.on_hover_cursor(egui::CursorIcon::PointingHand)
                    };
                    let key = if inert {
                        "review-stat-none"
                    } else if active {
                        "review-stat-clear"
                    } else {
                        "review-stat-filter"
                    };
                    let hint = i18n::tf(key, &[("what", what.as_str().into())]);
                    if widgets::describe(response, &hint, "").clicked() {
                        filter = if active { None } else { Some(kind) };
                    }
                }
            });
            self.filter = filter;
        });

        if !timeline.slider_bodies.is_empty() {
            selected_slider_bodies(ui, view, profile, timeline, ready, emit);
        }

        let issues = view.layer.issues.len();
        widgets::section(
            ui,
            &i18n::tf("review-issues", &[("count", issues.into())]),
            |ui| {
                if issues == 0 {
                    widgets::help(ui, &i18n::t("review-nothing-left"));
                    return;
                }
                widgets::help(ui, &i18n::t("review-issues-help"));
                ui.horizontal_wrapped(|ui| {
                    for (glyph, label, shortcut, backwards) in [
                        (
                            icons::ARROW_UP,
                            i18n::t("review-previous"),
                            shortcuts::label(Shortcut::PreviousIssue),
                            true,
                        ),
                        (
                            icons::ARROW_DOWN,
                            i18n::t("review-next"),
                            shortcuts::label(Shortcut::NextIssue),
                            false,
                        ),
                    ] {
                        let response =
                            ui.add_enabled(ready, Button::new((t::icon(glyph).size(13.0), label)));
                        if widgets::describe(
                            response,
                            &i18n::t(if backwards {
                                "editor-previous-issue"
                            } else {
                                "editor-next-issue"
                            }),
                            shortcut,
                        )
                        .clicked()
                        {
                            emit(Intent::StepIssue { backwards });
                        }
                    }
                    let shown = self
                        .filter
                        .map_or_else(|| i18n::t("review-all-kinds"), IssueKind::label);
                    // The filter goes under the buttons when its words don't fit beside
                    // them, as in a long translation in a narrow inspector (§15.3).
                    let needs = widgets::button_width(ui, &shown) + ui.spacing().icon_width;
                    if ui.available_size_before_wrap().x - 8.0 < needs {
                        ui.end_row();
                    }
                    ComboBox::from_id_salt("issue-filter")
                        .selected_text(shown)
                        .width(ui.available_size_before_wrap().x - 8.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.filter,
                                None,
                                i18n::t("review-all-kinds"),
                            );
                            for kind in IssueKind::ALL {
                                ui.selectable_value(&mut self.filter, Some(kind), kind.label());
                            }
                        });
                });
                let group = self.filter.map(|kind| {
                    let idx = IssueKind::ALL.iter().position(|&k| k == kind).unwrap_or(0);
                    view.layer.issue_groups[idx].as_slice()
                });
                let total = group.map_or(view.layer.issues.len(), |g| g.len());
                if total == 0 {
                    widgets::help(ui, &i18n::t("review-no-issues-of-kind"));
                    return;
                }
                egui::Frame::new()
                    .fill(t::INSET)
                    .stroke(t::stroke(t::EDGE))
                    .corner_radius(t::CONTROL_RADIUS)
                    .inner_margin(2)
                    .show(ui, |ui| {
                        ScrollArea::vertical()
                            .id_salt("issue-list")
                            .max_height(t::DIFF_VIEW_HEIGHT)
                            .auto_shrink([false, true])
                            .show_rows(ui, 22.0, total, |ui, range| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                for pos in range {
                                    let issue = match group {
                                        Some(indices) => view.layer.issues[indices[pos]],
                                        None => view.layer.issues[pos],
                                    };
                                    let colour = issue_color(issue.kind);
                                    let (bar, beat) =
                                        view.layer.grid.bar_beat(f64::from(issue.time));
                                    // The current issue is tinted in the difficulty colour, so the
                                    // list shows where N and Shift+N have taken you.
                                    let current = timeline.issue == Some(issue);
                                    let response = ui.add_enabled(
                                        ready,
                                        Button::new((
                                            t::icon(issue_mark(issue)).size(12.0).color(colour),
                                            t::meta(timecode(f64::from(issue.time)), t::TEXT),
                                            RichText::new(issue.kind.label())
                                                .size(12.0)
                                                .color(t::MUTED),
                                        ))
                                        .right_text(t::meta(format!("{bar}:{beat}"), t::DIM))
                                        .fill(if current {
                                            t::DIFFICULTY.gamma_multiply(0.2)
                                        } else {
                                            Color32::TRANSPARENT
                                        })
                                        .frame_when_inactive(current)
                                        .min_size(vec2(ui.available_width(), 22.0)),
                                    );
                                    let response =
                                        match view.layer.merges.get(&(issue.time, issue.channel)) {
                                            Some(merge) if issue.kind == IssueKind::SetsMerged => {
                                                response.on_hover_text(merge.describe())
                                            }
                                            _ => response,
                                        };
                                    if response.clicked() {
                                        timeline.select_issue(view, issue, emit);
                                    }
                                }
                            });
                    });
            },
        );

        if let Some(target) = timeline.object
            && let Some(objects) = &view.layer.objects
            && let Some(time) = objects.time(target)
        {
            let kind = match target {
                hs_core::Target::Edge(i) => {
                    crate::editor::edge_name(objects.timeline.edges[i].kind)
                }
                hs_core::Target::Tick(_) => i18n::t("edge-slider-tick"),
            };
            ui.add_space(t::SMALL);
            ui.horizontal_wrapped(|ui| {
                ui.label(t::muted(i18n::t("review-selected-object")));
                ui.label(t::meta(
                    format!("{kind}  {}", timecode(f64::from(time))),
                    t::DIFFICULTY,
                ));
            });
            widgets::help(ui, &i18n::t("review-selected-object-help"));
        }

        ui.add_enabled_ui(ready, |ui| {
            widgets::section(ui, &i18n::t("review-rules"), |ui| {
                diff_settings(ui, view, profile, emit)
            });
            widgets::section(
                ui,
                &i18n::tf(
                    "review-changes",
                    &[("count", profile.overrides.len().into())],
                ),
                |ui| {
                    if profile.overrides.is_empty() {
                        widgets::help(ui, &i18n::t("review-no-changes"));
                    } else {
                        egui::Frame::new()
                            .fill(t::INSET)
                            .stroke(t::stroke(t::EDGE))
                            .corner_radius(t::CONTROL_RADIUS)
                            .inner_margin(2)
                            .show(ui, |ui| {
                                ScrollArea::vertical()
                                    .id_salt("override-list")
                                    .max_height(t::DIFF_VIEW_HEIGHT)
                                    .auto_shrink([false, true])
                                    .show_rows(ui, 22.0, profile.overrides.len(), |ui, range| {
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        for index in range {
                                            let value = &profile.overrides[index];
                                            ui.push_id(index, |ui| {
                                                let (label, time) = override_label(view, value);
                                                ui.horizontal(|ui| {
                                                    let width = ui.available_width()
                                                        - t::CONTROL_HEIGHT
                                                        - t::GAP;
                                                    let jump = ui.add(
                                                        Button::new(
                                                            RichText::new(label).size(12.0),
                                                        )
                                                        .frame_when_inactive(false)
                                                        .truncate()
                                                        .min_size(vec2(width.max(60.0), 22.0)),
                                                    );
                                                    if widgets::describe(
                                                        jump,
                                                        &i18n::t("review-jump-to-change"),
                                                        "",
                                                    )
                                                    .clicked()
                                                    {
                                                        timeline.jump(view, time);
                                                        seek(emit, f64::from(time));
                                                    }
                                                    if t::icon_button(
                                                        ui,
                                                        icons::X,
                                                        &i18n::t("review-undo-change"),
                                                    )
                                                    .clicked()
                                                    {
                                                        edit(
                                                            emit,
                                                            Edit::RemoveOverride {
                                                                file: profile.file.clone(),
                                                                index,
                                                            },
                                                        );
                                                    }
                                                });
                                            });
                                        }
                                    });
                            });
                    }
                },
            );
        });
    }
}

/// The Difficulty tab on the base layer: explain the model and offer the way in.
pub(super) fn pick_difficulty(ui: &mut Ui, view: &ProjectView, ready: bool, emit: Emit<'_>) {
    empty(
        ui,
        &i18n::t("review-on-base"),
        &i18n::t("review-on-base-detail"),
    );
    if view.project.diffs.is_empty() {
        widgets::help(ui, &i18n::t("review-no-difficulties"));
    }
    for diff in &view.project.diffs {
        let exists = view.available_diffs.contains(&diff.file);
        ui.horizontal(|ui| {
            let response = ui.add_enabled(
                ready && exists,
                Button::new(RichText::new(&diff.label).color(t::DIFFICULTY))
                    .truncate()
                    .min_size(vec2(
                        ui.available_width() - if exists { 76.0 } else { 104.0 },
                        t::CONTROL_HEIGHT,
                    )),
            );
            if response.clicked() {
                emit(Intent::Job(Job::SelectLayer(Some(diff.file.clone()))));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // D-173: a difficulty whose .osu left the mapset can leave the project.
                if !exists
                    && ui
                        .add_enabled_ui(ready, |ui| {
                            t::icon_button(ui, icons::TRASH, &i18n::t("review-remove-difficulty"))
                        })
                        .inner
                        .clicked()
                {
                    edit(
                        emit,
                        Edit::RemoveDiff {
                            file: diff.file.clone(),
                        },
                    );
                }
                match view.layer.badges.get(&diff.file).copied() {
                    _ if !exists => widgets::tag(ui, i18n::t("review-badge-missing"), t::WARNING),
                    Some(0) => widgets::tag(ui, i18n::t("review-badge-clear"), t::MATCHED),
                    Some(count) => widgets::tag(
                        ui,
                        i18n::tf("review-badge-issues", &[("count", count.into())]),
                        t::EMPTY_HIT,
                    ),
                    None => widgets::tag(ui, i18n::t("review-badge-not-checked"), t::DIM),
                };
            });
        });
    }
}

fn issue_mark(issue: Issue) -> &'static str {
    match issue.kind {
        IssueKind::Empty => icons::X,
        IssueKind::Fallback => icons::CARET_RIGHT,
        IssueKind::Orphaned => icons::DIAMOND,
        IssueKind::Tick => icons::DOT,
        IssueKind::MissingKey => icons::PIANO_KEYS,
        IssueKind::CutShort => icons::SCISSORS,
        IssueKind::SetsMerged => icons::STACK,
    }
}

fn override_label(view: &ProjectView, value: &Override) -> (String, Ms) {
    let name = |id: ChannelId| {
        view.layer
            .rows
            .get(&id)
            .and_then(|&row| view.project.channels.get(row))
            .map_or_else(
                || i18n::t("change-removed-channel"),
                |channel| channel.name.clone(),
            )
    };
    let at = |time: Ms| timecode(f64::from(time));
    let span = |range: &Option<TimeRange>| {
        range.map_or_else(
            || i18n::t("change-whole-difficulty"),
            |range| {
                i18n::tf(
                    "change-span",
                    &[
                        ("start", at(range.start).into()),
                        ("end", at(range.end).into()),
                    ],
                )
            },
        )
    };
    let slider_file = |s: &Option<hs_core::SliderSample>| match s {
        Some(hs_core::SliderSample::File { path, .. }) => Some(path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )),
        Some(hs_core::SliderSample::Silent) => Some(i18n::t("canvas-body-silent")),
        Some(hs_core::SliderSample::SkinDefault) => Some(i18n::t("canvas-body-skin")),
        None => None,
    };
    match value {
        Override::AddEvent { channel, time } => (
            i18n::tf(
                "change-added",
                &[
                    ("channel", name(*channel).into()),
                    ("time", at(*time).into()),
                ],
            ),
            *time,
        ),
        Override::RemoveEvent { channel, time } => (
            i18n::tf(
                "change-removed",
                &[
                    ("channel", name(*channel).into()),
                    ("time", at(*time).into()),
                ],
            ),
            *time,
        ),
        Override::MuteChannel { channel, range } => (
            i18n::tf(
                "change-muted",
                &[
                    ("channel", name(*channel).into()),
                    ("span", span(range).into()),
                ],
            ),
            range.map_or(0, |range| range.start),
        ),
        Override::ReplaceChannel { from, to, range } => (
            i18n::tf(
                "change-replaced",
                &[
                    ("channel", name(*from).into()),
                    ("other", name(*to).into()),
                    ("span", span(range).into()),
                ],
            ),
            range.map_or(0, |range| range.start),
        ),
        Override::SliderBody {
            slider_time,
            sample_set,
            whistle,
            slide,
            whistle_sample,
        } => {
            let mut details = Vec::new();
            if let Some(s) = slider_file(slide) {
                details.push(s);
            }
            if *whistle && let Some(w) = slider_file(whistle_sample) {
                details.push(i18n::tf("change-body-whistle-file", &[("file", w.into())]));
            }
            let args = [
                ("set", set_name(*sample_set).into()),
                (
                    "sounds",
                    if *whistle { "slide-whistle" } else { "slide" }.into(),
                ),
                ("files", crate::notice_text::list(&details).into()),
                ("time", at(*slider_time).into()),
            ];
            let key = if details.is_empty() {
                "change-slider-body"
            } else {
                "change-slider-body-files"
            };
            (i18n::tf(key, &args), *slider_time)
        }
    }
}
