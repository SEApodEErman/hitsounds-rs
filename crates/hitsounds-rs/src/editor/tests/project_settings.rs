//! Project settings and the Export page: the default hitnormal (D-202).

use super::{Fixture, workspace_at};
use crate::{
    app::Intent,
    theme,
    worker::{Job, Snapshot},
};
use eframe::egui::{self, Rect, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use hs_core::{Channel, Edit, Project};
use osu_format::{Hitsound, SampleSet};
use std::sync::Arc;

/// localization.md §15.3, §15.6: Project settings fits inside MODAL_WIDTH in every
/// language at both window sizes.
#[test]
fn project_settings_fit_in_every_language() {
    use crate::{app::Dialog, layout_check, views};
    layout_check::every_locale(|locale, size| {
        let mut problems = layout_check::Problems::new("Project settings", locale, size);
        let mut h = workspace_at(
            Fixture::new(2).diff(),
            crate::editor::Editor::new(None),
            size,
            false,
        );
        // Draw the modal alone over the same project.
        let state = &h.state().state;
        let state = Snapshot {
            settings: state.settings.clone(),
            skin_ready: true,
            model_ready: false,
            made_model: None,
            runtime_ready: true,
            recent_exists: Vec::new(),
            songs_dir: None,
            songs_detected: false,
            projects_ready: true,
            warning: None,
            active: state.active.clone(),
            library: None,
            library_status: Vec::new(),
            soundfonts: Arc::default(),
            templates: Arc::default(),
        };
        let mut logo = None;
        let mut modal = Harness::builder().with_size(size).build_ui(move |ui| {
            let ctx = ui.ctx().clone();
            let Some(logo) = &logo else {
                theme::install(&ctx);
                logo = Some(ctx.load_texture(
                    "logo",
                    egui::ColorImage::example(),
                    egui::TextureOptions::LINEAR,
                ));
                return;
            };
            views::dialog(
                &ctx,
                Dialog::Project,
                Some(&state),
                true,
                false,
                true,
                logo,
                &crate::update::Status::default(),
                &mut |_| {},
            );
        });
        modal.run_steps(4);
        h.run_steps(1);
        let area = modal
            .ctx
            .memory(|m| m.area_rect(egui::Id::new(("dialog", Dialog::Project))))
            .expect("the modal was drawn");
        let margin = theme::overlay().total_margin();
        let content = Rect::from_min_max(
            area.min + vec2(margin.left, margin.top),
            area.max - vec2(margin.right, margin.bottom),
        );
        if content.width() > theme::MODAL_WIDTH + 0.5 {
            problems.fail(format_args!("the modal grew to {:.1} px", content.width()));
        }
        let widgets = layout_check::placed(&modal);
        problems.on_screen(&widgets, size);
        problems.inside(&widgets, content, "modal");
        problems.apart(&widgets, content);
        problems.into_report()
    });
}

/// Project settings on `project`, with every intent it sends.
struct SettingsModal {
    state: Snapshot,
    intents: Vec<Intent>,
}

fn project_settings_modal(project: Project) -> Harness<'static, SettingsModal> {
    project_settings_modal_at(project, vec2(1280.0, 2000.0))
}

