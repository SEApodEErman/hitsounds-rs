#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod chrome;
#[cfg(windows)]
mod crash;
#[cfg(windows)]
mod editor;
#[cfg(windows)]
mod export_view;
#[cfg(windows)]
mod i18n;
#[cfg(windows)]
mod keys;
#[cfg(all(windows, test))]
mod layout_check;
#[cfg(windows)]
mod mapsets;
#[cfg(windows)]
mod notices;
#[cfg(windows)]
mod palette;
#[cfg(windows)]
mod theme;
#[cfg(windows)]
mod update;
#[cfg(windows)]
mod views;
#[cfg(windows)]
mod widgets;
#[cfg(windows)]
mod worker;

/// D-132: a DLL the app loads by name later, such as a graphics or audio driver's, is
/// looked for in the exe's folder and System32 only, never in the current folder or
/// on PATH. ONNX Runtime is always loaded by full path. The exe's own imports are
/// limited to System32 when it is linked (`build.rs`).
#[cfg(windows)]
fn harden_dll_search() {
    use windows_sys::Win32::System::LibraryLoader::{
        LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, SetDefaultDllDirectories,
    };
    // SAFETY: takes flags only and changes nothing but the process's DLL search.
    unsafe {
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
    }
}

#[cfg(windows)]
fn main() {
    use eframe::egui::{ViewportBuilder, vec2};

    harden_dll_search();
    crash::install();
    update::tidy();
    // D-150: pick the language before the window opens, so the first frame already
    // has its strings and CJK font face (theme::install reads it).
    let stored = worker::settings_file().and_then(|file| hs_session::settings::peek_language(&file));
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
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title(i18n::t("startup-error-title"))
                .set_description(error.to_string())
                .show();
        }
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("hitsounds-rs requires Windows 10 or 11.");
}

#[cfg(all(test, windows))]
mod dll_tests {
    #[test]
    fn onnx_runtime_still_loads_with_the_restricted_dll_search() {
        // D-132. build.rs copies the runtime next to the exe, one folder above tests.
        super::harden_dll_search();
        let exe = std::env::current_exe().unwrap();
        let dll = exe.parent().unwrap().parent().unwrap().join("onnxruntime.dll");
        if !dll.is_file() {
            eprintln!("skipped: run tools/fetch-onnxruntime.ps1 for ONNX Runtime");
            return;
        }
        // The runtime loads before the model is read, so a model that isn't one fails
        // on the model, not the runtime.
        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("not-a-model.onnx");
        std::fs::write(&model, b"not a model").unwrap();
        let error = hs_session::separation::check_model(&model, &dll).unwrap_err();
        assert!(!error.contains("cannot load ONNX Runtime"), "{error}");
        assert!(error.contains("not a drums model"), "{error}");
    }
}
