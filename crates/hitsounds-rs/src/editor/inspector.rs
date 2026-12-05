//! The right dock: Channel settings and the per-difficulty review (D-61).
//!
//! Every field applies on change as one undo step (D-43). Rows are a label on the left
//! and a control on the right, grouped under plain section titles.

use super::{
    Panel,
    canvas::{Timeline, edit, seek},
    grid::timecode,
    model::{Issue, IssueKind},
    paint::issue_color,
    rail::{DragItem, SETS, sample_name, set_name, slot_file, slot_matrix, soundfont_menu},
};
use crate::{
    app::Intent,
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
    Override, SampleSource, TickPolicy, TimeRange,
    instrument::{Kit, MiddleC, SoundFontPreset, VariantRule},
};
use osu_format::SampleSet;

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
            let mut tabs = vec![
                Segment {
                    value: Tab::Channel,
                    icon: icons::SLIDERS_HORIZONTAL,
                    label: "Channel",
                    hint: "Channel settings: sample, osu! hitsound, volume and colour",
                    shortcut: Panel::Channel.shortcut(),
                    enabled: true,
                },
                Segment {
                    value: Tab::Review,
                    icon: icons::LIST_CHECKS,
                    label: "Difficulty",
                    hint: "Difficulty review: issues, rules and changes for one difficulty",
                    shortcut: Panel::Review.shortcut(),
                    enabled: true,
                },
            ];
            if view.import.is_some() {
                tabs.push(Segment {
                    value: Tab::Midi,
                    icon: icons::FILE_AUDIO,
                    label: "MIDI import",
                    hint: "MIDI import: line the file up with the song, map its sounds, then import",
                    shortcut: "",
                    enabled: true,
                });
            }
            if view.hs_import.is_some() {
                tabs.push(Segment {
                    value: Tab::Hitsounds,
                    icon: icons::FILE_ARROW_DOWN,
                    label: "Import",
                    hint: "Hitsound import: check each sound's slot and order, then import",
                    shortcut: "",
                    enabled: true,
                });
            }
            let picked = widgets::segmented(ui, self.tab, &tabs, true);
            if let Some(tab) = picked {
                self.tab = tab;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                close = t::icon_button(ui, icons::X, "Hide this panel").clicked();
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
                        ui.add_enabled_ui(ready, |ui| {
                            channel_settings(ui, view, soundfonts, library, channel, emit)
                        });
                    } else {
                        empty(
                            ui,
                            "No channel selected",
                            "A channel is one sound: a sample and the osu! hitsound it becomes. Add one, then click steps on its row to place hits.",
                        );
                        if ui
                            .add_enabled(ready, Button::new((t::icon(icons::PLUS), "Add channel")))
                            .clicked()
                        {
                            emit(Intent::Job(Job::AddChannel));
                        }
                    }
                }
                Tab::Review => {
                    if let Some(diff) = view.layer.file.as_deref().and_then(|f| view.project.diff(f))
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
                widgets::tag(ui, "Included in export", t::MATCHED);
            } else {
                widgets::tag(ui, "Left out of export", t::DIM);
            }
        });
        if !view.available_diffs.contains(&profile.file) {
            ui.colored_label(
                t::WARNING,
                "This difficulty's .osu file is missing. Restore it, then use Tools, Refresh from mapset.",
            );
        }

        widgets::section(ui, "How the base layer lands here", |ui| {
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
                        "Matched",
                        matched,
                        t::MATCHED,
                        "Objects with a hit from the base layer or this difficulty",
                        None,
                    ),
                    (
                        icons::X,
                        "Empty",
                        empty,
                        t::EMPTY_HIT,
                        "Objects with no hitsound. They play the default hitnormal",
                        Some(IssueKind::Empty),
                    ),
                    (
                        icons::CARET_RIGHT,
                        "Fallback",
                        fallback,
                        t::FALLBACK,
                        "Objects with no hit that are filled by the fallback channel",
                        Some(IssueKind::Fallback),
                    ),
                    (
                        icons::DIAMOND,
                        "Orphaned",
                        orphaned,
                        t::ORPHAN_HIT,
                        "Hits with no object under them in this difficulty. They are not exported",
                        Some(IssueKind::Orphaned),
                    ),
                    (
                        icons::MINUS,
                        "Muted ends",
                        muted,
                        t::MUTED_HIT,
                        "Slider ends silenced by the slider end rule below",
                        None,
                    ),
                    (
                        icons::DOT,
                        "Custom ticks",
                        ticks,
                        t::TICK_HIT,
                        "Slider ticks that get their own sample",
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
                            ui.label(RichText::new(label).color(if active {
                                t::TEXT
                            } else {
                                t::MUTED
                            }));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(t::meta(
                                    count.to_string(),
                                    if count > 0 { t::TEXT } else { t::DIM },
                                ));
                            });
                        })
                        .response;
                    let Some(kind) = kind else {
                        widgets::describe(row, what, "");
                        continue;
                    };
                    // A kind with nothing to show can't be filtered to, unless it is the
                    // filter in force, which the mapper may still want to clear.
                    let inert = count == 0 && !active;
                    let response = ui.interact(
                        row.rect.expand2(vec2(3.0, 1.0)),
                        ui.id().with(("review-stat", label)),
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
                            format!("Filter issues to {label}"),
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
                    let hint = if inert {
                        format!("{what}. No issues of this kind")
                    } else {
                        format!(
                            "{what}. Click to filter issues below{}",
                            if active {
                                " (click again to clear)"
                            } else {
                                ""
                            }
                        )
                    };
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
        widgets::section(ui, &format!("Issues  {issues}"), |ui| {
            if issues == 0 {
                widgets::help(ui, "Nothing left to review in this difficulty.");
                return;
            }
            widgets::help(
                ui,
                "Objects and hits that still need a decision. Click one to jump to it.",
            );
            ui.horizontal(|ui| {
                for (glyph, label, shortcut, backwards) in [
                    (
                        icons::ARROW_UP,
                        "Previous",
                        keys::label(Action::PreviousIssue),
                        true,
                    ),
                    (
                        icons::ARROW_DOWN,
                        "Next",
                        keys::label(Action::NextIssue),
                        false,
                    ),
                ] {
                    let response =
                        ui.add_enabled(ready, Button::new((t::icon(glyph).size(13.0), label)));
                    if widgets::describe(
                        response,
                        if backwards {
                            "Jump to the previous issue"
                        } else {
                            "Jump to the next issue"
                        },
                        shortcut,
                    )
                    .clicked()
                    {
                        emit(Intent::StepIssue { backwards });
                    }
                }
                ComboBox::from_id_salt("issue-filter")
                    .selected_text(self.filter.map_or("All kinds", IssueKind::label))
                    .width(ui.available_width() - 8.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.filter, None, "All kinds");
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
                widgets::help(ui, "No issues of this kind.");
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
                                let (bar, beat) = view.layer.grid.bar_beat(f64::from(issue.time));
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
                                        Some(text) if issue.kind == IssueKind::SetsMerged => {
                                            response.on_hover_text(text)
                                        }
                                        _ => response,
                                    };
                                if response.clicked() {
                                    timeline.select_issue(view, issue, emit);
                                }
                            }
                        });
                });
        });

        if let Some(target) = timeline.object
            && let Some(objects) = &view.layer.objects
            && let Some(time) = objects.time(target)
        {
            let kind = match target {
                hs_core::Target::Edge(i) => super::edge_name(objects.timeline.edges[i].kind),
                hs_core::Target::Tick(_) => "Slider tick",
            };
            ui.add_space(t::SMALL);
            ui.horizontal_wrapped(|ui| {
                ui.label(t::muted("Selected object"));
                ui.label(t::meta(
                    format!("{kind}  {}", timecode(f64::from(time))),
                    t::DIFFICULTY,
                ));
            });
            widgets::help(ui, "Right-click it in the Objects lane to add a hit there.");
        }

        ui.add_enabled_ui(ready, |ui| {
            widgets::section(ui, "Rules for this difficulty", |ui| {
                diff_settings(ui, view, profile, emit)
            });
            widgets::section(
                ui,
                &format!("Changes from the base layer  {}", profile.overrides.len()),
                |ui| {
                    if profile.overrides.is_empty() {
                        widgets::help(
                            ui,
                            "None yet. Place, move or delete hits while this difficulty is open and they are listed here.",
                        );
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
                                                        Button::new(RichText::new(label).size(12.0))
                                                            .frame_when_inactive(false)
                                                            .truncate()
                                                            .min_size(vec2(width.max(60.0), 22.0)),
                                                    );
                                                    if widgets::describe(
                                                        jump,
                                                        "Jump to this change",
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
                                                        "Undo this change for the difficulty",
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
        "You are on the base layer",
        "Hits on the base layer play in every difficulty, wherever that difficulty has an object. Open a difficulty to see how they land, fix what is missing and make changes for that difficulty only.",
    );
    if view.project.diffs.is_empty() {
        widgets::help(ui, "This mapset has no difficulties yet.");
    }
    for diff in &view.project.diffs {
        let exists = view.available_diffs.contains(&diff.file);
        ui.horizontal(|ui| {
            let response = ui.add_enabled(
                ready && exists,
                Button::new(RichText::new(&diff.label).color(t::DIFFICULTY))
                    .truncate()
                    .min_size(vec2(ui.available_width() - 76.0, t::CONTROL_HEIGHT)),
            );
            if response.clicked() {
                emit(Intent::Job(Job::SelectLayer(Some(diff.file.clone()))));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                match view.layer.badges.get(&diff.file).copied() {
                    _ if !exists => widgets::tag(ui, "Missing", t::WARNING),
                    Some(0) => widgets::tag(ui, "Clear", t::MATCHED),
                    Some(count) => widgets::tag(ui, format!("{count} issues"), t::EMPTY_HIT),
                    None => widgets::tag(ui, "Not checked", t::DIM),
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

fn channel_settings(
    ui: &mut Ui,
    view: &ProjectView,
    soundfonts: &SoundFonts,
    library: Option<&Vec<hs_session::library::LibraryFolder>>,
    channel: &Channel,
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
            sample_section(ui, channel, &mut props, emit);
        }

        widgets::section(ui, "Hitsound in osu!", |ui| {
            slot_matrix(ui, &view.project.channels, channel, emit);
            ui.add_space(2.0);
            widgets::help(
                ui,
                &format!(
                    "Exports as {}. Rows are sample sets, columns are sounds.",
                    slot_file(channel.sample_set, channel.hitsound)
                ),
            );
        });

        widgets::section(ui, "Level", |ui| {
            widgets::field(ui, "Volume", |ui| {
                let percent = (props.volume * 100.0).round() as u32;
                if let Some(value) = committed(ui, "volume", percent, |ui, value| {
                    ui.spacing_mut().slider_width = (ui.available_width() - 62.0).max(60.0);
                    ui.add(Slider::new(value, 0..=100).suffix("%"))
                }) {
                    props.volume = value as f32 / 100.0;
                }
            });
            widgets::field(ui, "Listening", |ui| {
                let mut muted = channel.muted;
                let mut solo = channel.solo;
                let mute = ui.add(Button::selectable(muted, "Mute"));
                if mute.clicked() {
                    muted = !muted;
                }
                let solo_button = ui.add(Button::selectable(solo, "Solo"));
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
            widgets::help(
                ui,
                "Mute and solo only change what you hear. A muted channel is still exported.",
            );
        });

        widgets::section(ui, "Appearance", |ui| {
            if let Some(name) = text_field(ui, "Name", &channel.name) {
                let name = name.trim();
                if !name.is_empty() {
                    props.name = name.into();
                }
            }
            widgets::field(ui, "Colour", |ui| {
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
            RichText::new("Delete channel").color(t::ERROR),
        ));
        if widgets::describe(
            delete,
            "Remove this channel and all of its hits. Undo brings it back",
            "",
        )
        .clicked()
        {
            edit(emit, Edit::RemoveChannel { id: channel.id });
        }
    });
}

fn sample_section(ui: &mut Ui, channel: &Channel, props: &mut ChannelProps, emit: Emit<'_>) {
    widgets::section(ui, "Sample", |ui| {
        widgets::field(ui, "Plays", |ui| {
            ui.add(Label::new(sample_name(&channel.sample)).truncate())
                .on_hover_text(match &channel.sample {
                    SampleSource::SkinDefault => "The sample from your skin folder".to_owned(),
                    SampleSource::File { path } => path.display().to_string(),
                });
        });
        ui.horizontal_wrapped(|ui| {
            let preview = ui.button((t::icon(icons::PLAY).size(13.0), "Preview"));
            if widgets::describe(preview, "Play this channel's sample once", "").clicked() {
                emit(Intent::Job(Job::AuditionChannel(channel.id)));
            }
            let browse = ui.button("Choose file…");
            if widgets::describe(
                browse,
                "Pick an audio file. You can also drag one from the browser onto the channel",
                "",
            )
            .clicked()
            {
                emit(Intent::Job(Job::UseSample {
                    channel: Some(channel.id),
                    path: None,
                }));
            }
            if props.sample != SampleSource::SkinDefault {
                let skin = ui.button("Use skin sample");
                if widgets::describe(
                    skin,
                    "Drop the custom file and play the skin's sample for the slot below",
                    "",
                )
                .clicked()
                {
                    props.sample = SampleSource::SkinDefault;
                }
            }
        });
    });
}

/// The Sound section of an instrument channel: its kit or SoundFont preset (D-99,
/// D-100), and the notes it has no sample for.
#[allow(clippy::too_many_arguments)] // Frame inputs are passed flat, as in the other views.
fn instrument_sound(
    ui: &mut Ui,
    view: &ProjectView,
    soundfonts: &SoundFonts,
    library: Option<&Vec<hs_session::library::LibraryFolder>>,
    channel: &Channel,
    props: &mut ChannelProps,
    emit: Emit<'_>,
) {
    widgets::section(ui, "Sound", |ui| {
        match &channel.instrument {
            None => widgets::help(
                ui,
                "No sound yet. Choose a keysound kit, drag one from the Browser onto this channel, or pick a SoundFont preset.",
            ),
            Some(InstrumentSource::Kit(kit)) => kit_fields(ui, channel, kit, props, emit),
            Some(InstrumentSource::SoundFont(sf)) => {
                soundfont_fields(ui, sf, soundfonts, channel.id, props, emit)
            }
        }
        let missing = view.missing_keys.get(&channel.id).map_or(0, Vec::len);
        if missing > 0 {
            ui.add(
                Label::new(t::meta(
                    format!(
                        "{missing} {} on keys this sound has no sample for. They make no sound.",
                        if missing == 1 { "note is" } else { "notes are" }
                    ),
                    t::WARNING,
                ))
                .wrap(),
            );
        }
        ui.horizontal_wrapped(|ui| {
            let label = if matches!(channel.instrument, Some(InstrumentSource::Kit(_))) {
                "Change kit"
            } else {
                "Kit"
            };
            // D-115: the library's kits, then a folder. Notes are kept either way.
            super::rail::kit_menu(ui, library, Some(channel.id), label, emit);
            soundfont_menu(
                ui,
                soundfonts,
                super::presets::PresetFor::Channel(Some(channel.id)),
                "SoundFont preset",
                emit,
            );
        });
    });
}

fn kit_fields(ui: &mut Ui, channel: &Channel, kit: &Kit, props: &mut ChannelProps, emit: Emit<'_>) {
    let folder = kit.library_path.file_name().map_or_else(
        || kit.name.clone(),
        |name| name.to_string_lossy().into_owned(),
    );
    widgets::field(ui, "Kit", |ui| {
        ui.add(Label::new(folder).truncate())
            .on_hover_text(kit.library_path.display().to_string());
    });
    let keys: std::collections::BTreeSet<u8> = kit
        .variants
        .iter()
        .flat_map(|v| v.keys.keys().copied())
        .collect();
    widgets::field(ui, "Keys", |ui| {
        let mut text = format!("{} keys", keys.len());
        if kit.variants.len() > 1 {
            text.push_str(&format!(" · {} lengths", kit.variants.len()));
        }
        ui.label(text);
    });
    if let Some(current) = kit.middle_c {
        widgets::field(ui, "Middle C", |ui| {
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
                Some(60) => "Play middle C (MIDI 60) with this kit".to_owned(),
                Some(key) => format!(
                    "This kit has no middle C here. Play {} (MIDI {key}), its nearest",
                    super::piano_roll::key_name(channel, key)
                ),
                None => "This kit has no keys under this setting".to_owned(),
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
        widgets::help(
            ui,
            "The name this kit's files give middle C. 88 keys from A1 to C9 is C5 (FL Studio), A0 to C8 is C4. Changing it moves the kit's files by octaves; your notes stay on their keys.",
        );
    } else {
        widgets::help(
            ui,
            "Files are named by MIDI number, so there's no middle C to set.",
        );
    }
    if kit.variants.len() > 1 {
        let text = |rule: &VariantRule| match rule {
            VariantRule::ByLength => "By note length".to_owned(),
            VariantRule::Fixed { variant } => {
                let length = kit
                    .variants
                    .iter()
                    .find(|v| &v.name == variant)
                    .map_or(0, |v| v.length_ms);
                format!("{variant} ({length} ms)")
            }
        };
        let mut rule = kit.variant_rule.clone();
        widgets::field(ui, "Length", |ui| {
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
        widgets::help(
            ui,
            "By note length plays the shortest variant at least as long as each note, or the longest.",
        );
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
    if ui.checkbox(&mut cut, "Cut at note end").changed() {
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
        if cut {
            "Each note stops at its length, rounded up to 125, 250, 500, 1000, 2000 or 4000 ms, with a short fade. Notes held longer, or longer than the sample, play it whole."
        } else {
            "Each note plays its sample to the end, however long it's held, as osu! plays any hitsound."
        },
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
    widgets::field(ui, "SoundFont", |ui| {
        let name = sf
            .path
            .file_stem()
            .map_or_else(|| "SoundFont".into(), |stem| stem.to_string_lossy());
        ui.add(Label::new(name).truncate())
            .on_hover_text(sf.path.display().to_string());
    });
    let index = soundfonts.iter().position(|(path, _)| *path == sf.path);
    let listed = index.map(|i| &soundfonts[i]);
    let presets = listed.and_then(|(_, presets)| presets.as_ref().ok());
    let label = |bank: u16, preset: u8, name: &str| format!("{bank:03}:{preset:03}  {name}");
    widgets::field(ui, "Preset", |ui| match (index, presets) {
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
            if widgets::describe(button, "Choose another preset of this SoundFont", "").clicked() {
                emit(Intent::Editor(super::Act::PickPreset(
                    index,
                    super::presets::PresetFor::Channel(Some(channel)),
                )));
            }
        }
        _ => {
            ui.label(label(sf.bank, sf.preset, ""));
        }
    });
    match listed {
        None => widgets::help(
            ui,
            "Add this SoundFont in App settings to choose another of its presets.",
        ),
        Some((_, Err(error))) => {
            ui.add(Label::new(t::meta(error, t::WARNING)).wrap());
        }
        Some(_) => {}
    }
    widgets::field(ui, "Render velocity", |ui| {
        if let Some(velocity) = committed(ui, "render-velocity", sf.render_velocity, |ui, value| {
            ui.add(DragValue::new(value).range(1..=127))
        }) {
            props.instrument = Some(InstrumentSource::SoundFont(SoundFontPreset {
                render_velocity: velocity,
                ..sf.clone()
            }));
        }
    });
    widgets::help(
        ui,
        "Every note is rendered at this velocity. A note's own velocity sets its hit volume instead, so it never counts twice.",
    );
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
    widgets::describe(response, "Pick any colour", "");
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

        widgets::field(ui, "Export", |ui| {
            ui.checkbox(&mut props.enabled, "Include this difficulty");
        });

        widgets::field(ui, "Match within", |ui| {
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
        widgets::help(
            ui,
            "How far a hit may sit from an object and still count as landing on it.",
        );

        widgets::field(ui, "Empty objects", |ui| {
            let fallback = props
                .fallback
                .and_then(|id| view.project.channel(id))
                .map_or("Project fallback", |c| c.name.as_str());
            ComboBox::from_id_salt("diff-fallback")
                .selected_text(fallback)
                .width(ui.available_width() - 8.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut props.fallback, None, "Project fallback");
                    for channel in &view.project.channels {
                        ui.selectable_value(&mut props.fallback, Some(channel.id), &channel.name);
                    }
                });
        });
        widgets::help(
            ui,
            "The channel that fills objects no hit lands on. The project fallback is set in File, Project settings.",
        );

        widgets::field(ui, "Slider ticks", |ui| {
            let picked = widgets::segmented(
                ui,
                props.tick_policy,
                &[
                    Segment {
                        value: TickPolicy::Ignore,
                        icon: "",
                        label: "Leave",
                        hint: "Hits on slider ticks are ignored in this difficulty",
                        shortcut: "",
                        enabled: true,
                    },
                    Segment {
                        value: TickPolicy::Render,
                        icon: "",
                        label: "Custom sound",
                        hint: "Hits on slider ticks become custom slidertick samples",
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

        widgets::field(ui, "Slider ends", |ui| {
            let mut mute = props.slider_end_mute.is_some();
            if ui.checkbox(&mut mute, "Mute ends without a hit").changed() {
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
                    widgets::help(
                        ui,
                        "A slider end is muted when it has no hit and sits on one of the chosen snaps.",
                    );
                    widgets::field(ui, "Shortest slider", |ui| {
                        if let Some(value) =
                            committed(ui, "min-length", rule.min_length_beats, |ui, value| {
                                ui.add(
                                    DragValue::new(value)
                                        .range(0.0..=256.0)
                                        .speed(0.1)
                                        .suffix(" beats")
                                        .update_while_editing(false),
                                )
                            })
                        {
                            rule.min_length_beats = value;
                        }
                    });
                    widgets::field(ui, "Spinners", |ui| {
                        ui.checkbox(&mut rule.spinner_ends, "Mute spinner ends too");
                    });
                    let priority = rule
                        .divisors
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(", ");
                    if let Some(text) = text_field(ui, "Snaps to test", &priority) {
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
                        ui.colored_label(
                            t::WARNING,
                            "Enter snap divisors separated by commas, such as 1, 2, 4.",
                        );
                    }
                    widgets::help(
                        ui,
                        "Snap divisors in the order they are tried. The first one an end sits on decides.",
                    );
                    widgets::field(ui, "Mute on", |ui| {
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
                    widgets::field(ui, "Muted set", |ui| {
                        ComboBox::from_id_salt("muted-set")
                            .selected_text(set_name(rule.sample_set))
                            .show_ui(ui, |ui| {
                                for set in std::iter::once(SampleSet::Auto).chain(SETS) {
                                    ui.selectable_value(&mut rule.sample_set, set, set_name(set));
                                }
                            });
                    });
                    widgets::field(ui, "Muted index", |ui| {
                        let mut use_index = rule.index.is_some();
                        if ui.checkbox(&mut use_index, "Set").changed() {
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
                    widgets::field(ui, "Muted volume", |ui| {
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
                        format!("{muted} ends muted right now"),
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
pub fn text_field(ui: &mut Ui, label: &str, original: &str) -> Option<String> {
    let id = ui.id().with(label);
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
    fn label(self) -> &'static str {
        match self {
            Self::Mixed => "Mixed",
            Self::ProjectDefault => "Project default",
            Self::SkinDefault => "Skin default",
            Self::Silent => "Silent (blank)",
            Self::File => "Custom file",
        }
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

fn origin_tag(from: hs_export::SliderSampleOrigin) -> &'static str {
    match from {
        hs_export::SliderSampleOrigin::Override => "override",
        hs_export::SliderSampleOrigin::ProjectDefault => "project default",
        hs_export::SliderSampleOrigin::Mapset => "mapset",
    }
}

fn resolved_slider_label(sample: &hs_export::ResolvedSliderSample) -> String {
    match sample {
        hs_export::ResolvedSliderSample::Skin => "Skin default".into(),
        hs_export::ResolvedSliderSample::Silent { from } => {
            format!("Silent ({})", origin_tag(*from))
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
                format!("{name} {volume_pct}% ({})", origin_tag(*from))
            } else {
                format!("{name} ({})", origin_tag(*from))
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
        format!("Selected slider body · {}", timecode(f64::from(times[0])))
    } else {
        format!("Selected slider bodies ({})", times.len())
    };
    widgets::section(ui, &title, |ui| {
        ui.add_enabled_ui(ready, |ui| {
            // Live effective playback readout (D-148): always shows what the slider
            // currently plays, whether from an override, project default, mapset file,
            // or skin default.
            if let Some(play) = single_play {
                widgets::field(ui, "Plays", |ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            if let Some(sample) = resolved_slider_audition(&play.slide)
                                && ui
                                    .small_button(t::icon(icons::PLAY).size(11.0))
                                    .on_hover_text("Play slide sample")
                                    .clicked()
                            {
                                emit(Intent::Job(Job::AuditionSliderSample {
                                    sample,
                                    set: play.set,
                                    sound: SliderSound::Slide,
                                }));
                            }
                            let text = format!(
                                "{} · {}",
                                set_name(play.set),
                                resolved_slider_label(&play.slide)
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
                                        .on_hover_text("Play whistle sample")
                                        .clicked()
                                {
                                    emit(Intent::Job(Job::AuditionSliderSample {
                                        sample,
                                        set: play.set,
                                        sound: SliderSound::Whistle,
                                    }));
                                }
                                let text = format!("Whistle · {}", resolved_slider_label(whistle));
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
                if custom > 0 {
                    summary.push(format!("{custom} custom"));
                }
                if silent > 0 {
                    summary.push(format!("{silent} silent"));
                }
                if whistles > 0 {
                    summary.push(format!("{whistles} whistle"));
                }
                let text = if summary.is_empty() {
                    "Skin default".to_owned()
                } else {
                    summary.join(" · ")
                };
                widgets::field(ui, "Plays", |ui| {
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
                    format!("Auto ({})", set_name(play.set))
                }
                (Some(set), _) => set_name(set).to_owned(),
                (None, _) => "Mixed".to_owned(),
            };
            let mut next_set = common_set;
            widgets::field(ui, "Sample set", |ui| {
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
            widgets::field(ui, "Whistle", |ui| {
                let label = if any_whistle && !all_whistle {
                    "Play sliderwhistle (mixed)"
                } else if !all_whistle && map_whistle {
                    "Play sliderwhistle (on in .osu)"
                } else {
                    "Play sliderwhistle"
                };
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
                (SliderSound::Slide, "Slide sample", true),
                (
                    SliderSound::Whistle,
                    "Whistle sample",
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
                                widgets::field(ui, label, |ui| {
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
                                            .on_hover_text("Play sample")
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
                                        if ui.button("Choose…").clicked() {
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
                                                format!(
                                                    "Currently: {}",
                                                    resolved_slider_label(sample)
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
                if ui.button("Clear override").clicked() {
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
            .map_or("Removed channel", |channel| channel.name.as_str())
    };
    let at = |time: Ms| timecode(f64::from(time));
    let span = |range: &Option<TimeRange>| {
        range.map_or_else(
            || "whole difficulty".into(),
            |range| format!("{}–{}", at(range.start), at(range.end)),
        )
    };
    let slider_file = |s: &Option<hs_core::SliderSample>| match s {
        Some(hs_core::SliderSample::File { path, .. }) => Some(path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )),
        Some(hs_core::SliderSample::Silent) => Some("silent".into()),
        Some(hs_core::SliderSample::SkinDefault) => Some("skin".into()),
        None => None,
    };
    match value {
        Override::AddEvent { channel, time } => {
            (format!("Added {} at {}", name(*channel), at(*time)), *time)
        }
        Override::RemoveEvent { channel, time } => (
            format!("Removed {} at {}", name(*channel), at(*time)),
            *time,
        ),
        Override::MuteChannel { channel, range } => (
            format!("Muted {}, {}", name(*channel), span(range)),
            range.map_or(0, |range| range.start),
        ),
        Override::ReplaceChannel { from, to, range } => (
            format!("{} plays as {}, {}", name(*from), name(*to), span(range)),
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
                details.push(format!("whistle: {w}"));
            }
            let suffix = if details.is_empty() {
                String::new()
            } else {
                format!(" ({})", details.join(", "))
            };
            (
                format!(
                    "Slider body {} {}{} at {}",
                    set_name(*sample_set),
                    if *whistle { "slide + whistle" } else { "slide" },
                    suffix,
                    at(*slider_time)
                ),
                *slider_time,
            )
        }
    }
}
