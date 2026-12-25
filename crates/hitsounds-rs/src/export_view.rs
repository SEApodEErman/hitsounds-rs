//! D-52: a full export workspace with a live plan and a changed-lines comparison.

use crate::{
    app::{Dialog, Intent},
    i18n, theme as t, views, widgets,
    worker::{Busy, Job},
};
use eframe::egui::{self, Align, Button, Context, Frame, Layout, ScrollArea, Ui, vec2};
use egui_phosphor::regular as icons;
use hs_core::project::{DefaultHitnormalSource, ExportSettings, SampleFormat, WriteMode};
use hs_export::{
    BackupEntry, ExportPlan, SampleFix, SampleIssue,
    export::{DiffExport, DiffStats},
};
use hs_session::CompletedExport;
use similar::{ChangeTag, TextDiff};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub struct ExportReview {
    mode: WriteMode,
    diffs: Vec<Difficulty>,
    samples: Vec<Sample>,
    problems: Vec<hs_export::Notice>,
    warnings: Vec<hs_export::Notice>,
    stale: Vec<String>,
    taken_over: Vec<String>,
}

struct Difficulty {
    file: String,
    label: String,
    /// The base hitsound difficulty (D-95).
    base: bool,
    stats: DiffStats,
}

struct Sample {
    name: String,
    mixes: Vec<hs_core::packing::SourceMix>,
    copied: bool,
    size: usize,
    issues: Vec<SampleIssue>,
    fixes: Vec<SampleFix>,
}

impl ExportReview {
    pub fn new(plan: &ExportPlan) -> Self {
        Self {
            mode: plan.mode,
            diffs: plan
                .diffs
                .iter()
                .map(|d| Difficulty {
                    file: d.file.clone(),
                    label: d.label.clone(),
                    base: d.base,
                    stats: d.stats.clone(),
                })
                .collect(),
            samples: plan
                .samples
                .iter()
                .map(|s| Sample {
                    name: s.name.clone(),
                    mixes: s.mixes.clone(),
                    copied: s.copied,
                    size: s.size,
                    issues: s.issues.clone(),
                    fixes: s.fixes.clone(),
                })
                .collect(),
            problems: plan.problems.clone(),
            warnings: plan.warnings.clone(),
            stale: plan.stale.clone(),
            taken_over: plan.taken_over.clone(),
        }
    }
}

pub struct LineDiff {
    file: String,
    label: String,
    rows: Vec<Line>,
}

struct Line {
    number: usize,
    added: bool,
    text: String,
}

impl LineDiff {
    pub fn new(diff: &DiffExport) -> Self {
        let changes = TextDiff::configure()
            .timeout(Duration::from_secs(1))
            .diff_lines(&diff.original, &diff.updated);
        let rows = changes
            .iter_all_changes()
            .filter_map(|line| {
                let (added, index) = match line.tag() {
                    ChangeTag::Equal => return None,
                    ChangeTag::Insert => (true, line.new_index()?),
                    ChangeTag::Delete => (false, line.old_index()?),
                };
                Some(Line {
                    added,
                    number: index + 1,
                    text: line.value().trim_end_matches(['\r', '\n']).into(),
                })
            })
            .collect();
        Self {
            file: diff.file.clone(),
            label: diff.label.clone(),
            rows,
        }
    }
}

/// A difficulty as the export view lists it, with its include switch (D-94).
#[derive(Debug, Clone, PartialEq)]
pub struct Included {
    pub file: String,
    pub label: String,
    /// The `.osu` file is in the mapset.
    pub exists: bool,
    pub enabled: bool,
}

impl Included {
    pub fn list(view: &crate::worker::ProjectView) -> Vec<Self> {
        view.project
            .diffs
            .iter()
            .map(|d| Self {
                file: d.file.clone(),
                label: d.label.clone(),
                exists: view.available_diffs.contains(&d.file),
                enabled: d.enabled,
            })
            .collect()
    }

    /// D-173: a missing difficulty can be switched off, so it no longer blocks the
    /// export, but never back on.
    pub fn can_toggle(&self) -> bool {
        self.exists || self.enabled
    }
}

/// What a preview is built from: the export options and which difficulties to write.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportRequest {
    pub settings: ExportSettings,
    /// Each difficulty's file and whether it is included (D-94).
    pub included: Vec<(String, bool)>,
}

pub struct ExportPage {
    options: ExportSettings,
    included: Vec<Included>,
    requested: Option<ExportRequest>,
    build_at: f64,
    review: Option<Box<ExportReview>>,
    comparison: Option<LineDiff>,
    completed: Option<CompletedExport>,
    error: Option<String>,
    /// Backup id awaiting inline confirmation before restoring (D-149).
    confirm_restore: Option<String>,
}

impl ExportPage {
    pub fn new(options: ExportSettings, included: Vec<Included>) -> Self {
        Self {
            options,
            included,
            requested: None,
            build_at: 0.0,
            review: None,
            comparison: None,
            completed: None,
            error: None,
            confirm_restore: None,
        }
    }

    /// Takes the project's *Default hitnormal* and *Slider sounds* when Project settings
    /// changed them while this page is open, and rebuilds the preview (D-158).
    pub fn sync_project_options(&mut self, export: &ExportSettings) {
        if self.options.default_hitnormal == export.default_hitnormal
            && self.options.slider_samples == export.slider_samples
        {
            return;
        }
        self.options.default_hitnormal = export.default_hitnormal.clone();
        self.options.slider_samples = export.slider_samples.clone();
        self.completed = None;
        self.invalidate();
    }

    pub fn invalidate(&mut self) {
        self.requested = None;
        self.review = None;
        self.comparison = None;
        self.error = None;
    }

    fn request(&self) -> ExportRequest {
        ExportRequest {
            settings: self.options.clone(),
            included: self
                .included
                .iter()
                .map(|d| (d.file.clone(), d.enabled))
                .collect(),
        }
    }

    fn current(&self) -> bool {
        self.requested.as_ref() == Some(&self.request())
    }

    pub fn build(&mut self, ctx: &Context, now: f64) -> Option<Job> {
        if self.current() || self.completed.is_some() {
            return None;
        }
        if now < self.build_at {
            ctx.request_repaint_after(Duration::from_secs_f64(self.build_at - now));
            return None;
        }
        let request = self.request();
        self.requested = Some(request.clone());
        Some(Job::BuildExport(request))
    }

    pub fn review(&mut self, review: Box<ExportReview>) {
        if self.current() {
            self.review = Some(review);
        }
    }

    pub fn compare(&mut self, diff: LineDiff) {
        if self.review.is_some() {
            self.comparison = Some(diff);
        }
    }

    pub fn hide_diff(&mut self) {
        self.comparison = None;
    }

    pub fn finish(&mut self, report: CompletedExport) {
        self.completed = Some(report);
        self.review = None;
        self.comparison = None;
        self.confirm_restore = None;
    }

    pub fn restored(&mut self) {
        self.completed = None;
        self.confirm_restore = None;
        self.invalidate();
    }

    pub fn fail(&mut self, error: String) {
        self.review = None;
        self.comparison = None;
        self.confirm_restore = None;
        self.error = Some(error);
    }

