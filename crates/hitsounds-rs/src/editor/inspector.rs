//! The right dock: Channel settings and the per-difficulty review (D-61).
//!
//! Every field applies on change as one undo step (D-43). Rows are a label on the left
//! and a control on the right, grouped under plain section titles.

use super::{
    Act, Panel,
    canvas::{Timeline, edit, seek},
    grid::timecode,
    model::{Issue, IssueKind},
    paint::issue_color,
    rail::{DragItem, SETS, sample_name, set_name, slot_file, slot_matrix, soundfont_menu},
};
use crate::{
    app::Intent,
    i18n,
    keys::{self, Action},
    theme as t,
    views::Emit,
    widgets::{self, Segment},
    worker::{Job, ProjectView, SoundFonts},
};
use eframe::egui::{
    self, Align, Button, Color32, ComboBox, DragValue, Key, Label, Layout, Response, RichText,
    ScrollArea, Sense, Slider, StrokeKind, TextEdit, Ui, vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{
    Channel, ChannelId, ChannelProps, DiffProfile, DiffProps, Edit, HitKind, InstrumentSource, Ms,
    Override, SampleSource, Stacked, TickPolicy, TimeRange,
    instrument::{Kit, MiddleC, SoundFontPreset, VariantRule},
};
use osu_format::SampleSet;

mod shaping;
pub(super) use shaping::close_expanded;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    Channel,
    Review,
    /// The MIDI import, only while one is pending (§12.9).
    Midi,
    /// The hitsound import, only while one is pending (§13.5).
    Hitsounds,
}

#[derive(Default)]
pub struct Inspector {
    pub tab: Tab,
    /// The names of the saved MIDI mappings in App settings (§12.9).
    pub midi_maps: Vec<String>,
    pub(super) filter: Option<IssueKind>,
}

const SWATCHES: [&str; 10] = [
    "#ED8B8F", "#F2BD76", "#E8DC7A", "#79D6A6", "#9ED4D8", "#7FB9F8", "#A6A8F5", "#C4A1F2",
    "#E7A8D5", "#B8B8BE",
];

