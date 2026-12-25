//! The Browser's Templates list (D-216, templates.md §28.5): the rows, what each template
//! holds, and the action bar for the selected one.

use super::{
    Browser, BrowserTab,
    rows::{ROW, row_button},
};
use crate::editor::channel_rack::{sample_name, set_name, slot_code, sound_name};
use crate::editor::template_menu::{self, builtin_name, can_save, channel_count, shown_name};
use crate::{
    app::Intent,
    i18n, shortcuts, theme as t,
    views::Emit,
    widgets::{self, Hint, InlineRename},
    worker::{Job, ProjectView, TemplateSource},
};
use eframe::egui::{
    self, Align2, AtomExt as _, Button, Color32, FontId, Id, Rect, RichText, ScrollArea, Sense, Ui,
    WidgetInfo, WidgetType, pos2, vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{BuiltinTemplate, ChannelProps, SampleSource, Template, template::TemplateFallback};
use hs_session::template_folder::Listing;
use std::{
    borrow::Cow,
    collections::{BTreeSet, HashSet},
    path::{Path, PathBuf},
};

/// How wide the caret in front of a template is, in points.
const CARET: f32 = 18.0;

/// The list's state between frames.
#[derive(Default)]
pub(super) struct TemplateList {
    selected: Option<TemplateSource>,
    /// The templates whose channels show.
    open: HashSet<TemplateSource>,
    renaming: Option<InlineRename<PathBuf>>,
    /// The template the action bar asks about before it is deleted.
    deleting: Option<PathBuf>,
    /// Bring the selected row into view: it was just saved.
    reveal: bool,
}

/// A template as the list shows it.
struct Shown<'a> {
    source: TemplateSource,
    name: String,
    template: Cow<'a, Template>,
}

impl Shown<'_> {
    /// The folder of a template the user saved.
    fn dir(&self) -> Option<&Path> {
        match &self.source {
            TemplateSource::Saved(dir) => Some(dir),
            TemplateSource::Builtin(_) => None,
        }
    }

    /// *8 channels · 6 samples*.
    fn summary(&self) -> String {
        let samples: BTreeSet<&Path> = self.template.files().collect();
        let mut parts = vec![channel_count(&self.template)];
        if !samples.is_empty() {
            parts.push(i18n::tf(
                "template-samples",
                &[("count", samples.len().into())],
            ));
        }
        parts.join(" · ")
    }
}

impl Browser {
    /// Opens Templates on one that was just saved, ready to be named (D-191).
    pub(in crate::editor) fn show_template(&mut self, dir: PathBuf, name: &str) {
        self.tab = BrowserTab::Templates;
        self.templates.selected = Some(TemplateSource::Saved(dir.clone()));
        self.templates.renaming = Some(InlineRename::new(dir, name));
        self.templates.deleting = None;
        self.templates.reveal = true;
    }

    /// The Templates list: the user's, then the app's, with an action bar under them.
    pub(crate) fn template_list(
        &mut self,
        ui: &mut Ui,
        templates: &Listing,
        view: &ProjectView,
        ready: bool,
        emit: Emit<'_>,
    ) {
        self.leave_library();
        let saved: Vec<Shown<'_>> = templates
            .templates
            .iter()
            .map(|saved| Shown {
                source: TemplateSource::Saved(saved.dir.clone()),
                name: shown_name(&saved.template.name, &saved.dir),
                template: Cow::Borrowed(&saved.template),
            })
            .collect();
        let builtin = BuiltinTemplate::ALL.map(|builtin| Shown {
            source: TemplateSource::Builtin(builtin),
            name: builtin_name(builtin),
            template: Cow::Owned(builtin.template()),
        });
        let list = &mut self.templates;
        list.forget_gone(&saved);
        // The action bar stays at the bottom of the dock, whatever the list scrolls to.
        egui::TopBottomPanel::bottom("template-actions")
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                top: t::GAP as i8,
                ..Default::default()
            }))
            .show_separator_line(true)
            .show_inside(ui, |ui| {
                let picked = saved
                    .iter()
                    .chain(&builtin)
                    .find(|shown| list.selected.as_ref() == Some(&shown.source));
                list.actions(ui, picked, ready, emit);
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show_inside(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("template-rows")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.spacing_mut().interact_size.y = ROW;
                        if saved.is_empty() {
                            nothing_saved(ui, view, ready, emit);
                        }
                        for shown in &saved {
                            list.template(ui, shown, view, ready, emit);
                        }
                        ui.add_space(t::GAP);
                        ui.label(t::meta(i18n::t("template-built-in"), t::DIM));
                        for shown in &builtin {
                            list.template(ui, shown, view, ready, emit);
                        }
                    });
            });
    }
}

