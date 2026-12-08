#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod crash;
mod editor;
mod export_view;
mod file_dialog;
mod i18n;
mod keys;
#[cfg(test)]
mod layout_check;
mod mapsets;
mod notices;
mod palette;
mod platform;
mod theme;
mod update;
mod views;
mod widgets;
mod worker;

fn main() {
    use eframe::egui::{ViewportBuilder, vec2};

    platform::harden_dll_search();
    crash::install();
    update::tidy();
    // D-150: pick the language before the window opens, so the first frame already
    // has its strings and CJK font face (theme::install reads it).
    let stored =
        worker::settings_file().and_then(|file| hs_session::settings::peek_language(&file));
    i18n::set_locale(i18n::resolve_locale(stored.as_deref()));
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("bundled app icon is a PNG");
    let size = vec2(theme::INITIAL_WIDTH, theme::INITIAL_HEIGHT);
    // QA runs can ask for a window size, to check the layout at its narrowest.
    #[cfg(debug_assertions)]
    let size = std::env::var("HITSOUNDS_RS_QA_SIZE")
        .ok()
        .and_then(|value| {
            let (width, height) = value.split_once('x')?;
            Some(vec2(width.parse().ok()?, height.parse().ok()?))
        })
        .unwrap_or(size);
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_app_id("dev.hitsounds-rs.app")
            .with_inner_size(size)
            .with_min_inner_size(vec2(theme::MIN_WIDTH, theme::MIN_HEIGHT))
            .with_icon(icon.clone()),
        centered: true,
        persistence_path: worker::config_folder().map(|dir| dir.join("window.ron")),
        ..Default::default()
    };
    let result = eframe::run_native(
        "hitsounds-rs",
        options,
        Box::new(move |cc| Ok(Box::new(app::Studio::new(cc, &icon)?))),
    );
    match result {
        // D-84: a downloaded update is applied once the window is gone.
        Ok(()) => update::apply_on_exit(),
        Err(error) => {
            // A message dialog needs zenity or kdialog on Linux, so say it on stderr
            // too (§17.11).
            eprintln!("{}: {error}", i18n::t("startup-error-title"));
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title(i18n::t("startup-error-title"))
                .set_description(error.to_string())
                .show();
        }
    }
}

#[cfg(test)]
mod runtime_tests {
    #[test]
    fn onnx_runtime_loads_from_the_bundled_path() {
        // D-132, D-168. build.rs copies the OS runtime into target/<profile>/, one folder
        // above deps/. On Windows this also verifies System32-only DLL search stays
        // intact when loading ONNX Runtime by full path.
        crate::platform::harden_dll_search();
        let exe = std::env::current_exe().unwrap();
        let lib_name = crate::worker::runtime_lib_name(std::env::consts::OS);
        let profile = exe
            .ancestors()
            .find(|path| path.ends_with("build"))
            .and_then(std::path::Path::parent)
            .unwrap_or_else(|| exe.parent().unwrap().parent().unwrap());
        let lib = profile.join(lib_name);
        if !lib.is_file() {
            assert!(
                std::env::var_os("CI").is_none(),
                "ONNX Runtime ({lib_name}) must be fetched in CI at {}",
                lib.display()
            );
            let hint = if cfg!(windows) {
                "tools/fetch-onnxruntime.ps1"
            } else {
                "tools/fetch-onnxruntime.sh"
            };
            eprintln!("skipped: run {hint} for ONNX Runtime");
            return;
        }
        // The runtime loads before the model is read, so a model that isn't one fails
        // on the model, not the runtime.
        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("not-a-model.onnx");
        std::fs::write(&model, b"not a model").unwrap();
        let error = hs_session::separation::check_model(&model, &lib).unwrap_err();
        assert!(!error.contains("cannot load ONNX Runtime"), "{error}");
        assert!(error.contains("not a drums model"), "{error}");
    }
}