impl Inspector {
    /// Draws the dock. Returns true when its close button was pressed.
    #[allow(clippy::too_many_arguments)] // Frame inputs are passed flat, as in the other views.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        view: &ProjectView,
        soundfonts: &SoundFonts,
        timeline: &mut Timeline,
        clock: &hs_session::Clock,
        ready: bool,
        emit: Emit<'_>,
    ) -> bool {
        let mut close = false;
        if (self.tab == Tab::Midi && view.import.is_none())
            || (self.tab == Tab::Hitsounds && view.hs_import.is_none())
        {
            self.tab = Tab::Channel;
        }
        ui.horizontal(|ui| {
            let words = [
                (
                    i18n::t("inspector-tab-channel"),
                    i18n::t("panel-summary-channel"),
                ),
                (
                    i18n::t("inspector-tab-difficulty"),
                    i18n::t("panel-summary-review"),
                ),
                (
                    i18n::t("inspector-tab-midi"),
                    i18n::t("inspector-tab-midi-hint"),
                ),
                (
                    i18n::t("inspector-tab-import"),
                    i18n::t("inspector-tab-import-hint"),
                ),
            ];
            let mut tabs = vec![
                Segment {
                    value: Tab::Channel,
                    icon: icons::SLIDERS_HORIZONTAL,
                    label: &words[0].0,
                    hint: &words[0].1,
                    shortcut: Panel::Channel.shortcut(),
                    enabled: true,
                },
                Segment {
                    value: Tab::Review,
                    icon: icons::LIST_CHECKS,
                    label: &words[1].0,
                    hint: &words[1].1,
                    shortcut: Panel::Review.shortcut(),
                    enabled: true,
                },
            ];
            if view.import.is_some() {
                tabs.push(Segment {
                    value: Tab::Midi,
                    icon: icons::FILE_AUDIO,
                    label: &words[2].0,
                    hint: &words[2].1,
                    shortcut: "",
                    enabled: true,
                });
            }
            if view.hs_import.is_some() {
                tabs.push(Segment {
                    value: Tab::Hitsounds,
                    icon: icons::FILE_ARROW_DOWN,
                    label: &words[3].0,
                    hint: &words[3].1,
                    shortcut: "",
                    enabled: true,
                });
            }
            let picked = widgets::segmented(ui, self.tab, &tabs, true);
            if let Some(tab) = picked {
                self.tab = tab;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                close = t::icon_button(ui, icons::X, &i18n::t("editor-hide-panel")).clicked();
            });
        });
        ui.add_space(t::SMALL);
        // D-118: the import tab keeps its actions pinned under its own scroll area.
        if self.tab == Tab::Midi {
            if let Some(import) = &view.import {
                super::midi::show(
                    ui,
                    view,
                    import,
                    soundfonts,
                    timeline.rail.library.as_deref(),
                    &self.midi_maps,
                    clock,
                    ready,
                    emit,
                );
            }
            return close;
        }
        if self.tab == Tab::Hitsounds {
            if let Some(import) = &view.hs_import {
                super::hs_import::show(ui, view, import, ready, emit);
            }
            return close;
        }
        // egui's floating bar takes no width, so once the panel scrolls it would cover
        // the right-aligned counts and values; keep its full width clear instead.
        let scroll = &mut ui.spacing_mut().scroll;
        scroll.floating_allocated_width = scroll.bar_width;
        // D-118: each tab keeps its own scroll position, so a tab never opens part-way
        // down because another was scrolled.
        ScrollArea::vertical()
            .id_salt(("inspector-scroll", self.tab))
            .auto_shrink([false, false])
            .show(ui, |ui| match self.tab {
                Tab::Channel => {
                    if let Some(channel) = timeline.channel.and_then(|id| view.project.channel(id))
                    {
                        let library = timeline.rail.library.as_deref();
                        let level_open = timeline.level == Some(channel.id);
                        ui.add_enabled_ui(ready, |ui| {
                            channel_settings(
                                ui, view, soundfonts, library, channel, level_open, emit,
                            )
                        });
                    } else {
                        empty(
                            ui,
                            &i18n::t("inspector-no-channel"),
                            &i18n::t("inspector-no-channel-detail"),
                        );
                        if ui
                            .add_enabled(
                                ready,
                                Button::new((
                                    t::icon(icons::PLUS),
                                    i18n::t("inspector-add-channel"),
                                )),
                            )
                            .clicked()
                        {
                            emit(Intent::Job(Job::AddChannel));
                        }
                    }
                }
                Tab::Review => {
                    if let Some(diff) = view
                        .layer
                        .file
                        .as_deref()
                        .and_then(|f| view.project.diff(f))
                    {
                        self.review(ui, view, diff, timeline, ready, emit);
                    } else {
                        pick_difficulty(ui, view, ready, emit);
                    }
                }
                Tab::Midi | Tab::Hitsounds => {}
            });
        close
    }

    fn review(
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
                            keys::label(Action::PreviousIssue),
                            true,
                        ),
                        (
                            icons::ARROW_DOWN,
                            i18n::t("review-next"),
                            keys::label(Action::NextIssue),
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
                hs_core::Target::Edge(i) => super::edge_name(objects.timeline.edges[i].kind),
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

fn empty(ui: &mut Ui, title: &str, body: &str) {
    ui.add_space(t::GAP);
    ui.label(t::display(title, t::TITLE_SIZE));
    widgets::help(ui, body);
    ui.add_space(t::GAP);
}

/// The Difficulty tab on the base layer: explain the model and offer the way in.
fn pick_difficulty(ui: &mut Ui, view: &ProjectView, ready: bool, emit: Emit<'_>) {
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

#[allow(clippy::too_many_arguments)] // Frame inputs are passed flat, as in the other views.
fn channel_settings(
    ui: &mut Ui,
    view: &ProjectView,
    soundfonts: &SoundFonts,
    library: Option<&hs_session::library::Libraries>,
    channel: &Channel,
    level_open: bool,
    emit: Emit<'_>,
) {
    ui.push_id(channel.id, |ui| {
        let original = ChannelProps::from(channel);
        let mut props = original.clone();
        let colour = t::channel_color(&channel.color);
        ui.horizontal(|ui| {
            let (swatch, _) = ui.allocate_exact_size(vec2(6.0, 20.0), Sense::hover());
            ui.painter().rect_filled(swatch, 2, colour);
            ui.add(Label::new(t::display(&channel.name, 16.0)).truncate());
        });

        if channel.is_instrument() {
            instrument_sound(ui, view, soundfonts, library, channel, &mut props, emit);
        } else {
            sample_section(ui, view, channel, &mut props, emit);
        }

        widgets::section(ui, &i18n::t("channel-hitsound-in-osu"), |ui| {
            slot_matrix(ui, &view.project.channels, channel, emit);
            ui.add_space(2.0);
            widgets::help(
                ui,
                &i18n::tf(
                    "channel-exports-as",
                    &[(
                        "file",
                        slot_file(channel.sample_set, channel.hitsound).into(),
                    )],
                ),
            );
        });

        stacked_section(ui, view, channel, &mut props);

        widgets::section(ui, &i18n::t("channel-level"), |ui| {
            widgets::field(ui, &i18n::t("channel-volume"), |ui| {
                let percent = (props.volume * 100.0).round() as u32;
                if let Some(value) = committed(ui, "volume", percent, |ui, value| {
                    widgets::fill_percent_slider(ui);
                    ui.add(Slider::new(value, 0..=100).suffix("%"))
                }) {
                    props.volume = value as f32 / 100.0;
                }
            });
            level_curve(ui, view, channel, level_open, emit);
            widgets::field(ui, &i18n::t("channel-listening"), |ui| {
                let mut muted = channel.muted;
                let mut solo = channel.solo;
                let mute = ui.add(Button::selectable(muted, i18n::t("channel-mute")));
                if mute.clicked() {
                    muted = !muted;
                }
                let solo_button = ui.add(Button::selectable(solo, i18n::t("channel-solo")));
                if solo_button.clicked() {
                    solo = !solo;
                }
                if muted != channel.muted || solo != channel.solo {
                    edit(
                        emit,
                        Edit::SetMonitor {
                            id: channel.id,
                            muted,
                            solo,
                        },
                    );
                }
            });
            widgets::help(ui, &i18n::t("channel-listening-help"));
        });

        widgets::section(ui, &i18n::t("channel-appearance"), |ui| {
            if let Some(name) =
                text_field(ui, "channel-name", &i18n::t("channel-name"), &channel.name)
            {
                let name = name.trim();
                if !name.is_empty() {
                    props.name = name.into();
                }
            }
            widgets::field(ui, &i18n::t("channel-colour"), |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for hex in SWATCHES {
                    let (rect, response) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
                    let swatch = t::channel_color(hex);
                    ui.painter().rect_filled(rect, 3, swatch);
                    if props.color.eq_ignore_ascii_case(hex) {
                        ui.painter().rect_stroke(
                            rect.expand(1.5),
                            4,
                            t::stroke(t::TEXT),
                            StrokeKind::Outside,
                        );
                    } else if response.hovered() {
                        ui.painter().rect_stroke(
                            rect.expand(1.5),
                            4,
                            t::stroke(t::EDGE_STRONG),
                            StrokeKind::Outside,
                        );
                    }
                    if response.clicked() {
                        props.color = hex.into();
                    }
                }
                ui.add_space(3.0);
                custom_colour(ui, &mut props);
            });
        });

        if props != original {
            edit(
                emit,
                Edit::SetChannel {
                    id: channel.id,
                    props,
                },
            );
        }
        ui.add_space(t::GAP);
        let delete = ui.button((
            t::icon(icons::TRASH).size(13.0).color(t::ERROR),
            RichText::new(i18n::t("channel-delete")).color(t::ERROR),
        ));
        if widgets::describe(delete, &i18n::t("channel-delete-hint"), "").clicked() {
            edit(emit, Edit::RemoveChannel { id: channel.id });
        }
    });
}

/// *Volume over time* (D-179): the button that puts the channel's level curve on the
/// Volume lane, and once it has a curve, what it costs in custom indices.
fn level_curve(ui: &mut Ui, view: &ProjectView, channel: &Channel, open: bool, emit: Emit<'_>) {
    // Its own wrapping row: a translated label must never widen the panel.
    ui.horizontal_wrapped(|ui| {
        let label = if open {
            i18n::t("channel-level-curve-hide")
        } else if channel.level.is_empty() {
            i18n::t("channel-level-curve-add")
        } else {
            i18n::t("channel-level-curve-edit")
        };
        let button = ui.add(Button::selectable(
            open,
            (t::icon(icons::CHART_LINE).size(13.0), label),
        ));
        if widgets::describe(button, &i18n::t("channel-level-curve-hint"), "").clicked() {
            emit(Intent::Editor(Act::EditLevel(
                (!open).then_some(channel.id),
            )));
        }
        if !channel.level.is_empty() {
            let remove = ui.add(Button::new(t::icon(icons::TRASH).size(13.0)));
            if widgets::describe(remove, &i18n::t("channel-level-curve-remove"), "").clicked() {
                edit(
                    emit,
                    Edit::SetLevel {
                        channel: channel.id,
                        points: Vec::new(),
                    },
                );
            }
        }
    });
    if channel.level.is_empty() {
        if open {
            widgets::help(ui, &i18n::t("channel-level-curve-help"));
        }
        return;
    }
    // The cost the user chose to see (D-179), as the change the curve makes (D-188).
    let text = match view.level_costs.get(&channel.id) {
        Some(&(with, without)) => index_cost(without, with),
        None => i18n::t("channel-level-curve-help"),
    };
    widgets::help(ui, &text);
}

/// What a choice does to the custom index count, `from` without it `to` with it, as a
/// short change: `+3 custom indices (4 → 7)` (D-188).
pub(super) fn index_cost(from: usize, to: usize) -> String {
    let (change, count) = match to.cmp(&from) {
        std::cmp::Ordering::Greater => ("more", to - from),
        std::cmp::Ordering::Less => ("fewer", from - to),
        std::cmp::Ordering::Equal => ("same", 0),
    };
    i18n::tf(
        "channel-index-cost",
        &[
            ("change", change.into()),
            ("count", count.into()),
            ("from", from.into()),
            ("to", to.into()),
        ],
    )
}

/// *On shared hits* (D-178): what the channel does where a higher channel plays too.
/// The top channel has nothing above it, so its choice is shown but can't be changed
/// (D-188); *Mix in* shows what it costs in custom indices.
fn stacked_section(ui: &mut Ui, view: &ProjectView, channel: &Channel, props: &mut ChannelProps) {
    let top = view
        .project
        .channels
        .first()
        .is_some_and(|c| c.id == channel.id);
    widgets::section(ui, &i18n::t("channel-when-stacked"), |ui| {
        let words: Vec<(String, String)> = [
            ("channel-stacked-keep", "channel-stacked-keep-hint"),
            ("channel-stacked-drop", "channel-stacked-drop-hint"),
            ("channel-stacked-mix", "channel-stacked-mix-hint"),
        ]
        .iter()
        .map(|(label, hint)| (i18n::t(label), i18n::t(hint)))
        .collect();
        let segments: Vec<Segment<'_, Stacked>> = Stacked::ALL
            .iter()
            .zip(&words)
            .map(|(&rule, (label, hint))| Segment {
                value: rule,
                icon: "",
                label,
                hint,
                shortcut: "",
                enabled: !top,
            })
            .collect();
        if let Some(rule) = widgets::segmented(ui, props.stacked, &segments, true) {
            props.stacked = rule;
        }
        ui.add_space(2.0);
        if top {
            widgets::help(ui, &i18n::t("channel-stacked-top"));
            return;
        }
        if props.stacked == Stacked::Mix
            && channel.stacked == Stacked::Mix
            && let Some(&(with, keep)) = view.stacked_costs.get(&channel.id)
        {
            widgets::help(ui, &index_cost(keep, with));
        }
        let help = match props.stacked {
            Stacked::Keep => "channel-stacked-keep-help",
            Stacked::Drop => "channel-stacked-drop-help",
            Stacked::Mix => "channel-stacked-mix-help",
        };
        widgets::help(
            ui,
            &i18n::tf(
                help,
                &[(
                    "file",
                    slot_file(channel.sample_set, channel.hitsound).into(),
                )],
            ),
        );
    });
}

fn sample_section(
    ui: &mut Ui,
    view: &ProjectView,
    channel: &Channel,
    props: &mut ChannelProps,
    emit: Emit<'_>,
) {
    widgets::section(ui, &i18n::t("channel-sample"), |ui| {
        widgets::field(ui, &i18n::t("channel-plays"), |ui| {
            ui.add(Label::new(sample_name(&channel.sample)).truncate())
                .on_hover_text(match &channel.sample {
                    SampleSource::SkinDefault => i18n::t("channel-skin-sample-hint"),
                    SampleSource::File { path } => path.display().to_string(),
                });
        });
        ui.horizontal_wrapped(|ui| {
            let preview = ui.button((t::icon(icons::PLAY).size(13.0), i18n::t("channel-preview")));
            if widgets::describe(preview, &i18n::t("channel-preview-hint"), "").clicked() {
                emit(Intent::Job(Job::AuditionChannel(channel.id)));
            }
            let browse = ui.button(i18n::t("channel-choose-file"));
            if widgets::describe(browse, &i18n::t("channel-choose-file-hint"), "").clicked() {
                emit(Intent::Job(Job::UseSample {
                    channel: Some(channel.id),
                    path: None,
                }));
            }
            if props.sample != SampleSource::SkinDefault {
                let skin = ui.button(i18n::t("channel-use-skin"));
                if widgets::describe(skin, &i18n::t("channel-use-skin-hint"), "").clicked() {
                    props.sample = SampleSource::SkinDefault;
                    // D-203: the old file's trims go with it.
                    props.sample_fx = crate::worker::replaced_sample_fx(props.sample_fx);
                }
            }
        });
        match &channel.sample {
            SampleSource::File { .. } => shaping::sample_shaping(ui, view, channel, props, emit),
            SampleSource::SkinDefault => shaping::file_only_note(ui),
        }
    });
}

/// The Sound section of an instrument channel: its kit or SoundFont preset (D-99,
/// D-100), and the notes it has no sample for.
#[allow(clippy::too_many_arguments)] // Frame inputs are passed flat, as in the other views.
fn instrument_sound(
    ui: &mut Ui,
    view: &ProjectView,
    soundfonts: &SoundFonts,
    library: Option<&hs_session::library::Libraries>,
    channel: &Channel,
    props: &mut ChannelProps,
    emit: Emit<'_>,
) {
    widgets::section(ui, &i18n::t("channel-sound"), |ui| {
        match &channel.instrument {
            None => widgets::help(ui, &i18n::t("channel-no-sound")),
            Some(InstrumentSource::Kit(kit)) => kit_fields(ui, channel, kit, props, emit),
            Some(InstrumentSource::SoundFont(sf)) => {
                soundfont_fields(ui, sf, soundfonts, channel.id, props, emit)
            }
        }
        let missing = view.missing_keys.get(&channel.id).map_or(0, Vec::len);
        if missing > 0 {
            ui.add(
                Label::new(t::meta(
                    i18n::tf("channel-missing-keys", &[("count", missing.into())]),
                    t::WARNING,
                ))
                .wrap(),
            );
        }
        ui.horizontal_wrapped(|ui| {
            let label = i18n::t(
                if matches!(channel.instrument, Some(InstrumentSource::Kit(_))) {
                    "channel-change-kit"
                } else {
                    "channel-kit"
                },
            );
            // D-115: the library's kits, then a folder. Notes are kept either way.
            super::rail::kit_menu(ui, library, Some(channel.id), &label, emit);
            soundfont_menu(
                ui,
                soundfonts,
                super::presets::PresetFor::Channel(Some(channel.id)),
                &i18n::t("channel-soundfont-preset"),
                emit,
            );
        });
        // D-203: shaping works on one sample file, which an instrument doesn't have.
        shaping::file_only_note(ui);
    });
}

fn kit_fields(ui: &mut Ui, channel: &Channel, kit: &Kit, props: &mut ChannelProps, emit: Emit<'_>) {
    let folder = kit.library_path.file_name().map_or_else(
        || kit.name.clone(),
        |name| name.to_string_lossy().into_owned(),
    );
    widgets::field(ui, &i18n::t("channel-kit"), |ui| {
        ui.add(Label::new(folder).truncate())
            .on_hover_text(kit.library_path.display().to_string());
    });
    let keys: std::collections::BTreeSet<u8> = kit
        .variants
        .iter()
        .flat_map(|v| v.keys.keys().copied())
        .collect();
    widgets::field(ui, &i18n::t("channel-keys"), |ui| {
        let text = if kit.variants.len() > 1 {
            i18n::tf(
                "channel-keys-lengths",
                &[
                    ("count", keys.len().into()),
                    ("lengths", kit.variants.len().into()),
                ],
            )
        } else {
            i18n::tf("channel-keys-count", &[("count", keys.len().into())])
        };
        ui.label(text);
    });
    if let Some(current) = kit.middle_c {
        widgets::field(ui, &i18n::t("channel-middle-c"), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for middle_c in MiddleC::ALL {
                let label = format!("C{}", middle_c.octave());
                let button = ui.add(Button::selectable(current == middle_c, label));
                if button.clicked() && current != middle_c {
                    emit(Intent::Job(Job::KitMiddleC {
                        channel: channel.id,
                        middle_c,
                    }));
                }
            }
            ui.add_space(t::SMALL);
            // D-112: middle C when the kit has it, else the kit's C nearest it, so the
            // button always makes a sound to judge by.
            let has = super::piano_roll::sounding_keys(channel);
            let cs: Vec<u8> = has.iter().copied().filter(|k| k % 12 == 0).collect();
            let key = if has.contains(&60) {
                Some(60)
            } else {
                super::piano_roll::nearest(&cs, 60).or_else(|| super::piano_roll::nearest(&has, 60))
            };
            let tip = match key {
                Some(60) => i18n::t("channel-play-middle-c"),
                Some(key) => i18n::tf(
                    "channel-play-nearest-c",
                    &[
                        ("note", super::piano_roll::key_name(channel, key).into()),
                        ("key", key.into()),
                    ],
                ),
                None => i18n::t("channel-no-keys"),
            };
            let play = ui
                .add_enabled_ui(key.is_some(), |ui| t::icon_button(ui, icons::PLAY, &tip))
                .inner;
            if let Some(key) = key
                && play.clicked()
            {
                emit(Intent::Job(Job::AuditionNote {
                    channel: channel.id,
                    key,
                    length: 1000,
                }));
            }
        });
        widgets::help(ui, &i18n::t("channel-middle-c-help"));
    } else {
        widgets::help(ui, &i18n::t("channel-midi-numbered"));
    }
    if kit.variants.len() > 1 {
        let text = |rule: &VariantRule| match rule {
            VariantRule::ByLength => i18n::t("channel-by-note-length"),
            VariantRule::Fixed { variant } => {
                let length = kit
                    .variants
                    .iter()
                    .find(|v| &v.name == variant)
                    .map_or(0, |v| v.length_ms);
                i18n::tf(
                    "channel-variant",
                    &[
                        ("variant", variant.as_str().into()),
                        ("length", length.into()),
                    ],
                )
            }
        };
        let mut rule = kit.variant_rule.clone();
        widgets::field(ui, &i18n::t("channel-length"), |ui| {
            ComboBox::from_id_salt("variant-rule")
                .selected_text(text(&rule))
                .width(ui.available_width() - 8.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut rule,
                        VariantRule::ByLength,
                        text(&VariantRule::ByLength),
                    );
                    for variant in &kit.variants {
                        let fixed = VariantRule::Fixed {
                            variant: variant.name.clone(),
                        };
                        let label = text(&fixed);
                        ui.selectable_value(&mut rule, fixed, label);
                    }
                });
        });
        widgets::help(ui, &i18n::t("channel-by-note-length-help"));
        if rule != kit.variant_rule {
            if let Some(InstrumentSource::Kit(current)) = &mut props.instrument {
                current.variant_rule = rule;
            } else {
                props.instrument = Some(InstrumentSource::Kit(Kit {
                    variant_rule: rule,
                    ..kit.clone()
                }));
            }
        }
    }
    // D-107: a kit note ends where the piano roll or MIDI says, like a SoundFont note.
    let mut cut = kit.cut_at_note_end;
    if ui
        .checkbox(&mut cut, i18n::t("channel-cut-at-end"))
        .changed()
    {
        if let Some(InstrumentSource::Kit(current)) = &mut props.instrument {
            current.cut_at_note_end = cut;
        } else {
            props.instrument = Some(InstrumentSource::Kit(Kit {
                cut_at_note_end: cut,
                ..kit.clone()
            }));
        }
    }
    widgets::help(
        ui,
        &i18n::t(if cut {
            "channel-cut-at-end-on"
        } else {
            "channel-cut-at-end-off"
        }),
    );
}

