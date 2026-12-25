use super::*;
use super::{
    app_settings::settings_tab_id,
    help::{HelpTab, help_tab_id},
};
use crate::{
    app::Dialog,
    i18n::{self, Locale},
    worker::Job,
};
use eframe::egui::{Align, Context, Id, Layout, Rect, TextureHandle, vec2};

/// D-161: a modal opens on its first tab unless a link names one.
#[test]
fn modals_open_on_their_first_tab_unless_a_link_names_one() {
    let ctx = Context::default();
    let stored = |ctx: &Context| {
        ctx.data(|d| {
            (
                d.get_temp::<SettingsTab>(settings_tab_id()),
                d.get_temp::<HelpTab>(help_tab_id()),
            )
        })
    };
    ctx.data_mut(|d| {
        d.insert_temp(settings_tab_id(), SettingsTab::Updates);
        d.insert_temp(help_tab_id(), HelpTab::HowItWorks);
    });
    reset_modal_tabs(&ctx);
    assert!(matches!(stored(&ctx), (None, None)));
    show_settings_tab(&ctx, SettingsTab::Setup);
    assert!(matches!(stored(&ctx), (Some(SettingsTab::Setup), None)));
}

struct SettingsState {
    snapshot: Snapshot,
    logo: Option<TextureHandle>,
    picked: Vec<Option<String>>,
}

fn snapshot() -> Snapshot {
    Snapshot {
        settings: Default::default(),
        skin_ready: false,
        model_ready: false,
        made_model: None,
        runtime_ready: false,
        recent_exists: Vec::new(),
        songs_dir: None,
        songs_detected: false,
        projects_ready: false,
        warning: None,
        active: None,
        library: None,
        library_status: Vec::new(),
        soundfonts: Default::default(),
        templates: Default::default(),
    }
}

/// App settings drawn alone in a window of `size`, recording picked languages.
fn settings_harness(size: egui::Vec2) -> egui_kittest::Harness<'static, SettingsState> {
    dialog_harness(Dialog::Settings, size)
}

/// `shown` drawn alone in a window of `size`, recording picked languages.
fn dialog_harness(
    shown: Dialog,
    size: egui::Vec2,
) -> egui_kittest::Harness<'static, SettingsState> {
    use eframe::egui::{ColorImage, TextureOptions};
    let snapshot = snapshot();
    let mut harness = egui_kittest::Harness::builder()
        .with_size(size)
        .build_state(
            move |ctx, s: &mut SettingsState| {
                // Fonts apply from the next pass, so draw nothing until then.
                if ctx.cumulative_pass_nr() == 0 {
                    t::install(ctx);
                    return;
                }
                let logo = s.logo.get_or_insert_with(|| {
                    ctx.load_texture("logo", ColorImage::example(), TextureOptions::LINEAR)
                });
                let updates = crate::update::Status::default();
                dialog(
                    ctx,
                    shown,
                    Some(&s.snapshot),
                    true,
                    false,
                    true,
                    logo,
                    &updates,
                    &mut |intent| {
                        if let Intent::Job(Job::Language(tag)) = intent {
                            s.picked.push(tag);
                        }
                    },
                );
            },
            SettingsState {
                snapshot,
                logo: None,
                picked: Vec::new(),
            },
        );
    harness.run_steps(2);
    harness
}

/// D-150: the Language picker sits above the App settings tabs, lists every
/// language in its own name, and saves the choice as a tag.
#[test]
fn language_picker_lists_native_names_and_saves_the_tag() {
    use egui_kittest::kittest::Queryable;
    let mut harness = settings_harness(vec2(t::INITIAL_WIDTH, t::INITIAL_HEIGHT));
    let system = format!("System default ({})", i18n::system_locale().native_name());
    // The closed picker shows the current choice: following Windows.
    harness.get_by_value(&system).click();
    harness.run_steps(2);
    for locale in Locale::ALL {
        harness.get_by_label(locale.native_name());
    }
    harness.get_by_label("日本語").click();
    harness.run_steps(2);
    assert_eq!(harness.state().picked, vec![Some("ja".to_owned())]);
}

