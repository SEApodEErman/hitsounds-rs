#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod crash;
mod editor;
mod export_view;
mod file_dialog;
#[cfg(feature = "film-capture")]
mod film_mode;
mod i18n;
#[cfg(test)]
mod layout_check;
mod library_scanner;
mod mapset_picker;
mod notice_text;
mod palette;
mod platform;
mod shortcuts;
mod theme;
mod update;
mod views;
mod widgets;
mod worker;

fn main() {
    use eframe::egui::{ViewportBuilder, vec2};

    #[cfg(feature = "film-capture")]
    if film_mode::on() {
        hs_session::film_enable();
    }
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
        // D-164: on macOS the top bar runs under the traffic lights.
        viewport: platform::window_style(
            ViewportBuilder::default()
                .with_app_id("dev.hitsounds-rs.app")
                .with_inner_size(size)
                .with_min_inner_size(vec2(theme::MIN_WIDTH, theme::MIN_HEIGHT))
                .with_icon(icon.clone()),
        ),
        centered: true,
        persistence_path: worker::config_folder().map(|dir| dir.join("window.ron")),
        ..Default::default()
    };
    #[cfg(feature = "film-capture")]
    let options = if film_mode::on() {
        eframe::NativeOptions {
            viewport: options
                .viewport
                .with_max_inner_size(vec2(9000.0, 6000.0))
                .with_clamp_size_to_monitor_size(false)
                .with_position(eframe::egui::pos2(-15000.0, -9000.0))
                .with_active(false)
                .with_taskbar(false),
            centered: false,
            persist_window: false,
            vsync: false,
            ..options
        }
    } else {
        options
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
            // too (cross-platform.md §17.11).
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
    use std::path::Path;

    /// The folder build.rs copied the runtime into, `target/<profile>/`, found from the
    /// test binary. Cargo has two layouts: the binary is in `<profile>/deps/`, or (from
    /// Cargo 1.100) in `<profile>/build/<package>/<hash>/out/`. In the second the
    /// nearest folder named `build` above the binary is the profile's own. The first is
    /// recognised by `deps` and never searched, because a checkout or `CARGO_TARGET_DIR`
    /// below any folder named `build` would be found instead.
    fn profile_dir(exe: &Path) -> Option<&Path> {
        let dir = exe.parent()?;
        if dir.file_name()? == "deps" {
            return dir.parent();
        }
        exe.ancestors()
            .skip(1)
            .find(|path| path.file_name().is_some_and(|name| name == "build"))
            .and_then(Path::parent)
    }

    #[test]
    fn the_profile_folder_is_found_under_any_checkout_path() {
        for root in [
            "/home/me/repo",
            "/home/me/build/repo",
            "/build",
            "/ci/build/x/build/y",
            "C:/build/target-dir",
        ] {
            let root = Path::new(root);
            for target in [
                "target/debug",
                "target/release",
                "target/aarch64-apple-darwin/debug",
            ] {
                let profile = root.join(target);
                let deps = profile.join("deps/hitsounds_rs-1a2b");
                assert_eq!(profile_dir(&deps), Some(profile.as_path()), "{deps:?}");
                let build = profile.join("build/hitsounds-rs/1a2b/out/hitsounds_rs-1a2b");
                assert_eq!(profile_dir(&build), Some(profile.as_path()), "{build:?}");
            }
        }
        // Neither layout: nothing to guess from.
        assert_eq!(profile_dir(Path::new("/opt/tools/hitsounds_rs")), None);
    }

    #[test]
    fn onnx_runtime_loads_from_the_bundled_path() {
        // The runtime ships beside the app (D-168), loaded by full path so no DLL of that
        // name from elsewhere is used (D-132). build.rs copies the OS runtime into
        // target/<profile>/, one folder above deps/. On Windows this also verifies
        // System32-only DLL search stays intact when loading ONNX Runtime by full path.
        crate::platform::harden_dll_search();
        let exe = std::env::current_exe().unwrap();
        let lib_name = crate::worker::runtime_lib_name(std::env::consts::OS);
        let profile = profile_dir(&exe)
            .unwrap_or_else(|| panic!("no profile folder above the test binary {}", exe.display()));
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