fn soundfont_fields(
    ui: &mut Ui,
    sf: &SoundFontPreset,
    soundfonts: &SoundFonts,
    channel: ChannelId,
    props: &mut ChannelProps,
    emit: Emit<'_>,
) {
    widgets::field(ui, &i18n::t("channel-soundfont"), |ui| {
        let name = sf.path.file_stem().map_or_else(
            || i18n::t("channel-soundfont"),
            |stem| stem.to_string_lossy().into_owned(),
        );
        ui.add(Label::new(name).truncate())
            .on_hover_text(sf.path.display().to_string());
    });
    let index = soundfonts.iter().position(|(path, _)| *path == sf.path);
    let listed = index.map(|i| &soundfonts[i]);
    let presets = listed.and_then(|(_, presets)| presets.as_ref().ok());
    let label = |bank: u16, preset: u8, name: &str| format!("{bank:03}:{preset:03}  {name}");
    widgets::field(ui, &i18n::t("channel-preset"), |ui| {
        match (index, presets) {
            (Some(index), Some(presets)) => {
                let current = presets
                    .iter()
                    .find(|p| p.bank == sf.bank && p.preset == sf.preset)
                    .map_or_else(
                        || label(sf.bank, sf.preset, ""),
                        |p| label(p.bank, p.preset, &p.name),
                    );
                // D-116: the searchable picker rather than a list of every preset.
                let button = ui.add(
                    Button::new(current)
                        .right_text(t::icon(icons::MAGNIFYING_GLASS).size(13.0))
                        .min_size(vec2(ui.available_width() - 8.0, 0.0)),
                );
                if widgets::describe(button, &i18n::t("channel-preset-hint"), "").clicked() {
                    emit(Intent::Editor(super::Act::PickPreset(
                        index,
                        super::presets::PresetFor::Channel(Some(channel)),
                    )));
                }
            }
            _ => {
                ui.label(label(sf.bank, sf.preset, ""));
            }
        }
    });
    match listed {
        None => widgets::help(ui, &i18n::t("channel-soundfont-not-listed")),
        Some((_, Err(error))) => {
            ui.add(Label::new(t::meta(error, t::WARNING)).wrap());
        }
        Some(_) => {}
    }
    widgets::field(ui, &i18n::t("channel-render-velocity"), |ui| {
        if let Some(velocity) = committed(ui, "render-velocity", sf.render_velocity, |ui, value| {
            ui.add(DragValue::new(value).range(1..=127))
        }) {
            props.instrument = Some(InstrumentSource::SoundFont(SoundFontPreset {
                render_velocity: velocity,
                ..sf.clone()
            }));
        }
    });
    widgets::help(ui, &i18n::t("channel-render-velocity-help"));
}

