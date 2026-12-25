//! Hitsound templates outside the Browser: the *From template* menus (D-216).

use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    worker::{Job, ProjectView, TemplateSource},
};
use eframe::egui::{Button, ScrollArea, TextWrapMode, Ui};
use hs_core::{BuiltinTemplate, GroupId, Template};
use hs_session::template_folder::Listing;
use std::path::Path;

/// The name of a template that comes with the app, in the user's language.
pub(crate) fn builtin_name(template: BuiltinTemplate) -> String {
    match template {
        BuiltinTemplate::StarterDrumKit => i18n::t("template-starter-kit"),
    }
}

/// How much a template holds: *8 channels*.
pub(crate) fn channel_count(template: &Template) -> String {
    i18n::tf(
        "template-channels",
        &[("count", template.channels.len().into())],
    )
}

/// Adds a template with its samples.
pub(crate) fn add(template: TemplateSource) -> Intent {
    Intent::Job(Job::ApplyTemplate {
        template,
        with_samples: true,
    })
}

/// Whether there is a setup to save: a sample channel, of `group` when given. A pending
/// import's channels aren't in the project yet, so it has to be finished first.
pub(crate) fn can_save(view: &ProjectView, group: Option<GroupId>) -> bool {
    view.import.is_none()
        && view.hs_import.is_none()
        && view
            .project
            .channels
            .iter()
            .any(|c| !c.is_instrument() && (group.is_none() || c.group == group))
}

/// A *From template* menu's rows: the app's templates, the user's, and saving one.
pub(crate) fn template_items(ui: &mut Ui, templates: &Listing, view: &ProjectView, emit: Emit<'_>) {
    ui.set_min_width(t::MENU_WIDTH - 40.0);
    for builtin in BuiltinTemplate::ALL {
        let source = TemplateSource::Builtin(builtin);
        item(
            ui,
            &builtin_name(builtin),
            &builtin.template(),
            source,
            emit,
        );
    }
    if !templates.templates.is_empty() {
        ui.separator();
        saved_items(ui, templates, emit);
    }
    ui.separator();
    let save = Button::new(i18n::t("template-save-as"));
    if ui.add_enabled(can_save(view, None), save).clicked() {
        emit(Intent::Job(Job::SaveTemplate { group: None }));
        ui.close();
    }
}

/// The user's templates, one row each.
pub(crate) fn saved_items(ui: &mut Ui, templates: &Listing, emit: Emit<'_>) {
    ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
        ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
        for saved in &templates.templates {
            let source = TemplateSource::Saved(saved.dir.clone());
            let name = shown_name(&saved.template.name, &saved.dir);
            item(ui, &name, &saved.template, source, emit);
        }
    });
}

/// A template's name, or its folder's when a hand-edited one has none.
pub(crate) fn shown_name(name: &str, dir: &Path) -> String {
    if !name.trim().is_empty() {
        return name.to_owned();
    }
    dir.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

fn item(ui: &mut Ui, name: &str, template: &Template, source: TemplateSource, emit: Emit<'_>) {
    /// Characters of a name a menu shows, so it stays narrower than the window.
    const LONGEST: usize = 48;
    let short: String = if name.chars().count() > LONGEST {
        name.chars().take(LONGEST - 1).chain(['…']).collect()
    } else {
        name.to_owned()
    };
    let button = Button::new(short).right_text(t::meta(channel_count(template), t::MUTED));
    if ui.add(button).clicked() {
        emit(add(source));
        ui.close();
    }
}