/// What the list says before anything was saved.
fn nothing_saved(ui: &mut Ui, view: &ProjectView, ready: bool, emit: Emit<'_>) {
    widgets::help(ui, &i18n::t("template-none"));
    ui.add_space(t::SMALL);
    let save = Button::new((t::icon(icons::FLOPPY_DISK), i18n::t("template-save-setup")));
    if ui
        .add_enabled(ready && can_save(view, None), save)
        .clicked()
    {
        emit(Intent::Job(Job::SaveTemplate { group: None }));
    }
    ui.add_space(t::SMALL);
}

impl TemplateList {
    pub(super) fn is_renaming(&self) -> bool {
        self.renaming.is_some()
    }

    /// Drops what is about a template that isn't there any more.
    fn forget_gone(&mut self, saved: &[Shown<'_>]) {
        let here = |dir: &PathBuf| saved.iter().any(|shown| shown.dir() == Some(dir));
        if let Some(TemplateSource::Saved(dir)) = &self.selected
            && !here(dir)
        {
            self.selected = None;
        }
        self.deleting = self.deleting.take().filter(here);
        self.renaming = self.renaming.take().filter(|typing| here(&typing.id));
        self.open.retain(|source| match source {
            TemplateSource::Saved(dir) => here(dir),
            TemplateSource::Builtin(_) => true,
        });
    }

    fn select(&mut self, source: &TemplateSource) {
        if self.selected.as_ref() != Some(source) {
            self.deleting = None;
        }
        self.selected = Some(source.clone());
    }

    /// One template's row and, while it is open, what it holds.
    fn template(
        &mut self,
        ui: &mut Ui,
        shown: &Shown<'_>,
        view: &ProjectView,
        ready: bool,
        emit: Emit<'_>,
    ) {
        let selected = self.selected.as_ref() == Some(&shown.source);
        let row = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                self.caret(ui, shown);
                self.name_row(ui, shown, selected, view, ready, emit);
            })
            .response;
        if selected && std::mem::take(&mut self.reveal) {
            row.scroll_to_me(None);
        }
        if self.open.contains(&shown.source) {
            ui.push_id(&shown.source, |ui| contents(ui, shown, ready, emit));
        }
    }

    /// The caret that shows or hides a template's channels. Only it does, so a
    /// double-click that adds a template leaves the list as it is (D-198).
    fn caret(&mut self, ui: &mut Ui, shown: &Shown<'_>) {
        let open = self.open.contains(&shown.source);
        let (glyph, key) = if open {
            (icons::CARET_DOWN, "template-collapse")
        } else {
            (icons::CARET_RIGHT, "template-expand")
        };
        let label = i18n::tf(key, &[("template", shown.name.as_str().into())]);
        let caret = ui
            .scope(|ui| {
                ui.spacing_mut().button_padding = vec2(2.0, 0.0);
                ui.add(
                    Button::new(t::icon(glyph).size(t::META_SIZE))
                        .frame_when_inactive(false)
                        .min_size(vec2(CARET, ROW)),
                )
            })
            .inner;
        caret.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &label));
        if widgets::describe(caret, &label, "").clicked() {
            if open {
                self.open.remove(&shown.source);
            } else {
                self.open.insert(shown.source.clone());
            }
        }
    }

    fn name_row(
        &mut self,
        ui: &mut Ui,
        shown: &Shown<'_>,
        selected: bool,
        view: &ProjectView,
        ready: bool,
        emit: Emit<'_>,
    ) {
        if let Some(dir) = shown.dir()
            && self
                .renaming
                .as_ref()
                .is_some_and(|typing| typing.id == *dir)
        {
            let size = vec2(ui.available_width(), ROW);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let dir = dir.to_path_buf();
            let rename = |name| {
                let dir = dir.clone();
                emit(Intent::Job(Job::RenameTemplate { dir, name }));
            };
            widgets::rename_box(
                ui,
                &mut self.renaming,
                &dir,
                rect,
                &shown.name,
                ready,
                rename,
            );
            return;
        }
        let response = row_button(
            ui,
            0,
            (
                t::icon(icons::ROWS).size(t::META_SIZE).color(t::MUTED),
                shown.name.clone().atom_shrink(true),
            ),
            Some(t::meta(shown.template.channels.len().to_string(), t::MUTED)),
            false,
            selected,
            Id::new(("browser-template", &shown.source)),
            Sense::click(),
        );
        if response.clicked() || response.secondary_clicked() {
            self.select(&shown.source);
        }
        if ready && response.double_clicked() {
            emit(template_menu::add(shown.source.clone()));
        }
        if response.contains_pointer() {
            widgets::hint(
                ui.ctx(),
                Hint::new(format!("{} · {}", shown.name, shown.summary()))
                    .key(i18n::t("key-click"), i18n::t("browser-do-select"))
                    .key(i18n::t("key-double-click"), i18n::t("template-add"))
                    .key(i18n::t("key-right-click"), i18n::t("browser-do-menu")),
            );
        }
        response.context_menu(|ui| self.menu(ui, shown, view, ready, emit));
    }

    fn menu(
        &mut self,
        ui: &mut Ui,
        shown: &Shown<'_>,
        view: &ProjectView,
        ready: bool,
        emit: Emit<'_>,
    ) {
        ui.set_min_width(t::MENU_WIDTH - 40.0);
        if menu_item(ui, "template-add", ready) {
            emit(template_menu::add(shown.source.clone()));
        }
        let Some(dir) = shown.dir() else {
            return;
        };
        if shown.template.files().next().is_some() && menu_item(ui, "template-add-layout", ready) {
            emit(Intent::Job(Job::ApplyTemplate {
                template: shown.source.clone(),
                with_samples: false,
            }));
        }
        ui.separator();
        let update = ready && can_save(view, None);
        if menu_item(ui, "template-update", update) {
            emit(Intent::Job(Job::UpdateTemplate(dir.to_path_buf())));
        }
        if menu_item(ui, "rail-rename", true) {
            self.renaming = Some(InlineRename::new(dir.to_path_buf(), &shown.name));
        }
        if ui.button(shortcuts::t("browser-reveal")).clicked() {
            emit(Intent::Reveal(dir.to_path_buf()));
            ui.close();
        }
        ui.separator();
        if ui
            .button(RichText::new(i18n::t("template-delete")).color(t::ERROR))
            .clicked()
        {
            self.deleting = Some(dir.to_path_buf());
            ui.close();
        }
    }

    /// The action bar: add the selected template, or answer whether to delete it.
    fn actions(&mut self, ui: &mut Ui, picked: Option<&Shown<'_>>, ready: bool, emit: Emit<'_>) {
        let Some(shown) = picked else {
            widgets::help(ui, &i18n::t("template-help"));
            return;
        };
        if let Some(dir) = self.deleting.clone() {
            let ask = i18n::tf(
                "template-delete-ask",
                &[("template", shown.name.as_str().into())],
            );
            ui.add(egui::Label::new(ask).wrap());
            ui.horizontal_wrapped(|ui| {
                let delete = RichText::new(i18n::t("template-delete-yes")).color(t::ERROR);
                if ui.add_enabled(ready, Button::new(delete)).clicked() {
                    self.deleting = None;
                    emit(Intent::Job(Job::DeleteTemplate(dir)));
                }
                if ui.button(i18n::t("rail-cancel")).clicked() {
                    self.deleting = None;
                }
            });
            return;
        }
        ui.add(egui::Label::new(t::meta(&shown.name, t::TEXT)).truncate());
        ui.add(egui::Label::new(t::meta(shown.summary(), t::MUTED)).truncate());
        ui.add_enabled_ui(ready, |ui| {
            let add = t::primary(ui, i18n::t("template-add"));
            let hint = i18n::t("template-add-hint");
            if widgets::describe(add, &hint, &i18n::t("key-double-click")).clicked() {
                emit(template_menu::add(shown.source.clone()));
            }
        });
    }
}