fn custom_colour(ui: &mut Ui, props: &mut ChannelProps) {
    let id = ui.id().with("channel-colour");
    let original = t::channel_color(&props.color);
    let mut color = ui.data(|d| d.get_temp::<Color32>(id)).unwrap_or(original);
    let response = egui::color_picker::color_edit_button_srgba(
        ui,
        &mut color,
        egui::color_picker::Alpha::Opaque,
    );
    widgets::describe(response, &i18n::t("channel-pick-colour"), "");
    if ui.input(|i| i.pointer.any_down()) {
        ui.data_mut(|d| d.insert_temp(id, color));
    } else {
        ui.data_mut(|d| d.remove::<Color32>(id));
        if color != original {
            props.color = format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
        }
    }
}

fn diff_settings(ui: &mut Ui, view: &ProjectView, profile: &DiffProfile, emit: Emit<'_>) {
    ui.push_id(&profile.file, |ui| {
        let original = DiffProps::from(profile);
        let mut props = original.clone();

        widgets::field(ui, &i18n::t("rules-export"), |ui| {
            ui.checkbox(&mut props.enabled, i18n::t("rules-include"));
        });

        widgets::field(ui, &i18n::t("rules-match-within"), |ui| {
            if let Some(value) = committed(ui, "leniency", props.match_leniency_ms, |ui, value| {
                ui.add(
                    DragValue::new(value)
                        .range(0.0..=250.0)
                        .suffix(" ms")
                        .speed(0.1)
                        .update_while_editing(false),
                )
            }) {
                props.match_leniency_ms = value;
            }
        });
        widgets::help(ui, &i18n::t("rules-match-within-help"));

        widgets::field(ui, &i18n::t("rules-empty-objects"), |ui| {
            let fallback =
                crate::export_view::fallback_label(&view.project, props.fallback, || {
                    i18n::t("rules-project-fallback")
                });
            ComboBox::from_id_salt("diff-fallback")
                .selected_text(fallback)
                .width(ui.available_width() - 8.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut props.fallback,
                        hs_core::FallbackTarget::None,
                        i18n::t("rules-project-fallback"),
                    );
                    // D-202: the per-difficulty choice mirrors Project settings.
                    ui.selectable_value(
                        &mut props.fallback,
                        hs_core::FallbackTarget::DefaultHitnormal,
                        i18n::t("project-default-hitnormal"),
                    );
                    let mut samples = view.project.channels.iter().filter(|c| !c.is_instrument());
                    if let Some(first) = samples.next() {
                        ui.separator();
                        for channel in std::iter::once(first).chain(samples) {
                            ui.selectable_value(
                                &mut props.fallback,
                                hs_core::FallbackTarget::Channel(channel.id),
                                &channel.name,
                            );
                        }
                    }
                });
        });
        widgets::help(ui, &i18n::t("rules-empty-objects-help"));

        widgets::field(ui, &i18n::t("rules-slider-ticks"), |ui| {
            let words = [
                (
                    i18n::t("rules-ticks-leave"),
                    i18n::t("rules-ticks-leave-hint"),
                ),
                (
                    i18n::t("rules-ticks-custom"),
                    i18n::t("rules-ticks-custom-hint"),
                ),
            ];
            let picked = widgets::segmented(
                ui,
                props.tick_policy,
                &[
                    Segment {
                        value: TickPolicy::Ignore,
                        icon: "",
                        label: &words[0].0,
                        hint: &words[0].1,
                        shortcut: "",
                        enabled: true,
                    },
                    Segment {
                        value: TickPolicy::Render,
                        icon: "",
                        label: &words[1].0,
                        hint: &words[1].1,
                        shortcut: "",
                        enabled: true,
                    },
                ],
                true,
            );
            if let Some(policy) = picked {
                props.tick_policy = policy;
            }
        });

        widgets::field(ui, &i18n::t("rules-slider-ends"), |ui| {
            let mut mute = props.slider_end_mute.is_some();
            if ui.checkbox(&mut mute, i18n::t("rules-mute-ends")).changed() {
                props.slider_end_mute = mute.then(Default::default);
            }
        });
        if let Some(rule) = &mut props.slider_end_mute {
            egui::Frame::new()
                .fill(t::STAGE)
                .stroke(t::stroke(t::EDGE))
                .corner_radius(t::CONTROL_RADIUS)
                .inner_margin(t::GAP)
                .show(ui, |ui| {
                    widgets::help(ui, &i18n::t("rules-mute-ends-help"));
                    widgets::field(ui, &i18n::t("rules-shortest-slider"), |ui| {
                        if let Some(value) =
                            committed(ui, "min-length", rule.min_length_beats, |ui, value| {
                                ui.add(
                                    DragValue::new(value)
                                        .range(0.0..=256.0)
                                        .speed(0.1)
                                        .suffix(i18n::t("rules-beats-suffix"))
                                        .update_while_editing(false),
                                )
                            })
                        {
                            rule.min_length_beats = value;
                        }
                    });
                    widgets::field(ui, &i18n::t("rules-spinners"), |ui| {
                        ui.checkbox(&mut rule.spinner_ends, i18n::t("rules-mute-spinners"));
                    });
                    let priority = rule
                        .divisors
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(", ");
                    if let Some(text) = text_field(
                        ui,
                        "snaps-to-test",
                        &i18n::t("rules-snaps-to-test"),
                        &priority,
                    ) {
                        let parsed: Option<Vec<u32>> = text
                            .split(',')
                            .map(|part| part.trim().parse::<u32>().ok().filter(|d| *d > 0))
                            .collect();
                        if let Some(divisors) = parsed {
                            ui.data_mut(|d| d.remove::<bool>(ui.id().with("bad-divisors")));
                            let mut seen = std::collections::BTreeSet::new();
                            rule.divisors = divisors
                                .into_iter()
                                .filter(|divisor| seen.insert(*divisor))
                                .collect();
                        } else {
                            ui.data_mut(|d| d.insert_temp(ui.id().with("bad-divisors"), true));
                        }
                    }
                    if ui.data(|d| d.get_temp::<bool>(ui.id().with("bad-divisors"))) == Some(true) {
                        ui.colored_label(t::WARNING, i18n::t("rules-snaps-invalid"));
                    }
                    widgets::help(ui, &i18n::t("rules-snaps-help"));
                    widgets::field(ui, &i18n::t("rules-mute-on"), |ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        for &divisor in &rule.divisors {
                            let selected = rule.muted.contains(&divisor);
                            if ui
                                .add(Button::selectable(selected, format!("1/{divisor}")))
                                .clicked()
                            {
                                if selected {
                                    rule.muted.retain(|&value| value != divisor);
                                } else {
                                    rule.muted.push(divisor);
                                }
                            }
                        }
                    });
                    widgets::field(ui, &i18n::t("rules-muted-set"), |ui| {
                        ComboBox::from_id_salt("muted-set")
                            .selected_text(set_name(rule.sample_set))
                            .show_ui(ui, |ui| {
                                for set in std::iter::once(SampleSet::Auto).chain(SETS) {
                                    ui.selectable_value(&mut rule.sample_set, set, set_name(set));
                                }
                            });
                    });
                    widgets::field(ui, &i18n::t("rules-muted-index"), |ui| {
                        let mut use_index = rule.index.is_some();
                        if ui
                            .checkbox(&mut use_index, i18n::t("rules-set-index"))
                            .changed()
                        {
                            rule.index = use_index.then_some(0);
                        }
                        if let Some(index) = rule.index
                            && let Some(value) = committed(ui, "muted-index", index, |ui, value| {
                                ui.add(
                                    DragValue::new(value)
                                        .range(0..=i32::MAX as u32)
                                        .update_while_editing(false),
                                )
                            })
                        {
                            rule.index = Some(value);
                        }
                    });
                    widgets::field(ui, &i18n::t("rules-muted-volume"), |ui| {
                        if let Some(value) =
                            committed(ui, "muted-volume", rule.volume, |ui, value| {
                                ui.add(
                                    DragValue::new(value)
                                        .range(5..=100)
                                        .suffix("%")
                                        .update_while_editing(false),
                                )
                            })
                        {
                            rule.volume = value;
                        }
                    });
                    let muted = view.layer.objects.as_ref().map_or(0, |o| {
                        o.edges
                            .iter()
                            .filter(|&&state| state == HitKind::Muted)
                            .count()
                    });
                    ui.label(t::meta(
                        i18n::tf("rules-ends-muted-now", &[("count", muted.into())]),
                        t::MUTED_HIT,
                    ));
                });
        }
        if props != original {
            edit(
                emit,
                Edit::SetDiff {
                    file: profile.file.clone(),
                    props,
                },
            );
        }
    });
}