/// D-63, D-161: App settings, with its pinned language picker and tabs, fits the
/// smallest window with its page margin to spare, whether it opens there or the
/// window shrinks while it is open.
#[test]
fn app_settings_fit_the_smallest_window() {
    let fits = |harness: &egui_kittest::Harness<'_, SettingsState>| {
        let id = Id::new(("dialog", Dialog::Settings));
        let rect = harness
            .ctx
            .memory(|m| m.area_rect(id))
            .expect("the modal was drawn");
        let room = harness.ctx.content_rect().shrink(t::PAGE_MARGIN - 0.5);
        assert!(room.contains_rect(rect), "{rect:?} in {room:?}");
    };
    fits(&settings_harness(vec2(t::MIN_WIDTH, t::MIN_HEIGHT)));
    let mut harness = settings_harness(vec2(t::INITIAL_WIDTH, t::INITIAL_HEIGHT));
    fits(&harness);
    harness.set_size(vec2(t::MIN_WIDTH, t::MIN_HEIGHT));
    harness.run_steps(4);
    fits(&harness);
}

/// The modal's content area: its rect inside the overlay frame's margins.
fn modal_content(harness: &egui_kittest::Harness<'_, SettingsState>, shown: Dialog) -> Rect {
    let modal = harness
        .ctx
        .memory(|m| m.area_rect(Id::new(("dialog", shown))))
        .expect("the modal was drawn");
    let margin = t::overlay().total_margin();
    Rect::from_min_max(
        modal.min + vec2(margin.left, margin.top),
        modal.max - vec2(margin.right, margin.bottom),
    )
}

/// Checks a modal tab: everything inside the modal, nothing overlapping, the modal
/// inside the window, and the tab bar on one line.
fn check_modal_tab(
    problems: &mut crate::layout_check::Problems,
    harness: &egui_kittest::Harness<'_, SettingsState>,
    shown: Dialog,
    tabs: &[String],
) {
    use crate::layout_check::placed;
    let content = modal_content(harness, shown);
    let widgets = placed(harness);
    let room = harness.ctx.content_rect().shrink(t::PAGE_MARGIN - 0.5);
    if !room.contains_rect(content) {
        problems.fail(format_args!(
            "the modal {content:?} leaves the window {room:?}"
        ));
    }
    if content.width() > t::MODAL_WIDTH + 0.5 {
        problems.fail(format_args!(
            "the modal grew to {:.1} px, past MODAL_WIDTH",
            content.width()
        ));
    }
    problems.on_screen(&widgets, harness.ctx.content_rect().size());
    problems.inside(&widgets, content, "modal");
    problems.apart(&widgets, content);
    let tops: Vec<f32> = tabs
        .iter()
        .filter_map(|tab| widgets.iter().find(|w| &w.text == tab))
        .map(|w| w.rect.top())
        .collect();
    if tops.len() != tabs.len() {
        problems.fail(format_args!(
            "missing tabs: found {} of {tabs:?}",
            tops.len()
        ));
    } else if tops.iter().any(|top| (top - tops[0]).abs() > 0.5) {
        problems.fail(format_args!("the tabs {tabs:?} wrapped onto two lines"));
    }
}

/// localization.md §15.3, §15.6: App settings, with its pinned Language picker and four
/// tabs, fits inside MODAL_WIDTH on every tab in every language, at the default
/// window and the smallest window (D-63).
#[test]
fn app_settings_fit_in_every_language() {
    crate::layout_check::every_locale(|locale, size| {
        let mut problems = crate::layout_check::Problems::new("App settings", locale, size);
        let mut harness = settings_harness(size);
        let tabs = [
            "settings-setup-libraries",
            "settings-editor-audio",
            "settings-shortcuts",
            "settings-updates",
        ]
        .map(i18n::t);
        // The pinned picker reads in this language, with the English word beside.
        let label = i18n::t("language-label");
        if locale != Locale::En
            && !crate::layout_check::placed(&harness)
                .iter()
                .any(|w| w.text.contains(&label) && w.text.contains("Language"))
        {
            problems.fail(format_args!(
                "the Language picker label lost its English word"
            ));
        }
        for tab in [
            SettingsTab::Setup,
            SettingsTab::Editor,
            SettingsTab::Shortcuts,
            SettingsTab::Updates,
        ] {
            show_settings_tab(&harness.ctx, tab);
            harness.run_steps(3);
            check_modal_tab(&mut problems, &harness, Dialog::Settings, &tabs);
        }
        problems.into_report()
    });
}