fn project_settings_modal_at(
    project: Project,
    size: egui::Vec2,
) -> Harness<'static, SettingsModal> {
    let mut fixture = Fixture::new(0);
    fixture.view.project = project;
    let state = Snapshot {
        settings: Default::default(),
        skin_ready: true,
        model_ready: false,
        made_model: None,
        runtime_ready: true,
        recent_exists: Vec::new(),
        songs_dir: None,
        songs_detected: false,
        projects_ready: true,
        warning: None,
        active: Some(Arc::new(fixture.view)),
        library: None,
        library_status: Vec::new(),
        soundfonts: Arc::default(),
        templates: Arc::default(),
    };
    let mut logo = None;
    let mut h = Harness::builder().with_size(size).build_ui_state(
        move |ui, m: &mut SettingsModal| {
            let ctx = ui.ctx().clone();
            let Some(logo) = &logo else {
                theme::install(&ctx);
                logo = Some(ctx.load_texture(
                    "logo",
                    egui::ColorImage::example(),
                    egui::TextureOptions::LINEAR,
                ));
                return;
            };
            let mut intents = Vec::new();
            crate::views::dialog(
                &ctx,
                crate::app::Dialog::Project,
                Some(&m.state),
                true,
                false,
                true,
                logo,
                &crate::update::Status::default(),
                &mut |i| intents.push(i),
            );
            m.intents.extend(intents);
        },
        SettingsModal {
            state,
            intents: Vec::new(),
        },
    );
    h.run_steps(4);
    h
}

/// The combo box showing `value`.
fn combo<'h>(h: &'h Harness<'_, SettingsModal>, value: &'h str) -> egui_kittest::Node<'h> {
    h.get(
        egui_kittest::kittest::By::new()
            .role(egui::accesskit::Role::ComboBox)
            .value(value),
    )
}

fn sent_default_hitnormal(h: &Harness<'_, SettingsModal>) -> Option<hs_core::DefaultHitnormal> {
    h.state().intents.iter().rev().find_map(|i| match i {
        Intent::Job(Job::Edit(Edit::SetExport { export })) => {
            Some(export.default_hitnormal.clone())
        }
        _ => None,
    })
}

/// D-202: Project settings offers a custom default hitnormal with its preview, set,
/// volume and layering, and the Default hitnormal fallback.
#[test]
fn project_settings_edit_the_default_hitnormal() {
    use hs_core::{DefaultHitnormal, FallbackTarget, project::DefaultHitnormalSource};
    let mut project = Project::new("Synthetic", "mapset");
    project.add_channel(Channel::new(
        0,
        "Soft hn",
        SampleSet::Soft,
        Hitsound::Normal,
    ));
    project.export.default_hitnormal = DefaultHitnormal {
        source: DefaultHitnormalSource::File {
            path: "samples/soft-hn.wav".into(),
        },
        sample_set: SampleSet::Normal,
        volume: None,
        merge_with_hitnormals: false,
    };
    let mut h = project_settings_modal(project);

    h.get_by_label("Play the default hitnormal").click();
    h.run_steps(2);
    assert!(
        h.state()
            .intents
            .iter()
            .any(|i| matches!(i, Intent::Job(Job::AuditionDefaultHitnormal)))
    );
    h.get_by_label("Choose…").click();
    h.run_steps(2);
    assert!(
        h.state()
            .intents
            .iter()
            .any(|i| matches!(i, Intent::Job(Job::ImportDefaultHitnormal(None))))
    );

    h.get_by_label("Auto").click();
    h.run_steps(2);
    assert_eq!(
        sent_default_hitnormal(&h).map(|d| d.sample_set),
        Some(SampleSet::Auto)
    );
    h.get_by_label("Fixed").click();
    h.run_steps(2);
    assert_eq!(
        sent_default_hitnormal(&h).map(|d| d.volume),
        Some(Some(1.0))
    );
    h.get_by_label("Also layer under other hitnormals").click();
    h.run_steps(2);
    assert_eq!(
        sent_default_hitnormal(&h).map(|d| d.merge_with_hitnormals),
        Some(true)
    );

    // The fallback picker offers the default hitnormal next to None and the channels.
    combo(&h, "None").click();
    h.run_steps(2);
    h.query_all(
        egui_kittest::kittest::By::new()
            .role(egui::accesskit::Role::Button)
            .label("Default hitnormal"),
    )
    .next()
    .expect("Default hitnormal is offered")
    .click();
    h.run_steps(2);
    assert!(h.state().intents.iter().any(|i| matches!(
        i,
        Intent::Job(Job::Fallback(FallbackTarget::DefaultHitnormal))
    )));
}