    pub fn can_write(&self) -> bool {
        self.current()
            && self
                .review
                .as_ref()
                .is_some_and(|plan| plan.problems.is_empty() && !plan.diffs.is_empty())
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        now: f64,
        busy: Option<Busy>,
        reduced: bool,
        backups: &[BackupEntry],
        emit: views::Emit<'_>,
    ) {
        if self
            .confirm_restore
            .as_deref()
            .is_some_and(|id| !backups.iter().any(|b| b.id == id))
        {
            self.confirm_restore = None;
        }
        let locked = busy.is_some_and(Busy::locks_export);
        egui::TopBottomPanel::top("export-title")
            .frame(Frame::new().fill(t::CHROME).inner_margin(t::SPACE))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !locked,
                            Button::new((t::icon(icons::ARROW_LEFT), i18n::t("export-back"))),
                        )
                        .clicked()
                    {
                        emit(Intent::CloseExport);
                    }
                    ui.label(t::display(i18n::t("export-title"), t::HEADING_SIZE));
                    if let Some(busy) = busy {
                        views::activity(ui, reduced);
                        ui.label(t::muted(busy.label()));
                    }
                });
            });
        egui::SidePanel::left("export-options")
            .resizable(false)
            .exact_width(t::EXPORT_OPTIONS_WIDTH.min(ctx.content_rect().width() * 0.41))
            .frame(Frame::new().fill(t::SURFACE).inner_margin(t::GUTTER))
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    let before = self.request();
                    ui.add_enabled_ui(!locked, |ui| {
                        options(ui, &mut self.options, &mut self.included, emit)
                    });
                    if self.request() != before {
                        self.completed = None;
                        self.confirm_restore = None;
                        self.invalidate();
                        // Coalesce consecutive changes from a number drag.
                        self.build_at = now + t::OPTION_DEBOUNCE;
                        ctx.request_repaint_after(Duration::from_secs_f64(t::OPTION_DEBOUNCE));
                    }
                    backups_section(ui, backups, busy.is_none(), &mut self.confirm_restore, emit);
                });
            });
        egui::CentralPanel::default()
            .frame(Frame::new().fill(t::BASE).inner_margin(t::GUTTER))
            .show(ctx, |ui| {
                if let Some(report) = &self.completed {
                    done(
                        ui,
                        report,
                        // Changing an option drops the result, so these are the options
                        // it was made with.
                        self.options.write_mode,
                        backups,
                        busy.is_none(),
                        &mut self.confirm_restore,
                        emit,
                    );
                } else if let Some(error) = &self.error {
                    ui.label(t::display(i18n::t("export-error-title"), t::HEADING_SIZE));
                    ui.colored_label(t::ERROR, error);
                    if ui
                        .add_enabled(
                            busy.is_none(),
                            Button::new(i18n::t("export-refresh-preview")),
                        )
                        .clicked()
                    {
                        self.invalidate();
                    }
                } else if let Some(plan) = &self.review {
                    self.preview(ui, plan, busy, emit);
                } else {
                    ui.horizontal(|ui| {
                        views::activity(ui, reduced);
                        ui.label(t::display(i18n::t("export-preparing"), t::HEADING_SIZE));
                    });
                    ui.label(t::muted(i18n::t("export-preparing-detail")));
                }
            });
    }

    fn preview(&self, ui: &mut Ui, plan: &ExportReview, busy: Option<Busy>, emit: views::Emit<'_>) {
        let count = plan.diffs.iter().filter(|d| !d.base).count();
        let base = plan.diffs.iter().any(|d| d.base);
        ui.horizontal_wrapped(|ui| {
            ui.label(t::display(i18n::t("export-review"), t::HEADING_SIZE));
            widgets::tag(ui, counted("export-difficulties", count), t::ACCENT);
            if base {
                widgets::tag(ui, i18n::t("export-base-tag"), t::DIFFICULTY);
            }
            widgets::tag(ui, counted("export-samples", plan.samples.len()), t::MUTED);
        });
        ui.add_enabled_ui(busy.is_none() && self.can_write(), |ui| {
            if t::primary(
                ui,
                (t::icon(icons::EXPORT), write_label(plan.mode, count, base)),
            )
            .clicked()
            {
                emit(Intent::Job(Job::WriteExport));
            }
        });
        ui.add_space(t::GAP);
        ScrollArea::vertical()
            .id_salt("export-review")
            .show(ui, |ui| {
                if !plan.problems.is_empty() {
                    ui.label(t::display(i18n::t("export-blocked"), t::TITLE_SIZE).color(t::ERROR));
                    for problem in &plan.problems {
                        ui.colored_label(t::ERROR, crate::notice_text::export(problem));
                    }
                }
                if !plan.warnings.is_empty() {
                    // Stable ids (not the localized title), so open state survives a
                    // language switch (D-151).
                    egui::CollapsingHeader::new(counted("export-warnings", plan.warnings.len()))
                        .id_salt("export-warnings-list")
                        .show(ui, |ui| {
                            for warning in &plan.warnings {
                                ui.colored_label(t::WARNING, crate::notice_text::export(warning));
                            }
                        });
                }
                if plan.mode == WriteMode::Direct && plan.diffs.iter().any(|d| d.stats.empty > 0) {
                    ui.label(t::muted(i18n::t("export-empty-edges")));
                }
                if plan.diffs.is_empty() && plan.problems.is_empty() {
                    ui.label(t::muted(i18n::t("export-choose-difficulty")));
                }
                for diff in &plan.diffs {
                    ui.push_id(&diff.file, |ui| {
                        ui.separator();
                        ui.label(t::display(&diff.label, t::TITLE_SIZE));
                        let s = &diff.stats;
                        if diff.base {
                            // Every circle carries a hit, so the projection counts say nothing.
                            ui.label(t::meta(&diff.file, t::DIM));
                            ui.label(t::muted(i18n::tf(
                                "export-stats-base",
                                &[
                                    ("edges", s.edges.into()),
                                    ("greenlines", s.greenlines_after.into()),
                                ],
                            )));
                        } else {
                            let changed = [
                                ("objects", s.objects_changed.into()),
                                ("before", s.greenlines_before.into()),
                                ("after", s.greenlines_after.into()),
                                ("removed", s.greenlines_removed.into()),
                            ];
                            let key = if s.greenlines_removed > 0 {
                                "export-stats-changed-removed"
                            } else {
                                "export-stats-changed"
                            };
                            ui.label(t::muted(i18n::tf(key, &changed)));
                            let matched = [
                                ("matched", s.matched.into()),
                                ("fallback", s.fallback.into()),
                                ("muted", s.muted.into()),
                                ("empty", s.empty.into()),
                                ("orphaned", s.orphaned.into()),
                            ];
                            ui.label(t::meta(i18n::tf("export-stats-matching", &matched), t::DIM));
                        }
                        if s.ticks > 0 || s.slider_bodies > 0 {
                            ui.label(t::muted(i18n::tf(
                                "export-stats-sliders",
                                &[
                                    ("ticks", s.ticks.into()),
                                    ("bodies", s.slider_bodies.into()),
                                ],
                            )));
                        }
                        if let Some(comparison) = self
                            .comparison
                            .as_ref()
                            .filter(|item| item.file == diff.file)
                        {
                            if ui.button(i18n::t("export-hide-comparison")).clicked() {
                                emit(Intent::HideExportDiff);
                            }
                            show_diff(ui, comparison);
                        } else if ui
                            .add_enabled(busy.is_none(), Button::new(i18n::t("export-compare")))
                            .clicked()
                        {
                            emit(Intent::Job(Job::ReadDiff(diff.file.clone())));
                        }
                    });
                }
                ui.separator();
                egui::CollapsingHeader::new(counted(
                    "export-generated-samples",
                    plan.samples.len(),
                ))
                .id_salt("export-samples-list")
                .show(ui, |ui| {
                    if plan.samples.is_empty() {
                        ui.label(t::muted(i18n::t("export-skin-samples")));
                    }
                    for sample in &plan.samples {
                        ui.label(t::display(&sample.name, t::TITLE_SIZE));
                        ui.label(t::muted(i18n::tf(
                            "export-sample-size",
                            &[
                                (
                                    "content",
                                    crate::notice_text::sample_content(
                                        &sample.mixes,
                                        sample.copied,
                                    )
                                    .into(),
                                ),
                                ("bytes", sample.size.into()),
                            ],
                        )));
                        for issue in &sample.issues {
                            ui.colored_label(t::WARNING, sample_issue(issue));
                        }
                        for fix in &sample.fixes {
                            let message = match fix {
                                SampleFix::TrimmedLeadingSilence { ms } => i18n::tf(
                                    "export-fix-trimmed",
                                    &[("ms", format!("{ms:.1}").into())],
                                ),
                                SampleFix::PaddedTo { ms } => i18n::tf(
                                    "export-fix-padded",
                                    &[("ms", format!("{ms:.1}").into())],
                                ),
                            };
                            ui.colored_label(t::ACCENT, message);
                        }
                    }
                });
                for (key, files) in [
                    ("export-stale-files", &plan.stale),
                    ("export-taken-over", &plan.taken_over),
                ] {
                    if !files.is_empty() {
                        egui::CollapsingHeader::new(counted(key, files.len()))
                            .id_salt(key)
                            .show(ui, |ui| {
                                for file in files {
                                    ui.label(t::muted(file));
                                }
                            });
                    }
                }
            });
    }
}