/// The check above is real: a tab name far too long for the modal is caught.
#[test]
fn the_layout_check_catches_an_overflowing_tab_bar() {
    let long = "settings-setup-libraries = Настройка, библиотеки, папки и все прочие пути\n";
    let report = i18n::with_test_catalog(Locale::Ru, long, || {
        let size = vec2(t::MIN_WIDTH, t::MIN_HEIGHT);
        let mut problems = crate::layout_check::Problems::new("App settings", Locale::Ru, size);
        let harness = settings_harness(size);
        let tabs = [
            "settings-setup-libraries",
            "settings-editor-audio",
            "settings-shortcuts",
            "settings-updates",
        ]
        .map(i18n::t);
        check_modal_tab(&mut problems, &harness, Dialog::Settings, &tabs);
        problems.into_report()
    });
    assert!(
        report.contains("past the modal") || report.contains("past MODAL_WIDTH"),
        "{report}"
    );
}

/// localization.md §15.3, §15.6: the `F1` Help modal and its two tabs fit in every
/// language.
#[test]
fn help_fits_in_every_language() {
    crate::layout_check::every_locale(|locale, size| {
        let mut problems = crate::layout_check::Problems::new("Help", locale, size);
        let mut harness = dialog_harness(Dialog::Help, size);
        let tabs = ["help-shortcuts-gestures", "help-how-it-works"].map(i18n::t);
        for tab in [HelpTab::Shortcuts, HelpTab::HowItWorks] {
            harness.ctx.data_mut(|d| d.insert_temp(help_tab_id(), tab));
            harness.run_steps(3);
            check_modal_tab(&mut problems, &harness, Dialog::Help, &tabs);
        }
        problems.into_report()
    });
}

/// localization.md §15.3, §15.6: Home, with the title bar, the setup card and the status
/// bar, fits in every language at the default window and the smallest window (D-63).
#[test]
fn home_fits_in_every_language() {
    use eframe::egui::{ColorImage, TextureOptions};
    crate::layout_check::every_locale(|locale, size| {
        let mut problems = crate::layout_check::Problems::new("Home", locale, size);
        let mut harness = egui_kittest::Harness::builder()
            .with_size(size)
            .build_state(
                |ctx, s: &mut SettingsState| {
                    if ctx.cumulative_pass_nr() == 0 {
                        t::install(ctx);
                        return;
                    }
                    let logo = s.logo.get_or_insert_with(|| {
                        ctx.load_texture("logo", ColorImage::example(), TextureOptions::LINEAR)
                    });
                    let hint = Hint::default();
                    let emit = &mut |_| {};
                    title_bar(
                        ctx,
                        logo,
                        &Shell {
                            state: Some(&s.snapshot),
                            available: true,
                            custom_frame: true,
                            editor: None,
                            exporting: false,
                            separating: false,
                            hint: &hint,
                        },
                        emit,
                    );
                    status(ctx, Some(&s.snapshot), None, true, None, emit);
                    // As the app lays out Home.
                    egui::CentralPanel::default().show(ctx, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            let width =
                                (ui.available_width() - t::PAGE_MARGIN * 2.0).min(t::PAGE_WIDTH);
                            ui.vertical_centered(|ui| {
                                ui.add_space(t::PAGE_MARGIN);
                                ui.allocate_ui_with_layout(
                                    vec2(width, 0.0),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.set_width(width);
                                        landing(ui, logo, &s.snapshot, true, 1.0, emit);
                                    },
                                );
                            });
                        });
                    });
                },
                SettingsState {
                    snapshot: snapshot(),
                    logo: None,
                    picked: Vec::new(),
                },
            );
        harness.run_steps(4);
        let widgets = crate::layout_check::placed(&harness);
        let window = harness.ctx.content_rect();
        problems.on_screen(&widgets, window.size());
        problems.apart(&widgets, window);
        problems.into_report()
    });
}