fn menu_item(ui: &mut Ui, key: &str, enabled: bool) -> bool {
    let clicked = ui.add_enabled(enabled, Button::new(i18n::t(key))).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

/// The rows under an open template: its channels in their groups, then the project-wide
/// sounds it brings.
fn contents(ui: &mut Ui, shown: &Shown<'_>, ready: bool, emit: Emit<'_>) {
    let template = &*shown.template;
    let mut drawn = BTreeSet::new();
    for (index, channel) in template.channels.iter().enumerate() {
        let Some(group) = channel.group else {
            channel_row(ui, shown, index, 1, ready, emit);
            continue;
        };
        // A group's channels are together, as they are once added (D-177).
        if !drawn.insert(group) {
            continue;
        }
        let name = template.groups.get(group).map_or("", String::as_str);
        line(ui, 1, (icons::FOLDER_SIMPLE, t::DIM), name, "");
        for (index, member) in template.channels.iter().enumerate() {
            if member.group == Some(group) {
                channel_row(ui, shown, index, 2, ready, emit);
            }
        }
    }
    let gear = (icons::SLIDERS_HORIZONTAL, t::DIM);
    if let Some(hitnormal) = &template.default_hitnormal {
        let sound = crate::export_view::addition_only_label(&hitnormal.source);
        let label = i18n::t("project-default-hitnormal");
        line(ui, 1, gear, &label, &sound);
    }
    let fallback = match template.fallback {
        TemplateFallback::None => None,
        TemplateFallback::DefaultHitnormal => Some(i18n::t("project-default-hitnormal")),
        TemplateFallback::Channel(index) => {
            template.channels.get(index).map(|c| c.props.name.clone())
        }
    };
    if let Some(sound) = fallback {
        line(ui, 1, gear, &i18n::t("rules-empty-objects"), &sound);
    }
    if template.slider_samples.is_some() {
        line(ui, 1, gear, &i18n::t("project-slider-sounds"), "");
    }
    ui.add_space(t::SMALL);
}

/// A channel of an open template. One with a sample file is heard on a click, as it will
/// sound in the project; the skin's own sounds are not (D-157).
fn channel_row(
    ui: &mut Ui,
    shown: &Shown<'_>,
    index: usize,
    depth: usize,
    ready: bool,
    emit: Emit<'_>,
) {
    let props: &ChannelProps = &shown.template.channels[index].props;
    let sample = sample_name(&props.sample);
    let slot = format!(
        "{} · {}",
        set_name(props.sample_set),
        sound_name(props.hitsound)
    );
    let label = format!("{} · {slot} · {sample}", props.name);
    let heard = shown
        .dir()
        .filter(|_| matches!(props.sample, SampleSource::File { .. }));
    let size = vec2(ui.available_width(), ROW);
    let sense = if heard.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| {
        let kind = if heard.is_some() {
            WidgetType::Button
        } else {
            WidgetType::Label
        };
        WidgetInfo::labeled(kind, ready, &label)
    });
    if heard.is_some() && response.hovered() {
        ui.painter().rect_filled(rect, t::SMALL, t::HOVER);
    }
    let colour = if props.color.is_empty() {
        t::DIM
    } else {
        t::channel_color(&props.color)
    };
    let glyph = if heard.is_some() {
        icons::FILE_AUDIO
    } else {
        icons::CIRCLE
    };
    let code = slot_code(props.sample_set, props.hitsound);
    let detail = if heard.is_some() { sample.as_str() } else { "" };
    paint_line(
        ui,
        rect,
        depth,
        (glyph, colour),
        (&props.name, t::TEXT),
        detail,
        &code,
    );
    if response.contains_pointer() {
        let hint = Hint::new(label);
        widgets::hint(
            ui.ctx(),
            if heard.is_some() {
                hint.key(i18n::t("key-click"), i18n::t("browser-do-preview"))
            } else {
                hint
            },
        );
    }
    if ready
        && response.clicked()
        && let Some(dir) = heard
    {
        emit(Intent::Job(Job::AuditionTemplateChannel {
            dir: dir.to_path_buf(),
            channel: index,
        }));
    }
}

