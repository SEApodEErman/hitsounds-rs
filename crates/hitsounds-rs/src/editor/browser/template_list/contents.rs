//! What an open template holds (D-216, templates.md §28.5): its channels in their groups,
//! each of which can be heard or added alone, and the project-wide sounds it brings.

use super::{CARET, ROW, Shown, TemplateList, menu_item};
use crate::editor::channel_rack::{DragItem, sample_name, set_name, slot_code, sound_name};
use crate::editor::template_menu::add_channel;
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets::{self, Hint},
    worker::Job,
};
use eframe::egui::{
    Align2, Color32, FontId, Id, Rect, Sense, Ui, WidgetInfo, WidgetType, pos2, vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{ChannelProps, SampleSource, template::TemplateFallback};
use std::collections::BTreeSet;

impl TemplateList {
    /// The rows under an open template: its channels in their groups, then the
    /// project-wide sounds it brings. A click on any of them selects the template.
    pub(super) fn contents(&mut self, ui: &mut Ui, shown: &Shown<'_>, ready: bool, emit: Emit<'_>) {
        let template = &*shown.template;
        let mut drawn = BTreeSet::new();
        for (index, channel) in template.channels.iter().enumerate() {
            let Some(group) = channel.group else {
                self.channel_row(ui, shown, index, 1, ready, emit);
                continue;
            };
            // A group's channels are together, as they are once added (D-177).
            if !drawn.insert(group) {
                continue;
            }
            let name = template.groups.get(group).map_or("", String::as_str);
            self.line(ui, shown, (icons::FOLDER_SIMPLE, t::DIM), name, "", None);
            for (index, member) in template.channels.iter().enumerate() {
                if member.group == Some(group) {
                    self.channel_row(ui, shown, index, 2, ready, emit);
                }
            }
        }
        if let Some(hitnormal) = &template.default_hitnormal {
            let sound = crate::export_view::addition_only_label(&hitnormal.source);
            self.default_line(
                ui,
                shown,
                "project-default-hitnormal",
                &sound,
                "template-default-hitnormal-hint",
            );
        }
        let fallback = match template.fallback {
            TemplateFallback::None => None,
            TemplateFallback::DefaultHitnormal => Some(i18n::t("project-default-hitnormal")),
            TemplateFallback::Channel(index) => {
                template.channels.get(index).map(|c| c.props.name.clone())
            }
        };
        if let Some(sound) = fallback {
            self.default_line(
                ui,
                shown,
                "project-fallback",
                &sound,
                "template-fallback-hint",
            );
        }
        if template.slider_samples.is_some() {
            self.default_line(
                ui,
                shown,
                "project-slider-sounds",
                "",
                "template-slider-sounds-hint",
            );
        }
        ui.add_space(t::SMALL);
    }

    /// A channel of an open template. A double-click adds it alone, and one with a sample
    /// file is heard on a click, as it will sound in the project; the skin's own sounds
    /// are not (D-157).
    fn channel_row(
        &mut self,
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
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let id = Id::new(("browser-template-channel", &shown.source, index));
        let response = ui.interact(rect, id, Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ready, &label));
        if response.hovered() {
            ui.painter().rect_filled(rect, t::SMALL, t::HOVER);
        }
        let colour = if props.color.is_empty() {
            t::DIM
        } else {
            t::channel_color(&props.color)
        };
        let (glyph, detail) = if heard.is_some() {
            (icons::FILE_AUDIO, sample.as_str())
        } else {
            (icons::CIRCLE, "")
        };
        let code = slot_code(props.sample_set, props.hitsound);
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
            let click = if heard.is_some() {
                "browser-do-preview"
            } else {
                "browser-do-select"
            };
            widgets::hint(
                ui.ctx(),
                Hint::new(label)
                    .key(i18n::t("key-click"), i18n::t(click))
                    .key(i18n::t("key-double-click"), i18n::t("template-add"))
                    .key(i18n::t("key-drag"), i18n::t("template-do-drop"))
                    .key(i18n::t("key-right-click"), i18n::t("browser-do-menu")),
            );
        }
        let again = self.click(&response, &shown.source, Some(index));
        if ready {
            if again {
                emit(add_channel(shown.source.clone(), index, true));
            } else if response.clicked()
                && let Some(dir) = heard
            {
                emit(Intent::Job(Job::AuditionTemplateChannel {
                    dir: dir.to_path_buf(),
                    channel: index,
                }));
            }
            response.dnd_set_drag_payload(DragItem::TemplateChannel {
                template: shown.source.clone(),
                channel: index,
            });
        }
        response.context_menu(|ui| {
            ui.set_min_width(t::MENU_WIDTH - 40.0);
            if menu_item(ui, "template-add-channel", ready) {
                emit(add_channel(shown.source.clone(), index, true));
            }
            if heard.is_some() && menu_item(ui, "template-add-channel-layout", ready) {
                emit(add_channel(shown.source.clone(), index, false));
            }
        });
    }

    /// A project-wide sound the template brings, by its Fluent keys.
    fn default_line(
        &mut self,
        ui: &mut Ui,
        shown: &Shown<'_>,
        label: &str,
        value: &str,
        tip: &str,
    ) {
        let gear = (icons::SLIDERS_HORIZONTAL, t::DIM);
        let (label, tip) = (i18n::t(label), i18n::t(tip));
        self.line(ui, shown, gear, &label, value, Some(&tip));
    }

    /// A row that only says something: a group, or a project-wide sound and its value.
    fn line(
        &mut self,
        ui: &mut Ui,
        shown: &Shown<'_>,
        icon: (&str, Color32),
        text: &str,
        value: &str,
        tip: Option<&str>,
    ) {
        let size = vec2(ui.available_width(), ROW);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let label = if value.is_empty() {
            text.to_owned()
        } else {
            format!("{text} · {value}")
        };
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &label));
        paint_line(ui, rect, 1, icon, (text, t::MUTED), value, "");
        if response.contains_pointer() {
            let hint = match tip {
                Some(tip) => format!("{label} — {tip}"),
                None => label,
            };
            widgets::hint(ui.ctx(), Hint::new(hint));
        }
        if response.clicked() {
            self.select(&shown.source);
            self.clicked = None;
        }
    }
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