fn options(
    ui: &mut Ui,
    options: &mut ExportSettings,
    included: &mut Vec<Included>,
    emit: views::Emit<'_>,
) {
    widgets::section(ui, &i18n::t("export-where"), |ui| {
        ui.radio_value(
            &mut options.write_mode,
            WriteMode::Direct,
            i18n::t("export-mode-direct"),
        );
        widgets::help(ui, &i18n::t("export-mode-direct-help"));
        ui.radio_value(
            &mut options.write_mode,
            WriteMode::HitsoundOnly,
            i18n::t("export-mode-copies"),
        );
        widgets::help(ui, &i18n::t("export-mode-copies-help"));
        // D-95, D-160: the base layer as one hitsound difficulty, the way hitsounds were
        // made before tools wrote into every difficulty. It goes wherever the mode above
        // writes, so it sits with the modes, set apart so it does not read as a third
        // radio choice.
        ui.add_space(t::SMALL);
        ui.separator();
        ui.add_space(t::SMALL);
        ui.checkbox(&mut options.base_hitsound_diff, i18n::t("export-base-only"));
        widgets::help(
            ui,
            &i18n::t(match options.write_mode {
                WriteMode::Direct => "export-base-only-help-direct",
                WriteMode::HitsoundOnly => "export-base-only-help-copies",
            }),
        );
    });
    // D-94: which difficulties to write, the same switch as each difficulty's Rules.
    widgets::section(ui, &i18n::t("export-what"), |ui| {
        if included.is_empty() {
            widgets::help(ui, &i18n::t("export-no-difficulties"));
        }
        let mut removed = None;
        for diff in included.iter_mut() {
            let label = if diff.exists {
                diff.label.clone()
            } else {
                i18n::tf(
                    "export-file-missing",
                    &[("difficulty", diff.label.as_str().into())],
                )
            };
            ui.horizontal(|ui| {
                let response = ui.add_enabled(
                    diff.can_toggle(),
                    egui::Checkbox::new(&mut diff.enabled, label),
                );
                widgets::describe(response, &diff.file, "");
                // D-190: a missing difficulty can leave the project from here too.
                if !diff.exists
                    && t::icon_button(ui, icons::TRASH, &i18n::t("review-remove-difficulty"))
                        .clicked()
                {
                    emit(Intent::Job(Job::Edit(hs_core::Edit::RemoveDiff {
                        file: diff.file.clone(),
                    })));
                    removed = Some(diff.file.clone());
                }
            });
        }
        if let Some(file) = removed {
            included.retain(|d| d.file != file);
        }
        widgets::help(ui, &i18n::t("export-what-help"));
    });
    // D-160: the rarely changed options sit behind one collapsed header, with a one-line
    // summary of anything that differs from the defaults while it is closed.
    let advanced =
        egui::CollapsingHeader::new(t::display(i18n::t("export-advanced"), t::TITLE_SIZE))
            // A stable id, so the open state survives a language switch (D-151).
            .id_salt("export-advanced")
            .default_open(false)
            .show(ui, |ui| {
                // D-69: the file type of generated samples, as in Mapping Tools' Hitsound Studio.
                widgets::section(ui, &i18n::t("export-sample-files"), |ui| {
                    format_field(
                        ui,
                        &i18n::t("export-format-single"),
                        "single-format",
                        &mut options.single_format,
                        true,
                    );
                    format_field(
                        ui,
                        &i18n::t("export-format-mixed"),
                        "mixed-format",
                        &mut options.mixed_format,
                        false,
                    );
                    widgets::help(ui, &i18n::t("export-format-help"));
                    if options.single_format == SampleFormat::Ogg
                        || options.mixed_format == SampleFormat::Ogg
                    {
                        widgets::help(ui, &i18n::t("export-ogg-help"));
                    }
                });
                widgets::section(ui, &i18n::t("export-indices"), |ui| {
                    widgets::field(ui, &i18n::t("export-start-at"), |ui| {
                        ui.add(
                            egui::DragValue::new(&mut options.first_custom_index)
                                .range(1..=i32::MAX as u32)
                                .update_while_editing(false),
                        );
                    });
                    widgets::field(ui, &i18n::t("export-ticks-start-at"), |ui| {
                        ui.add(
                            egui::DragValue::new(&mut options.body_sample_first_index)
                                .range(1..=i32::MAX as u32)
                                .update_while_editing(false),
                        );
                    });
                    widgets::help(ui, &i18n::t("export-indices-help"));
                    ui.checkbox(&mut options.allow_growth, i18n::t("export-allow-growth"));
                });
                widgets::section(ui, &i18n::t("export-mixing"), |ui| {
                    widgets::field(ui, &i18n::t("export-group-within"), |ui| {
                        ui.add(
                            egui::DragValue::new(&mut options.grouping_leniency_ms)
                                .range(0.0..=250.0)
                                .max_decimals(2)
                                .suffix(" ms")
                                .update_while_editing(false),
                        );
                    });
                    widgets::help(ui, &i18n::t("export-group-help"));
                    // D-158: the value is a project setting, so one click opens its dialog.
                    configure_row(
                        ui,
                        &i18n::t("export-default-hitnormal"),
                        &default_hitnormal_summary(&options.default_hitnormal),
                        emit,
                    );
                    widgets::help(ui, &i18n::t("export-default-hitnormal-help"));
                });
                widgets::section(ui, &i18n::t("export-checks"), |ui| {
                    ui.checkbox(&mut options.auto_fix, i18n::t("export-auto-fix"));
                    configure_row(
                        ui,
                        &i18n::t("export-slider-sounds"),
                        &slider_defaults_summary(&options.slider_samples),
                        emit,
                    );
                    widgets::help(ui, &i18n::t("export-slider-sounds-help"));
                    ui.checkbox(
                        &mut options.remove_redundant_greenlines,
                        i18n::t("export-remove-greenlines"),
                    )
                    .on_hover_text(i18n::t("export-remove-greenlines-hint"));
                    if options.write_mode == WriteMode::Direct {
                        ui.checkbox(&mut options.take_over_samples, i18n::t("export-take-over"));
                    }
                });
            });
    if advanced.fully_closed() {
        widgets::help(ui, &advanced_summary(options));
    }
    brainrot(ui, options);
}