/// D-202: picking *Custom sample…* asks for the file; a silent default hides the
/// layering switch.
#[test]
fn a_custom_default_hitnormal_is_chosen_from_a_file() {
    use hs_core::{DefaultHitnormal, project::DefaultHitnormalSource};
    let mut project = Project::new("Synthetic", "mapset");
    project.export.default_hitnormal = DefaultHitnormal::new(DefaultHitnormalSource::Silent);
    let mut h = project_settings_modal(project);
    assert!(
        h.query_by_label("Also layer under other hitnormals")
            .is_none()
    );
    combo(&h, "Silent").click();
    h.run_steps(2);
    h.query_all(
        egui_kittest::kittest::By::new()
            .role(egui::accesskit::Role::Button)
            .label("Custom sample…"),
    )
    .next()
    .expect("Custom sample is offered")
    .click();
    h.run_steps(2);
    assert!(
        h.state()
            .intents
            .iter()
            .any(|i| matches!(i, Intent::Job(Job::ImportDefaultHitnormal(None))))
    );
}

/// D-202: the export page sums the default hitnormal up in one line.
#[test]
fn the_export_page_sums_up_the_default_hitnormal() {
    use hs_core::{DefaultHitnormal, project::DefaultHitnormalSource};
    let summary = crate::export_view::default_hitnormal_summary;
    assert_eq!(
        summary(&DefaultHitnormal::default()),
        "Skin hitnormal of the difficulty's set"
    );
    let custom = DefaultHitnormal {
        source: DefaultHitnormalSource::File {
            path: "samples/soft-hn.wav".into(),
        },
        sample_set: SampleSet::Soft,
        volume: Some(0.6),
        merge_with_hitnormals: true,
    };
    assert_eq!(
        summary(&custom),
        "soft-hn.wav · Soft · 60% · also under hitnormals"
    );
    let matched = DefaultHitnormal {
        volume: None,
        sample_set: SampleSet::Auto,
        merge_with_hitnormals: false,
        ..custom
    };
    assert_eq!(summary(&matched), "soft-hn.wav · matches the hit");
}

/// localization.md §15.3: the custom default hitnormal's rows fit the Project settings
/// modal in every language at both window sizes (D-202).
#[test]
fn a_custom_default_hitnormal_fits_in_every_language() {
    use crate::{app::Dialog, layout_check};
    use hs_core::{DefaultHitnormal, project::DefaultHitnormalSource};
    layout_check::every_locale(|locale, size| {
        let mut problems =
            layout_check::Problems::new("Project settings, custom hitnormal", locale, size);
        let mut project = Project::new("Synthetic", "mapset");
        project.add_channel(Channel::new(
            0,
            "Soft hn",
            SampleSet::Soft,
            Hitsound::Normal,
        ));
        project.fallback = hs_core::FallbackTarget::DefaultHitnormal;
        project.export.default_hitnormal = DefaultHitnormal {
            source: DefaultHitnormalSource::File {
                path: "samples/a-rather-long-soft-hitnormal-name.wav".into(),
            },
            sample_set: SampleSet::Soft,
            volume: Some(0.6),
            merge_with_hitnormals: true,
        };
        let modal = project_settings_modal_at(project, size);
        let area = modal
            .ctx
            .memory(|m| m.area_rect(egui::Id::new(("dialog", Dialog::Project))))
            .expect("the modal was drawn");
        let margin = theme::overlay().total_margin();
        let content = Rect::from_min_max(
            area.min + vec2(margin.left, margin.top),
            area.max - vec2(margin.right, margin.bottom),
        );
        if content.width() > theme::MODAL_WIDTH + 0.5 {
            problems.fail(format_args!("the modal grew to {:.1} px", content.width()));
        }
        let widgets = layout_check::placed(&modal);
        problems.on_screen(&widgets, size);
        problems.inside(&widgets, content, "modal");
        problems.apart(&widgets, content);
        problems.into_report()
    });
}