/// Runs a value control and reports the value once the user lets go, so one drag is
/// one edit. The value is then held until the worker's edit comes back.
pub fn committed<T: Copy + PartialEq + Send + Sync + 'static>(
    ui: &mut Ui,
    salt: &str,
    original: T,
    control: impl FnOnce(&mut Ui, &mut T) -> Response,
) -> Option<T> {
    let id = ui.id().with(("draft", salt));
    let now = ui.input(|input| input.time);
    let mut held = ui.data(|data| data.get_temp::<(T, f64)>(id));
    if let Some((value, until)) = held
        && until.is_finite()
        && (value == original || now > until)
    {
        held = None;
    }
    let mut value = held.map_or(original, |held| held.0);
    let before = value;
    let response = control(ui, &mut value);
    let mut commit = None;
    if response.dragged() {
        held = Some((value, f64::INFINITY));
    } else if response.drag_stopped() || value != before {
        if value != original {
            commit = Some(value);
            held = Some((value, now + 0.5));
        } else {
            held = None;
        }
    }
    if held.is_some_and(|held| held.1.is_finite()) {
        ui.ctx().request_repaint();
    }
    ui.data_mut(|data| match held {
        Some(held) => data.insert_temp(id, held),
        None => data.remove::<(T, f64)>(id),
    });
    commit
}