/// The hidden combo option (D-217): a bare "67" that turns into its checkbox when clicked.
/// It shows only while the export writes a difficulty the option changes. Neither text is
/// translated, since both are the joke.
fn brainrot(ui: &mut Ui, options: &mut ExportSettings) {
    if options.write_mode == WriteMode::Direct && !options.base_hitsound_diff {
        return;
    }
    let found = egui::Id::new("export-brainrot-found");
    if options.brainrot || ui.data(|data| data.get_temp(found).unwrap_or(false)) {
        // Also found when the project had it on, so unticking it keeps the checkbox.
        ui.data_mut(|data| data.insert_temp(found, true));
        ui.checkbox(&mut options.brainrot, "brainrot");
    } else if ui
        .add(Button::new(t::muted("67")).frame_when_inactive(false))
        .clicked()
    {
        ui.data_mut(|data| data.insert_temp(found, true));
    }
}

/// One line naming the Advanced options that differ from the defaults, or
/// `"Using defaults"` when none do (D-160). Shown under the closed *Advanced options* header.
fn advanced_summary(options: &ExportSettings) -> String {
    let defaults = ExportSettings::default();
    let mut parts: Vec<String> = Vec::new();
    if options.single_format != defaults.single_format
        || options.mixed_format != defaults.mixed_format
    {
        parts.push(if options.single_format == options.mixed_format {
            format_label(options.single_format)
        } else {
            format!(
                "{} / {}",
                format_label(options.single_format),
                format_label(options.mixed_format)
            )
        });
    }
    if options.first_custom_index != defaults.first_custom_index {
        let index = options.first_custom_index;
        parts.push(i18n::tf(
            "export-summary-start-index",
            &[("index", index.into())],
        ));
    }
    if options.body_sample_first_index != defaults.body_sample_first_index {
        let index = options.body_sample_first_index;
        parts.push(i18n::tf(
            "export-summary-ticks-from",
            &[("index", index.into())],
        ));
    }
    if options.allow_growth != defaults.allow_growth {
        parts.push(i18n::t("export-summary-no-new-indices"));
    }
    if (options.grouping_leniency_ms - defaults.grouping_leniency_ms).abs() > 1e-9 {
        let ms = options.grouping_leniency_ms.to_string();
        parts.push(i18n::tf(
            "export-summary-group-within",
            &[("ms", ms.into())],
        ));
    }
    if options.default_hitnormal != defaults.default_hitnormal {
        parts.push(i18n::t("export-summary-default-hitnormal"));
    }
    if options.slider_samples != defaults.slider_samples {
        parts.push(i18n::t("export-summary-slider-sounds"));
    }
    if options.auto_fix != defaults.auto_fix {
        parts.push(i18n::t("export-summary-auto-fix-off"));
    }
    if options.remove_redundant_greenlines != defaults.remove_redundant_greenlines {
        parts.push(i18n::t("export-summary-keeps-greenlines"));
    }
    // The checkbox only exists when writing into the mapset.
    if options.write_mode == WriteMode::Direct && options.take_over_samples {
        parts.push(i18n::t("export-summary-replaces-samples"));
    }
    if parts.is_empty() {
        i18n::t("export-summary-defaults")
    } else {
        parts.join(" · ")
    }
}

/// A message whose `$count` picks a Fluent plural form (D-151), such as "3 samples".
fn counted(key: &str, count: usize) -> String {
    i18n::tf(key, &[("count", count.into())])
}

fn sample_issue(issue: &SampleIssue) -> String {
    let ms = |ms: &f64| format!("{ms:.1}");
    match issue {
        SampleIssue::TooShort { ms: value } => {
            i18n::tf("export-issue-too-short", &[("ms", ms(value).into())])
        }
        SampleIssue::LatePeak { ms: value } => {
            i18n::tf("export-issue-late-peak", &[("ms", ms(value).into())])
        }
        SampleIssue::SilentNotBlank => i18n::t("export-issue-silent-not-blank"),
        SampleIssue::TooSmall { bytes } => {
            i18n::tf("export-issue-too-small", &[("bytes", (*bytes).into())])
        }
    }
}

/// The write button names what it will do (workspace.md §5.7).
/// Each case is one whole message, so a language can order both objects around the verb.
fn write_label(mode: WriteMode, count: usize, base: bool) -> String {
    let key = match (mode, count, base) {
        (_, 0, true) => return i18n::t("export-write-base-only"),
        (WriteMode::Direct, _, true) => "export-write-direct-with-base",
        (WriteMode::HitsoundOnly, _, true) => "export-write-copies-with-base",
        (WriteMode::Direct, _, false) => "export-write-direct",
        (WriteMode::HitsoundOnly, _, false) => "export-write-copies",
    };
    counted(key, count)
}

/// A setting that lives in Project settings (D-158): a button that opens that dialog, with
/// the value on its own line below, wrapped rather than cut short, so it reads in full in
/// the narrow options column.
fn configure_row(ui: &mut Ui, label: &str, value: &str, emit: views::Emit<'_>) {
    widgets::field(ui, label, |ui| {
        let button = ui.small_button(i18n::t("export-configure"));
        if widgets::describe(button, &i18n::t("export-configure-hint"), "").clicked() {
            emit(Intent::Show(Dialog::Project));
        }
    });
    ui.add(egui::Label::new(egui::RichText::new(value).color(t::TEXT)).wrap());
}