/// A row that only says something: a group, or a project-wide sound and its value.
fn line(ui: &mut Ui, depth: usize, icon: (&str, Color32), text: &str, value: &str) {
    let size = vec2(ui.available_width(), ROW);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| {
        let label = if value.is_empty() {
            text.to_owned()
        } else {
            format!("{text} · {value}")
        };
        WidgetInfo::labeled(WidgetType::Label, true, label)
    });
    paint_line(ui, rect, depth, icon, (text, t::MUTED), value, "");
}

/// Paints an icon, a name, a dimmed detail and a code at the row's end. The name takes up
/// to 60 % of the room and the detail what is left, each cut short with an ellipsis.
fn paint_line(
    ui: &Ui,
    rect: Rect,
    depth: usize,
    (glyph, colour): (&str, Color32),
    (name, name_colour): (&str, Color32),
    detail: &str,
    code: &str,
) {
    let p = ui.painter();
    let y = rect.center().y;
    let left = rect.left() + CARET + (depth as f32 - 1.0) * t::GAP;
    let icon = FontId::new(t::META_SIZE + 1.0, t::icon_family());
    p.text(pos2(left, y), Align2::LEFT_CENTER, glyph, icon, colour);
    let left = left + t::META_SIZE + 6.0;
    let mut right = rect.right() - t::SMALL;
    if !code.is_empty() {
        let font = FontId::monospace(t::META_SIZE);
        let at = pos2(right, y);
        let code = p.text(at, Align2::RIGHT_CENTER, code, font, t::DIM);
        right = code.left() - 6.0;
    }
    let room = right - left;
    let most = if detail.is_empty() { room } else { room * 0.6 };
    let font = FontId::proportional(t::BODY_SIZE);
    let at = pos2(left, y);
    let (drawn, _) =
        widgets::fitted_text(p, at, Align2::LEFT_CENTER, name, font, name_colour, most);
    let from = drawn.right() + 6.0;
    if !detail.is_empty() && right - from > 12.0 {
        let font = FontId::proportional(t::META_SIZE);
        let at = pos2(from, y);
        widgets::fitted_text(
            p,
            at,
            Align2::LEFT_CENTER,
            detail,
            font,
            t::DIM,
            right - from,
        );
    }
}