/// A labelled one-line text field that applies on Enter or when it loses focus.
/// A text box that applies on Enter or leaving it. `salt` names its draft, so the
/// localized `label` can change without losing it (D-151).
pub fn text_field(ui: &mut Ui, salt: &str, label: &str, original: &str) -> Option<String> {
    let id = ui.id().with(salt);
    let mut draft = ui
        .data(|data| data.get_temp::<String>(id))
        .unwrap_or_else(|| original.into());
    let response = widgets::field(ui, label, |ui| {
        ui.add(
            TextEdit::singleline(&mut draft)
                .id(id.with("input"))
                .desired_width(ui.available_width() - 8.0),
        )
    });
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, ui.is_enabled(), label)
    });
    if ui.input(|input| input.key_pressed(Key::Escape)) {
        ui.data_mut(|data| data.remove::<String>(id));
        None
    } else if response.lost_focus()
        || response.has_focus() && ui.input(|input| input.key_pressed(Key::Enter))
    {
        ui.data_mut(|data| data.remove::<String>(id));
        (draft != original).then_some(draft)
    } else {
        if response.changed() {
            ui.data_mut(|data| data.insert_temp(id, draft));
        }
        None
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BodySampleMode {
    Mixed,
    ProjectDefault,
    SkinDefault,
    Silent,
    File,
}

impl BodySampleMode {
    fn label(self) -> String {
        i18n::t(match self {
            Self::Mixed => "body-mixed",
            Self::ProjectDefault => "body-project-default",
            Self::SkinDefault => "body-skin-default",
            Self::Silent => "body-silent-blank",
            Self::File => "body-custom-file",
        })
    }
}

#[derive(Clone)]
struct SliderBodyState {
    sample_set: SampleSet,
    whistle: bool,
    slide: Option<hs_core::SliderSample>,
    whistle_sample: Option<hs_core::SliderSample>,
    override_index: Option<usize>,
}

fn slider_body_state(profile: &DiffProfile, slider_time: Ms) -> SliderBodyState {
    profile
        .overrides
        .iter()
        .enumerate()
        .rev()
        .find_map(|(i, o)| match o {
            Override::SliderBody {
                slider_time: t,
                sample_set,
                whistle,
                slide,
                whistle_sample,
            } if *t == slider_time => Some(SliderBodyState {
                sample_set: *sample_set,
                whistle: *whistle,
                slide: slide.clone(),
                whistle_sample: whistle_sample.clone(),
                override_index: Some(i),
            }),
            _ => None,
        })
        .unwrap_or(SliderBodyState {
            sample_set: SampleSet::Auto,
            whistle: false,
            slide: None,
            whistle_sample: None,
            override_index: None,
        })
}

fn batch_update_slider_bodies(
    profile: &DiffProfile,
    slider_times: &[Ms],
    emit: Emit<'_>,
    mutate: impl Fn(Ms, SliderBodyState) -> Option<Override>,
) {
    let mut removals = Vec::new();
    let mut additions = Vec::new();
    for &time in slider_times {
        let state = slider_body_state(profile, time);
        if let Some(idx) = state.override_index {
            removals.push(idx);
        }
        if let Some(value) = mutate(time, state) {
            additions.push(value);
        }
    }
    removals.sort_unstable_by(|a, b| b.cmp(a));
    let mut edits: Vec<Edit> = removals
        .into_iter()
        .map(|index| Edit::RemoveOverride {
            file: profile.file.clone(),
            index,
        })
        .collect();
    edits.extend(additions.into_iter().map(|value| Edit::AddOverride {
        file: profile.file.clone(),
        value,
    }));
    if !edits.is_empty() {
        edit(emit, Edit::Batch { edits });
    }
}

/// Where a slider body's sample comes from, as its readout says (D-148).
fn origin_tag(from: hs_export::SliderSampleOrigin) -> String {
    i18n::t(match from {
        hs_export::SliderSampleOrigin::Override => "body-from-override",
        hs_export::SliderSampleOrigin::ProjectDefault => "body-from-project-default",
        hs_export::SliderSampleOrigin::Mapset => "body-from-mapset",
    })
}

fn resolved_slider_label(sample: &hs_export::ResolvedSliderSample) -> String {
    match sample {
        hs_export::ResolvedSliderSample::Skin => i18n::t("body-skin-default"),
        hs_export::ResolvedSliderSample::Silent { from } => {
            i18n::tf("body-silent-from", &[("from", origin_tag(*from).into())])
        }
        hs_export::ResolvedSliderSample::File {
            path,
            volume_pct,
            from,
        } => {
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            if *volume_pct < 100 {
                i18n::tf(
                    "body-file-gain-from",
                    &[
                        ("file", name.into()),
                        ("volume", (*volume_pct).into()),
                        ("from", origin_tag(*from).into()),
                    ],
                )
            } else {
                i18n::tf(
                    "body-file-from",
                    &[("file", name.into()), ("from", origin_tag(*from).into())],
                )
            }
        }
    }
}

fn resolved_slider_audition(
    sample: &hs_export::ResolvedSliderSample,
) -> Option<hs_core::SliderSample> {
    match sample {
        hs_export::ResolvedSliderSample::Skin => Some(hs_core::SliderSample::SkinDefault),
        hs_export::ResolvedSliderSample::Silent { .. } => None,
        hs_export::ResolvedSliderSample::File {
            path, volume_pct, ..
        } => Some(hs_core::SliderSample::File {
            path: path.clone(),
            volume: f32::from(*volume_pct) / 100.0,
        }),
    }
}

/// Selected slider body (single or batch) section in Difficulty review (D-144, D-147, D-148).
fn selected_slider_bodies(
    ui: &mut Ui,
    view: &ProjectView,
    profile: &DiffProfile,
    timeline: &Timeline,
    ready: bool,
    emit: Emit<'_>,
) {
    use hs_core::SliderSample;
    use hs_core::packing::SliderSound;

    let times: Vec<Ms> = timeline.slider_bodies.iter().copied().collect();
    if times.is_empty() {
        return;
    }
    let states: Vec<SliderBodyState> = times
        .iter()
        .map(|&t| slider_body_state(profile, t))
        .collect();
    let single_play = (times.len() == 1)
        .then(|| {
            view.layer
                .objects
                .as_ref()
                .and_then(|o| o.slider_plays.get(&times[0]))
        })
        .flatten();
    let title = if times.len() == 1 {
        i18n::tf(
            "body-selected-one",
            &[("time", timecode(f64::from(times[0])).into())],
        )
    } else {
        i18n::tf("body-selected-many", &[("count", times.len().into())])
    };
    widgets::section(ui, &title, |ui| {
        ui.add_enabled_ui(ready, |ui| {
            // Live effective playback readout (D-148): always shows what the slider
            // currently plays, whether from an override, project default, mapset file,
            // or skin default.
            if let Some(play) = single_play {
                widgets::field(ui, &i18n::t("channel-plays"), |ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            if let Some(sample) = resolved_slider_audition(&play.slide)
                                && ui
                                    .small_button(t::icon(icons::PLAY).size(11.0))
                                    .on_hover_text(i18n::t("body-play-slide"))
                                    .clicked()
                            {
                                emit(Intent::Job(Job::AuditionSliderSample {
                                    sample,
                                    set: play.set,
                                    sound: SliderSound::Slide,
                                }));
                            }
                            let text = i18n::tf(
                                "body-set-sample",
                                &[
                                    ("set", set_name(play.set).into()),
                                    ("sample", resolved_slider_label(&play.slide).into()),
                                ],
                            );
                            let lbl = ui.add(Label::new(t::meta(text, t::TEXT)).truncate());
                            if let hs_export::ResolvedSliderSample::File { path, .. } = &play.slide
                            {
                                lbl.on_hover_text(path.display().to_string());
                            }
                        });
                        if let Some(whistle) = &play.whistle_sample {
                            ui.horizontal(|ui| {
                                if let Some(sample) = resolved_slider_audition(whistle)
                                    && ui
                                        .small_button(t::icon(icons::PLAY).size(11.0))
                                        .on_hover_text(i18n::t("body-play-whistle"))
                                        .clicked()
                                {
                                    emit(Intent::Job(Job::AuditionSliderSample {
                                        sample,
                                        set: play.set,
                                        sound: SliderSound::Whistle,
                                    }));
                                }
                                let text = i18n::tf(
                                    "body-whistle-sample",
                                    &[("sample", resolved_slider_label(whistle).into())],
                                );
                                let lbl = ui.add(Label::new(t::meta(text, t::TICK_HIT)).truncate());
                                if let hs_export::ResolvedSliderSample::File { path, .. } = whistle
                                {
                                    lbl.on_hover_text(path.display().to_string());
                                }
                            });
                        }
                    });
                });
            } else if times.len() > 1
                && let Some(objects) = &view.layer.objects
            {
                let mut custom = 0usize;
                let mut silent = 0usize;
                let mut whistles = 0usize;
                for &t in &times {
                    if let Some(play) = objects.slider_plays.get(&t) {
                        if matches!(play.slide, hs_export::ResolvedSliderSample::File { .. })
                            || matches!(
                                play.whistle_sample,
                                Some(hs_export::ResolvedSliderSample::File { .. })
                            )
                        {
                            custom += 1;
                        } else if matches!(
                            play.slide,
                            hs_export::ResolvedSliderSample::Silent { .. }
                        ) {
                            silent += 1;
                        }
                        if play.whistle {
                            whistles += 1;
                        }
                    }
                }
                let mut summary = Vec::new();
                for (count, key) in [
                    (custom, "body-count-custom"),
                    (silent, "body-count-silent"),
                    (whistles, "body-count-whistle"),
                ] {
                    if count > 0 {
                        summary.push(i18n::tf(key, &[("count", count.into())]));
                    }
                }
                let text = if summary.is_empty() {
                    i18n::t("body-skin-default")
                } else {
                    summary.join(" · ")
                };
                widgets::field(ui, &i18n::t("channel-plays"), |ui| {
                    ui.label(t::meta(text, t::MUTED));
                });
            }

            // Sample set
            let common_set = {
                let first = states[0].sample_set;
                states
                    .iter()
                    .all(|s| s.sample_set == first)
                    .then_some(first)
            };
            let set_label = match (common_set, single_play) {
                (Some(SampleSet::Auto), Some(play)) => {
                    i18n::tf("body-auto-set", &[("set", set_name(play.set).into())])
                }
                (Some(set), _) => set_name(set).to_owned(),
                (None, _) => i18n::t("body-mixed"),
            };
            let mut next_set = common_set;
            widgets::field(ui, &i18n::t("body-sample-set"), |ui| {
                ComboBox::from_id_salt("slider-body-set")
                    .selected_text(set_label)
                    .width(ui.available_width() - 8.0)
                    .show_ui(ui, |ui| {
                        for set in [
                            SampleSet::Auto,
                            SampleSet::Normal,
                            SampleSet::Soft,
                            SampleSet::Drum,
                        ] {
                            ui.selectable_value(&mut next_set, Some(set), set_name(set));
                        }
                    });
            });
            if next_set != common_set
                && let Some(set) = next_set
            {
                batch_update_slider_bodies(profile, &times, emit, |slider_time, st| {
                    Some(Override::SliderBody {
                        slider_time,
                        sample_set: set,
                        whistle: st.whistle,
                        slide: st.slide,
                        whistle_sample: st.whistle_sample,
                    })
                });
            }

            // Whistle toggle
            let any_whistle = states.iter().any(|s| s.whistle);
            let all_whistle = states.iter().all(|s| s.whistle);
            let map_whistle = single_play.is_some_and(|p| p.whistle);
            let mut whistle = all_whistle;
            widgets::field(ui, &i18n::t("body-whistle"), |ui| {
                let label = i18n::t(if any_whistle && !all_whistle {
                    "body-play-whistle-mixed"
                } else if !all_whistle && map_whistle {
                    "body-play-whistle-in-osu"
                } else {
                    "body-play-whistle-check"
                });
                if ui.checkbox(&mut whistle, label).changed() {
                    batch_update_slider_bodies(profile, &times, emit, |slider_time, st| {
                        Some(Override::SliderBody {
                            slider_time,
                            sample_set: st.sample_set,
                            whistle,
                            slide: st.slide,
                            whistle_sample: st.whistle_sample,
                        })
                    });
                }
            });

            // Slide and whistle sample rows
            for (sound, label, enabled) in [
                (SliderSound::Slide, i18n::t("body-slide-sample"), true),
                (
                    SliderSound::Whistle,
                    i18n::t("body-whistle-sample-row"),
                    any_whistle || map_whistle,
                ),
            ] {
                ui.add_enabled_ui(enabled, |ui| {
                    ui.push_id(("selected-slider-sample", sound), |ui| {
                        let first = match sound {
                            SliderSound::Whistle => &states[0].whistle_sample,
                            _ => &states[0].slide,
                        };
                        let uniform = states.iter().all(|s| {
                            let cur = match sound {
                                SliderSound::Whistle => &s.whistle_sample,
                                _ => &s.slide,
                            };
                            cur == first
                        });
                        let mode = if !uniform {
                            BodySampleMode::Mixed
                        } else {
                            match first {
                                None => BodySampleMode::ProjectDefault,
                                Some(SliderSample::SkinDefault) => BodySampleMode::SkinDefault,
                                Some(SliderSample::Silent) => BodySampleMode::Silent,
                                Some(SliderSample::File { .. }) => BodySampleMode::File,
                            }
                        };
                        let mut picked = mode;
                        let drop_box = ui
                            .group(|ui| {
                                widgets::field(ui, &label, |ui| {
                                    ComboBox::from_id_salt(("body-sample-mode", sound))
                                        .selected_text(picked.label())
                                        .width(ui.available_width() - 8.0)
                                        .show_ui(ui, |ui| {
                                            for option in [
                                                BodySampleMode::ProjectDefault,
                                                BodySampleMode::SkinDefault,
                                                BodySampleMode::Silent,
                                                BodySampleMode::File,
                                            ] {
                                                ui.selectable_value(
                                                    &mut picked,
                                                    option,
                                                    option.label(),
                                                );
                                            }
                                        });
                                });
                                if picked != mode {
                                    match picked {
                                        BodySampleMode::Mixed => {}
                                        BodySampleMode::ProjectDefault => {
                                            batch_update_slider_bodies(
                                                profile,
                                                &times,
                                                emit,
                                                |slider_time, mut st| {
                                                    match sound {
                                                        SliderSound::Whistle => {
                                                            st.whistle_sample = None
                                                        }
                                                        _ => st.slide = None,
                                                    }
                                                    Some(Override::SliderBody {
                                                        slider_time,
                                                        sample_set: st.sample_set,
                                                        whistle: st.whistle,
                                                        slide: st.slide,
                                                        whistle_sample: st.whistle_sample,
                                                    })
                                                },
                                            );
                                        }
                                        BodySampleMode::SkinDefault => {
                                            batch_update_slider_bodies(
                                                profile,
                                                &times,
                                                emit,
                                                |slider_time, mut st| {
                                                    match sound {
                                                        SliderSound::Whistle => {
                                                            st.whistle_sample =
                                                                Some(SliderSample::SkinDefault);
                                                        }
                                                        _ => {
                                                            st.slide =
                                                                Some(SliderSample::SkinDefault)
                                                        }
                                                    }
                                                    Some(Override::SliderBody {
                                                        slider_time,
                                                        sample_set: st.sample_set,
                                                        whistle: st.whistle,
                                                        slide: st.slide,
                                                        whistle_sample: st.whistle_sample,
                                                    })
                                                },
                                            );
                                        }
                                        BodySampleMode::Silent => {
                                            batch_update_slider_bodies(
                                                profile,
                                                &times,
                                                emit,
                                                |slider_time, mut st| {
                                                    match sound {
                                                        SliderSound::Whistle => {
                                                            st.whistle_sample =
                                                                Some(SliderSample::Silent);
                                                        }
                                                        _ => st.slide = Some(SliderSample::Silent),
                                                    }
                                                    Some(Override::SliderBody {
                                                        slider_time,
                                                        sample_set: st.sample_set,
                                                        whistle: st.whistle,
                                                        slide: st.slide,
                                                        whistle_sample: st.whistle_sample,
                                                    })
                                                },
                                            );
                                        }
                                        BodySampleMode::File => {
                                            emit(Intent::Job(Job::UseSliderBodySample {
                                                file: profile.file.clone(),
                                                slider_times: times.clone(),
                                                sound,
                                                path: None,
                                            }));
                                        }
                                    }
                                }
                                if mode == BodySampleMode::File
                                    && let Some(SliderSample::File { path, volume }) = first
                                {
                                    let name = path.file_name().map_or_else(
                                        || path.display().to_string(),
                                        |n| n.to_string_lossy().into_owned(),
                                    );
                                    ui.horizontal(|ui| {
                                        if ui
                                            .button(t::icon(icons::PLAY).size(12.0))
                                            .on_hover_text(i18n::t("body-play-sample"))
                                            .clicked()
                                        {
                                            emit(Intent::Job(Job::AuditionSliderSample {
                                                sample: SliderSample::File {
                                                    path: path.clone(),
                                                    volume: *volume,
                                                },
                                                set: common_set.unwrap_or(SampleSet::Soft),
                                                sound,
                                            }));
                                        }
                                        ui.add(Label::new(t::meta(&name, t::TEXT)).truncate())
                                            .on_hover_text(path.display().to_string());
                                    });
                                    ui.horizontal(|ui| {
                                        if ui.button(i18n::t("body-choose")).clicked() {
                                            emit(Intent::Job(Job::UseSliderBodySample {
                                                file: profile.file.clone(),
                                                slider_times: times.clone(),
                                                sound,
                                                path: None,
                                            }));
                                        }
                                        let pct = ((*volume * 100.0).round() as u8).clamp(5, 100);
                                        if let Some(next_pct) =
                                            committed(ui, "slider-body-vol", pct, |ui, value| {
                                                ui.add(
                                                    DragValue::new(value)
                                                        .range(5..=100)
                                                        .suffix("%")
                                                        .update_while_editing(false),
                                                )
                                            })
                                        {
                                            let vol = f32::from(next_pct) / 100.0;
                                            let path_clone = path.clone();
                                            batch_update_slider_bodies(
                                                profile,
                                                &times,
                                                emit,
                                                |slider_time, mut st| {
                                                    let updated = Some(SliderSample::File {
                                                        path: path_clone.clone(),
                                                        volume: vol,
                                                    });
                                                    match sound {
                                                        SliderSound::Whistle => {
                                                            st.whistle_sample = updated;
                                                        }
                                                        _ => st.slide = updated,
                                                    }
                                                    Some(Override::SliderBody {
                                                        slider_time,
                                                        sample_set: st.sample_set,
                                                        whistle: st.whistle,
                                                        slide: st.slide,
                                                        whistle_sample: st.whistle_sample,
                                                    })
                                                },
                                            );
                                        }
                                    });
                                } else if mode == BodySampleMode::ProjectDefault
                                    && let Some(play) = single_play
                                {
                                    let resolved = match sound {
                                        SliderSound::Whistle => play.whistle_sample.as_ref(),
                                        _ => Some(&play.slide),
                                    };
                                    if let Some(sample) = resolved {
                                        ui.add(
                                            Label::new(t::meta(
                                                i18n::tf(
                                                    "body-currently",
                                                    &[(
                                                        "sample",
                                                        resolved_slider_label(sample).into(),
                                                    )],
                                                ),
                                                t::DIM,
                                            ))
                                            .truncate(),
                                        );
                                    }
                                }
                            })
                            .response;
                        // Browser sample drop directly onto this Slide or Whistle row.
                        if enabled
                            && let Some(item) = drop_box.dnd_hover_payload::<DragItem>()
                            && matches!(*item, DragItem::Sample(_))
                        {
                            ui.painter().rect_stroke(
                                drop_box.rect,
                                t::CONTROL_RADIUS,
                                t::stroke(t::ACCENT),
                                StrokeKind::Inside,
                            );
                        }
                        if enabled
                            && let Some(item) = drop_box.dnd_release_payload::<DragItem>()
                            && let DragItem::Sample(path) = item.as_ref()
                        {
                            emit(Intent::Job(Job::UseSliderBodySample {
                                file: profile.file.clone(),
                                slider_times: times.clone(),
                                sound,
                                path: Some(path.clone()),
                            }));
                        }
                    });
                });
            }

            if states.iter().any(|s| s.override_index.is_some()) {
                ui.add_space(t::SMALL);
                if ui.button(i18n::t("body-clear-override")).clicked() {
                    batch_update_slider_bodies(profile, &times, emit, |_, _| None);
                }
            }
        });
    });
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
                ("files", crate::notices::list(&details).into()),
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