/// Short one-line summary of the project's default slider sounds for the Export page (D-142).
pub fn slider_defaults_summary(defaults: &hs_core::SliderDefaults) -> String {
    use hs_core::packing::SliderSound;
    if defaults.is_all_default() {
        return i18n::t("export-slider-skin-defaults");
    }
    let describe = |sample: &hs_core::SliderSample| match sample {
        hs_core::SliderSample::SkinDefault => i18n::t("export-slider-skin"),
        hs_core::SliderSample::Silent => i18n::t("export-slider-silent"),
        hs_core::SliderSample::File { path, .. } => path.file_name().map_or_else(
            || i18n::t("export-slider-custom"),
            |n| n.to_string_lossy().into_owned(),
        ),
    };
    let mut parts = Vec::new();
    for (sound, name) in [
        (SliderSound::Slide, "export-slider-slide"),
        (SliderSound::Whistle, "export-slider-whistle"),
        (SliderSound::Tick, "export-slider-tick"),
    ] {
        let group = defaults.for_sound(sound);
        if group.all.is_skin_default() && !group.has_overrides() {
            continue;
        }
        let key = if group.has_overrides() {
            "export-slider-part-per-set"
        } else {
            "export-slider-part"
        };
        let args = [
            ("sound", i18n::t(name).into()),
            ("sample", describe(&group.all).into()),
        ];
        parts.push(i18n::tf(key, &args));
    }
    if parts.is_empty() {
        i18n::t("export-slider-skin-defaults")
    } else {
        parts.join(" · ")
    }
}

/// How the hitnormal under a lone addition is described in Project settings and Export
/// (D-78, D-91); a custom file by its name (D-202).
pub fn addition_only_label(choice: &DefaultHitnormalSource) -> String {
    i18n::t(match choice {
        DefaultHitnormalSource::Difficulty => "export-lone-difficulty-set",
        DefaultHitnormalSource::AdditionsSet => "export-lone-additions-set",
        DefaultHitnormalSource::SkinSoft => "export-lone-skin-soft",
        DefaultHitnormalSource::SkinNormal => "export-lone-skin-normal",
        DefaultHitnormalSource::SkinDrum => "export-lone-skin-drum",
        DefaultHitnormalSource::Silent => "export-lone-silent",
        DefaultHitnormalSource::File { path } => {
            return path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
        }
    })
}

/// The name of what empty objects play (D-18, D-202): a channel, the default
/// hitnormal's sound, or `none` when nothing is set.
pub(crate) fn fallback_label(
    project: &hs_core::Project,
    target: hs_core::FallbackTarget,
    none: impl FnOnce() -> String,
) -> String {
    match target {
        hs_core::FallbackTarget::None => none(),
        hs_core::FallbackTarget::Channel(id) => project
            .channel(id)
            .map_or_else(none, |channel| channel.name.clone()),
        hs_core::FallbackTarget::DefaultHitnormal => i18n::t("project-default-hitnormal"),
    }
}

/// The project's default hitnormal in one line for the Export page (D-202): its sound,
/// and for a custom file its set and volume, then whether it layers under other
/// hitnormals. `soft-hn.wav · Soft · 60% · also under hitnormals`.
pub fn default_hitnormal_summary(default: &hs_core::DefaultHitnormal) -> String {
    let mut parts = vec![addition_only_label(&default.source)];
    if default.file().is_some() {
        if default.sample_set != osu_format::SampleSet::Auto {
            parts.push(
                match default.sample_set {
                    osu_format::SampleSet::Normal => "Normal",
                    osu_format::SampleSet::Soft => "Soft",
                    _ => "Drum",
                }
                .to_owned(),
            );
        }
        parts.push(match default.volume {
            Some(v) => format!("{:.0}%", v * 100.0),
            None => i18n::t("export-dh-match-hit"),
        });
    }
    if default.merge_with_hitnormals && !default.is_silent() {
        parts.push(i18n::t("export-dh-layered"));
    }
    parts.join(" · ")
}

fn format_label(format: SampleFormat) -> String {
    i18n::t(match format {
        SampleFormat::Source => "export-format-source",
        SampleFormat::Wav16 => "export-format-wav16",
        SampleFormat::WavFloat => "export-format-wav-float",
        SampleFormat::Ogg => "export-format-ogg",
    })
}

fn format_field(ui: &mut Ui, label: &str, id: &str, value: &mut SampleFormat, single: bool) {
    widgets::field(ui, label, |ui| {
        egui::ComboBox::from_id_salt(id)
            .selected_text(format_label(*value))
            .show_ui(ui, |ui| {
                // A mix has no single source to follow.
                let choices: &[SampleFormat] = if single {
                    &[
                        SampleFormat::Source,
                        SampleFormat::Wav16,
                        SampleFormat::WavFloat,
                        SampleFormat::Ogg,
                    ]
                } else {
                    &[
                        SampleFormat::Wav16,
                        SampleFormat::WavFloat,
                        SampleFormat::Ogg,
                    ]
                };
                for &choice in choices {
                    ui.selectable_value(value, choice, format_label(choice));
                }
            });
    });
}

fn show_diff(ui: &mut Ui, diff: &LineDiff) {
    ui.separator();
    ui.label(t::display(
        i18n::tf(
            "export-changed-lines",
            &[("difficulty", diff.label.as_str().into())],
        ),
        t::TITLE_SIZE,
    ));
    if diff.rows.is_empty() {
        ui.label(t::muted(i18n::t("export-no-changed-lines")));
        return;
    }
    ScrollArea::both()
        .id_salt("changed-lines")
        .max_height(t::DIFF_VIEW_HEIGHT)
        .show_rows(ui, t::DIFF_LINE_HEIGHT, diff.rows.len(), |ui, range| {
            // `show_rows` places rows by `DIFF_LINE_HEIGHT` alone, so each row must take
            // exactly that height. `with_layout` would take all the height left in the
            // scroll area and centre the line in it, pushing every row a viewport apart.
            ui.spacing_mut().item_spacing.y = 0.0;
            for line in &diff.rows[range] {
                let (sign, colour) = if line.added {
                    ('+', t::MATCHED)
                } else {
                    ('−', t::ERROR)
                };
                let row = vec2(ui.available_width(), t::DIFF_LINE_HEIGHT);
                ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Center), |ui| {
                    ui.label(t::meta(format!("{sign} {:>5}", line.number), colour));
                    ui.add(egui::Label::new(t::meta(&line.text, colour)).extend());
                });
            }
        });
}

fn done(
    ui: &mut Ui,
    completed: &CompletedExport,
    mode: WriteMode,
    backups: &[BackupEntry],
    ready: bool,
    confirm_restore: &mut Option<String>,
    emit: views::Emit<'_>,
) {
    let report = &completed.report;
    ui.label(t::display(i18n::t("export-complete"), t::HEADING_SIZE));
    ui.label(t::muted(i18n::tf(
        "export-complete-counts",
        &[
            ("diffs", report.diffs_written.into()),
            ("samples", report.samples_written.into()),
            ("removed", report.files_removed.into()),
        ],
    )));
    ui.label(t::meta(i18n::t("export-output-folder"), t::DIM));
    views::path_label(ui, &report.out_dir);
    // Opens the folder the files were written to (D-160).
    if ui
        .button((t::icon(icons::FOLDER_OPEN), i18n::t("export-open-output")))
        .clicked()
    {
        emit(Intent::OpenFolder(report.out_dir.clone()));
    }
    if let Some(backup) = &report.backup_dir {
        ui.label(t::meta(i18n::t("export-backup-folder"), t::DIM));
        views::path_label(ui, backup);
        if let Some(entry) = backup
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|id| backups.iter().find(|b| b.id == id))
        {
            ui.add_space(t::SMALL);
            if confirm_restore.as_deref() == Some(entry.id.as_str()) {
                restore_confirm_inline(ui, entry, ready, confirm_restore, emit);
            } else if ui
                .add_enabled(
                    ready,
                    Button::new((
                        t::icon(icons::ARROW_COUNTER_CLOCKWISE),
                        i18n::t("export-restore-this"),
                    )),
                )
                .clicked()
            {
                *confirm_restore = Some(entry.id.clone());
            }
        }
    }
    // Only a direct write changes the mapset osu!stable has loaded (D-160).
    if mode == WriteMode::Direct {
        ui.add_space(t::SMALL);
        widgets::help(ui, &i18n::t("export-reload-hint"));
    }
    if let Some(warning) = &completed.warning {
        ui.colored_label(t::WARNING, crate::notice_text::session(warning));
    }
}

/// Lists direct-export backups and lets the user restore one into the mapset (D-149).
fn backups_section(
    ui: &mut Ui,
    backups: &[BackupEntry],
    ready: bool,
    confirm_restore: &mut Option<String>,
    emit: views::Emit<'_>,
) {
    const VISIBLE: usize = 5;
    let heading = if backups.is_empty() {
        i18n::t("export-backups")
    } else {
        counted("export-backups-count", backups.len())
    };
    widgets::section(ui, &heading, |ui| {
        if backups.is_empty() {
            widgets::help(ui, &i18n::t("export-backups-empty"));
            return;
        }
        let now_ms = now_unix_ms();
        let tz_offset = local_utc_offset_secs();
        let (recent, older) = backups.split_at(backups.len().min(VISIBLE));
        for entry in recent {
            backup_row(ui, entry, now_ms, tz_offset, ready, confirm_restore, emit);
        }
        if !older.is_empty() {
            egui::CollapsingHeader::new(counted("export-older-backups", older.len()))
                .id_salt("export-older-backups-list")
                .show(ui, |ui| {
                    for entry in older {
                        backup_row(ui, entry, now_ms, tz_offset, ready, confirm_restore, emit);
                    }
                });
        }
    });
}

fn backup_row(
    ui: &mut Ui,
    entry: &BackupEntry,
    now_ms: u64,
    tz_offset_secs: i64,
    ready: bool,
    confirm_restore: &mut Option<String>,
    emit: views::Emit<'_>,
) {
    ui.push_id(&entry.id, |ui| {
        ui.horizontal(|ui| {
            let summary = backup_summary(entry);
            let stamp = format_backup_time(entry.created_ms, now_ms, tz_offset_secs);
            ui.vertical(|ui| {
                let title = ui.label(t::meta(&stamp, t::TEXT));
                let sub = ui.label(t::meta(&summary, t::DIM));
                let tooltip = backup_tooltip(entry);
                title.on_hover_text(&tooltip);
                sub.on_hover_text(tooltip);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let confirming = confirm_restore.as_deref() == Some(entry.id.as_str());
                if !confirming
                    && ui
                        .add_enabled(ready, Button::new(i18n::t("export-restore")))
                        .on_hover_text(i18n::t("export-restore-hint"))
                        .clicked()
                {
                    *confirm_restore = Some(entry.id.clone());
                }
            });
        });
        if confirm_restore.as_deref() == Some(entry.id.as_str()) {
            restore_confirm_inline(ui, entry, ready, confirm_restore, emit);
        }
        ui.add_space(t::SMALL);
    });
}

fn restore_confirm_inline(
    ui: &mut Ui,
    entry: &BackupEntry,
    ready: bool,
    confirm_restore: &mut Option<String>,
    emit: views::Emit<'_>,
) {
    Frame::new()
        .fill(t::RAISED)
        .stroke(t::stroke(t::EDGE))
        .inner_margin(t::SPACE)
        .corner_radius(t::CARD_RADIUS)
        .show(ui, |ui| {
            ui.label(t::muted(i18n::tf(
                "export-restore-confirm",
                &[("files", backup_summary(entry).into())],
            )));
            ui.add_space(t::SMALL);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled_ui(ready, |ui| t::primary(ui, i18n::t("export-restore-backup")))
                    .inner
                    .clicked()
                {
                    let id = entry.id.clone();
                    *confirm_restore = None;
                    emit(Intent::Job(Job::RestoreBackup(id)));
                }
                if ui.button(i18n::t("dialog-cancel")).clicked() {
                    *confirm_restore = None;
                }
            });
        });
}

fn backup_summary(entry: &BackupEntry) -> String {
    let mut parts = Vec::new();
    if !entry.diffs.is_empty() {
        parts.push(counted("export-difficulties", entry.diffs.len()));
    }
    if !entry.samples.is_empty() {
        parts.push(counted("export-samples", entry.samples.len()));
    }
    parts.join(" · ")
}

fn backup_tooltip(entry: &BackupEntry) -> String {
    const LIMIT: usize = 12;
    let total = entry.diffs.len() + entry.samples.len();
    let lines: Vec<&str> = entry
        .diffs
        .iter()
        .chain(&entry.samples)
        .take(LIMIT)
        .map(String::as_str)
        .collect();
    let extra = total.saturating_sub(lines.len());
    let mut out = lines.join("\n");
    if extra > 0 {
        out.push('\n');
        out.push_str(&counted("export-backup-more", extra));
    }
    out
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn format_backup_time(created_ms: u64, now_ms: u64, tz_offset_secs: i64) -> String {
    if created_ms == 0 {
        return i18n::t("export-time-unknown");
    }
    let local_secs = (created_ms / 1000) as i64 + tz_offset_secs;
    let days = local_secs.div_euclid(86_400);
    let secs_of_day = local_secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let date = format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}");
    if now_ms >= created_ms {
        let age_secs = (now_ms - created_ms) / 1000;
        let rel = if age_secs < 60 {
            Some(i18n::t("export-time-just-now"))
        } else if age_secs < 3600 {
            Some(counted("export-time-minutes", (age_secs / 60) as usize))
        } else if age_secs < 86_400 {
            Some(counted("export-time-hours", (age_secs / 3600) as usize))
        } else if age_secs < 7 * 86_400 {
            Some(counted("export-time-days", (age_secs / 86_400) as usize))
        } else {
            None
        };
        if let Some(rel) = rel {
            return format!("{date} · {rel}");
        }
    }
    date
}

/// Howard Hinnant's civil-from-days algorithm (days since 1970-01-01 -> `(Y, M, D)`).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + i64::from(m <= 2), m as u32, d as u32)
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

fn local_utc_offset_secs() -> i64 {
    let utc_secs = (now_unix_ms() / 1000) as i64;
    let local = crate::platform::local_time();
    let local_days = days_from_civil(i64::from(local.year), local.month, local.day);
    let local_secs = local_days * 86_400
        + i64::from(local.hour) * 3600
        + i64::from(local.minute) * 60
        + i64::from(local.second);
    // Round to nearest minute so sub-second read skew never shifts the offset.
    let diff = local_secs - utc_secs;
    ((diff + if diff >= 0 { 30 } else { -30 }) / 60) * 60
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparison_keeps_only_changed_lines_and_uses_their_source_numbers() {
        let diff = DiffExport {
            file: "hard.osu".into(),
            base: false,
            out_file: "hard.osu".into(),
            label: "Hard".into(),
            original: "osu file format v14\r\n[TimingPoints]\r\n0,500,4,1,0,80,1,0\r\n[HitObjects]\r\n".into(),
            updated: "osu file format v14\r\n[TimingPoints]\r\n0,500,4,1,0,90,1,0\r\n500,-100,4,1,2,90,0,0\r\n[HitObjects]\r\n".into(),
            changed: true,
            stats: DiffStats::default(),
            warnings: Vec::new(),
        };
        let change = LineDiff::new(&diff);
        let rows: Vec<_> = change
            .rows
            .iter()
            .map(|line| (line.added, line.number, line.text.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                (false, 3, "0,500,4,1,0,80,1,0"),
                (true, 3, "0,500,4,1,0,90,1,0"),
                (true, 4, "500,-100,4,1,2,90,0,0"),
            ]
        );
    }

    #[test]
    fn changed_lines_sit_one_line_apart() {
        use egui_kittest::{Harness, kittest::Queryable};
        let diff = LineDiff {
            file: "hard.osu".into(),
            label: "Hard".into(),
            rows: (1..=3)
                .map(|number| Line {
                    number,
                    added: true,
                    text: format!("line-{number}"),
                })
                .collect(),
        };
        let mut themed = false;
        let mut harness = Harness::builder()
            .with_size(vec2(600.0, 400.0))
            .build_ui(|ui| {
                // Fonts set in one frame take effect from the next.
                if themed {
                    show_diff(ui, &diff);
                } else {
                    t::install(ui.ctx());
                    themed = true;
                }
            });
        harness.run();
        let top = |text: &str| harness.get_by_label(text).rect().top();
        let gap = top("line-2") - top("line-1");
        assert!(
            (gap - t::DIFF_LINE_HEIGHT).abs() < 0.5,
            "rows are {gap} apart"
        );
        assert!((top("line-3") - top("line-2") - gap).abs() < 0.5);
    }

    #[test]
    fn pending_preview_is_discarded_when_export_options_change() {
        let mut page = ExportPage::new(ExportSettings::default(), Vec::new());
        let ctx = Context::default();
        assert!(matches!(page.build(&ctx, 0.0), Some(Job::BuildExport(_))));
        page.options.write_mode = WriteMode::HitsoundOnly;
        page.review(Box::new(ExportReview {
            mode: WriteMode::Direct,
            diffs: vec![Difficulty {
                file: "hard.osu".into(),
                label: "Hard".into(),
                base: false,
                stats: DiffStats::default(),
            }],
            samples: vec![],
            problems: vec![],
            warnings: vec![],
            stale: vec![],
            taken_over: vec![],
        }));
        assert!(page.review.is_none());
        assert!(!page.can_write());
        assert!(
            matches!(page.build(&ctx, 1.0), Some(Job::BuildExport(request)) if request.settings.write_mode == WriteMode::HitsoundOnly)
        );
    }

    #[test]
    fn write_button_names_the_base_hitsound_difficulty() {
        assert_eq!(
            write_label(WriteMode::Direct, 1, false),
            "Back up and write 1 difficulty"
        );
        assert_eq!(
            write_label(WriteMode::Direct, 3, true),
            "Back up and write 3 difficulties and the base hitsound difficulty"
        );
        assert_eq!(
            write_label(WriteMode::HitsoundOnly, 0, true),
            "Write the base hitsound difficulty"
        );
        assert_eq!(
            write_label(WriteMode::HitsoundOnly, 2, false),
            "Write 2 hitsound-only copies"
        );
    }

    #[test]
    fn advanced_summary_says_defaults_when_nothing_changed() {
        assert_eq!(
            advanced_summary(&ExportSettings::default()),
            "Using defaults"
        );
        // Settings outside Advanced options never show up in its summary.
        let outside = ExportSettings {
            write_mode: WriteMode::HitsoundOnly,
            base_hitsound_diff: true,
            ..ExportSettings::default()
        };
        assert_eq!(advanced_summary(&outside), "Using defaults");
    }

    #[test]
    fn advanced_summary_lists_each_changed_setting() {
        let changed = ExportSettings {
            single_format: SampleFormat::Ogg,
            mixed_format: SampleFormat::Ogg,
            first_custom_index: 2,
            body_sample_first_index: 200,
            allow_growth: false,
            grouping_leniency_ms: 20.0,
            default_hitnormal: hs_core::DefaultHitnormal::new(DefaultHitnormalSource::Silent),
            auto_fix: false,
            remove_redundant_greenlines: false,
            take_over_samples: true,
            ..ExportSettings::default()
        };
        assert_eq!(
            advanced_summary(&changed),
            "OGG Vorbis · start index 2 · ticks from 200 · no new indices · group within 20 ms · default hitnormal changed · auto-fix off · keeps redundant greenlines · replaces mapset samples"
        );
    }

    #[test]
    fn advanced_summary_names_both_formats_when_they_differ() {
        let changed = ExportSettings {
            single_format: SampleFormat::Source,
            ..ExportSettings::default()
        };
        assert_eq!(advanced_summary(&changed), "Same as source / WAV 16-bit");
    }

    #[test]
    fn advanced_summary_skips_take_over_when_writing_hitsound_only_copies() {
        let changed = ExportSettings {
            write_mode: WriteMode::HitsoundOnly,
            take_over_samples: true,
            ..ExportSettings::default()
        };
        assert_eq!(advanced_summary(&changed), "Using defaults");
    }

    #[test]
    fn leaving_a_difficulty_out_rebuilds_the_preview_with_it_excluded() {
        let diff = |file: &str| Included {
            file: file.into(),
            label: file.into(),
            exists: true,
            enabled: true,
        };
        let mut page = ExportPage::new(
            ExportSettings::default(),
            vec![diff("easy.osu"), diff("hard.osu")],
        );
        let ctx = Context::default();
        assert!(matches!(page.build(&ctx, 0.0), Some(Job::BuildExport(_))));
        assert!(page.build(&ctx, 0.0).is_none());
        page.included[1].enabled = false;
        assert!(!page.current());
        assert!(matches!(
            page.build(&ctx, 1.0),
            Some(Job::BuildExport(request))
                if request.included == [("easy.osu".to_owned(), true), ("hard.osu".to_owned(), false)]
        ));
    }

    /// D-190: a missing difficulty can leave the project from the export page.
    #[test]
    fn a_missing_difficulty_is_removed_from_the_export_page() {
        use egui_kittest::{Harness, kittest::Queryable};
        struct State {
            options: ExportSettings,
            included: Vec<Included>,
            intents: Vec<Intent>,
            themed: bool,
        }
        let diff = |file: &str, exists| Included {
            file: file.into(),
            label: file.into(),
            exists,
            enabled: true,
        };
        let state = State {
            options: ExportSettings::default(),
            included: vec![diff("easy.osu", true), diff("hard.osu", false)],
            intents: Vec::new(),
            themed: false,
        };
        let mut harness = Harness::builder()
            .with_size(vec2(600.0, 900.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    if !state.themed {
                        t::install(ui.ctx());
                        state.themed = true;
                        return;
                    }
                    let mut intents = Vec::new();
                    options(ui, &mut state.options, &mut state.included, &mut |i| {
                        intents.push(i)
                    });
                    state.intents.extend(intents);
                },
                state,
            );
        harness.run();
        let removes = harness.query_all_by_label(
            "Remove from project. Its rules and settings go with it; undo brings them back.",
        );
        assert_eq!(
            removes.count(),
            1,
            "only the missing difficulty has the button"
        );
        harness
            .get_by_label(
                "Remove from project. Its rules and settings go with it; undo brings them back.",
            )
            .click();
        harness.run();
        let state = harness.state();
        assert!(state.intents.iter().any(|i| matches!(
            i,
            Intent::Job(Job::Edit(hs_core::Edit::RemoveDiff { file })) if file == "hard.osu"
        )));
        assert_eq!(state.included.len(), 1);
    }

    /// D-217: clicking the 67 reveals the option, where the export has a use for it.
    #[test]
    fn brainrot_hides_behind_a_67() {
        use egui_kittest::{Harness, kittest::Queryable};
        let mut themed = false;
        let mut harness = Harness::builder()
            .with_size(vec2(600.0, 900.0))
            .build_ui_state(
                move |ui, state: &mut ExportSettings| {
                    if !themed {
                        t::install(ui.ctx());
                        themed = true;
                        return;
                    }
                    options(ui, state, &mut Vec::new(), &mut |_| {});
                },
                ExportSettings::default(),
            );
        harness.run();
        assert!(harness.query_by_label("67").is_none());
        harness.state_mut().base_hitsound_diff = true;
        harness.run();
        assert!(harness.query_by_label("brainrot").is_none());
        harness.get_by_label("67").click();
        harness.run();
        assert!(harness.query_by_label("67").is_none());
        for on in [true, false] {
            harness.get_by_label("brainrot").click();
            harness.run();
            assert_eq!(harness.state().brainrot, on);
        }
    }

    #[test]
    fn a_missing_difficulty_can_be_left_out_but_not_put_back() {
        let diff = |exists, enabled| Included {
            file: "hard.osu".into(),
            label: "Hard".into(),
            exists,
            enabled,
        };
        assert!(
            diff(false, true).can_toggle(),
            "an included missing file can be left out"
        );
        assert!(
            !diff(false, false).can_toggle(),
            "a missing file can't be included"
        );
        assert!(diff(true, false).can_toggle() && diff(true, true).can_toggle());
    }

    #[test]
    fn backup_timestamp_formats_civil_dates_and_relative_age() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(civil_from_days(days_from_civil(2026, 12, 2)), (2026, 12, 2));
        let created = (days_from_civil(2026, 12, 2) * 86_400 + 6 * 3600 + 15 * 60) as u64 * 1000;
        let now = created + 120_000;
        assert_eq!(
            format_backup_time(created, now, 8 * 3600),
            "2026-12-02 14:15 · 2m ago"
        );
    }

    /// localization.md §15.3, §15.6: the Export view, with Advanced options open and a
    /// review of three difficulties and the base hitsound difficulty, fits in every
    /// language at the default window and at its smallest size (D-63).
    #[test]
    fn export_view_fits_in_every_language() {
        use egui_kittest::{Harness, kittest::Queryable};
        crate::layout_check::every_locale(|locale, size| {
            let mut problems = crate::layout_check::Problems::new("Export", locale, size);
            let included = ["Easy", "Hard", "Insane"]
                .map(|label| Included {
                    file: format!("{label}.osu"),
                    label: label.into(),
                    exists: true,
                    enabled: true,
                })
                .into();
            let mut page = ExportPage::new(ExportSettings::default(), included);
            let _ = page.build(&Context::default(), 0.0);
            let difficulty = |label: &str, base: bool| Difficulty {
                file: format!("{label}.osu"),
                label: label.into(),
                base,
                stats: DiffStats::default(),
            };
            page.review(Box::new(ExportReview {
                mode: WriteMode::Direct,
                diffs: vec![
                    difficulty("Easy", false),
                    difficulty("Hard", false),
                    difficulty("Insane", false),
                    difficulty("Base", true),
                ],
                samples: vec![],
                problems: vec![],
                warnings: vec![],
                stale: vec![],
                taken_over: vec![],
            }));
            let mut themed = false;
            let mut harness = Harness::builder().with_size(size).build_state(
                move |ctx, page: &mut ExportPage| {
                    if !themed {
                        t::install(ctx);
                        themed = true;
                        return;
                    }
                    page.show(ctx, 0.0, None, true, &[], &mut |_| {});
                },
                page,
            );
            harness.run_steps(2);
            harness
                .get_by_label_contains(&i18n::t("export-advanced"))
                .click();
            harness.run_steps(4);
            let widgets = crate::layout_check::placed(&harness);
            let window = harness.ctx.content_rect();
            let panel = egui::containers::panel::PanelState::load(
                &harness.ctx,
                egui::Id::new("export-options"),
            )
            .expect("the options panel was drawn")
            .rect;
            if panel.width() > t::EXPORT_OPTIONS_WIDTH + 0.5 {
                problems.fail(format_args!("the options panel grew to {panel:?}"));
            }
            problems.on_screen(&widgets, window.size());
            problems.inside(&widgets, panel, "Export options panel");
            problems.apart(&widgets, window);
            problems.into_report()
        });
    }

    #[test]
    fn restore_backup_button_requires_inline_confirmation() {
        use egui_kittest::{Harness, kittest::Queryable};
        use std::cell::RefCell;
        use std::rc::Rc;

        let backups = vec![BackupEntry {
            id: "1796191800000-abc".into(),
            path: "backups/1796191800000-abc".into(),
            created_ms: 1_796_191_800_000,
            diffs: vec!["Hard.osu".into()],
            samples: vec!["soft-hitclap.wav".into()],
        }];
        let emitted: Rc<RefCell<Vec<String>>> = Rc::default();
        let emitted_ui = Rc::clone(&emitted);
        let confirm: Rc<RefCell<Option<String>>> = Rc::default();
        let confirm_ui = Rc::clone(&confirm);
        let mut themed = false;

        let mut harness = Harness::builder()
            .with_size(vec2(360.0, 320.0))
            .build_ui(move |ui| {
                // Fonts set in one frame take effect from the next.
                if !themed {
                    t::install(ui.ctx());
                    themed = true;
                    return;
                }
                let mut c = confirm_ui.borrow_mut();
                backups_section(ui, &backups, true, &mut c, &mut |intent| {
                    if let Intent::Job(Job::RestoreBackup(id)) = intent {
                        emitted_ui.borrow_mut().push(id);
                    }
                });
            });
        harness.run();

        // First click opens inline confirmation without restoring yet.
        harness.get_by_label("Restore…").click();
        harness.run();
        assert!(emitted.borrow().is_empty());
        assert_eq!(confirm.borrow().as_deref(), Some("1796191800000-abc"));

        // Cancel dismisses confirmation cleanly.
        harness.get_by_label("Cancel").click();
        harness.run();
        assert!(confirm.borrow().is_none());
        assert!(emitted.borrow().is_empty());

        // Clicking Restore… then Restore backup emits the restore job.
        harness.get_by_label("Restore…").click();
        harness.run();
        harness.get_by_label("Restore backup").click();
        harness.run();
        assert_eq!(emitted.borrow().as_slice(), ["1796191800000-abc"]);
        assert!(confirm.borrow().is_none());
    }
}
