//! Drum separation's files: ONNX Runtime (D-74, D-168) and the scripts that make the model
//! (D-71, D-121).

use super::folders::local_folder;
use std::path::{Path, PathBuf};

/// The ONNX Runtime library filename for `target_os` (`std::env::consts::OS`, D-168).
pub fn runtime_lib_name(target_os: &str) -> &'static str {
    match target_os {
        "windows" => "onnxruntime.dll",
        "macos" => "libonnxruntime.dylib",
        _ => "libonnxruntime.so",
    }
}

/// Resolves the ONNX Runtime library path from the running executable `exe` and
/// `target_os` (D-132, D-168): `<app>/Contents/Frameworks/libonnxruntime.dylib` inside
/// a macOS `.app` bundle, otherwise next to the executable.
pub(crate) fn runtime_path_for(exe: &Path, target_os: &str) -> Option<PathBuf> {
    let exe_dir = exe.parent()?;
    let lib = runtime_lib_name(target_os);
    if target_os == "macos"
        && exe_dir.file_name() == Some(std::ffi::OsStr::new("MacOS"))
        && let Some(contents) = exe_dir.parent()
        && contents.file_name() == Some(std::ffi::OsStr::new("Contents"))
        && contents
            .parent()
            .and_then(|app| app.extension())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("app"))
    {
        return Some(contents.join("Frameworks").join(lib));
    }
    Some(exe_dir.join(lib))
}

/// The ONNX Runtime the app ships next to its binary (or in `Contents/Frameworks/` on
/// macOS, D-72, D-168). `HS_ORT_DYLIB` overrides it in dev builds only, so an
/// environment variable can't make a release load another library (D-132). Always a full
/// path: a bare name would be searched for. With no exe folder the path is empty, and
/// separation reports the runtime as missing.
pub fn runtime_path() -> PathBuf {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("HS_ORT_DYLIB") {
        return PathBuf::from(path);
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| runtime_path_for(&exe, std::env::consts::OS))
        .unwrap_or_default()
}

/// The scripts that make the drums model, embedded so a release can write them out
/// (D-121, D-168). The portable archive must stay flat (D-84), so they don't ship as
/// files.
pub(super) const EXPORT_DRUMS_PY: &str =
    include_str!("../../../../tools/demucs-export/export_drums_onnx.py");
pub(super) const REFERENCE_PY: &str = include_str!("../../../../tools/demucs-export/reference.py");
const MAKE_DRUMS_PS1: &str = include_str!("../../../../tools/demucs-export/make-drums-model.ps1");
const MAKE_DRUMS_SH: &str = include_str!("../../../../tools/demucs-export/make-drums-model.sh");
// D-133: the packages each script installs, pinned with SHA-256 hashes per platform.
const REQUIREMENTS_WIN_X64: &str = include_str!("../../../../tools/demucs-export/requirements.txt");
const REQUIREMENTS_LINUX_X64: &str =
    include_str!("../../../../tools/demucs-export/requirements-linux-x86_64.txt");
const REQUIREMENTS_LINUX_ARM64: &str =
    include_str!("../../../../tools/demucs-export/requirements-linux-aarch64.txt");
const REQUIREMENTS_MACOS_ARM64: &str =
    include_str!("../../../../tools/demucs-export/requirements-macos-arm64.txt");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ModelBundle {
    pub script_name: &'static str,
    pub script_text: &'static str,
    pub executable: bool,
    pub requirements_name: &'static str,
    pub requirements_text: &'static str,
}

/// Picks the model-export script and hash-locked requirements for `(os, arch)`
/// (D-121, D-133, D-168).
pub(crate) fn model_bundle_for(os: &str, arch: &str) -> Result<ModelBundle, String> {
    match (os, arch) {
        ("windows", "x86_64") => Ok(ModelBundle {
            script_name: "make-drums-model.ps1",
            script_text: MAKE_DRUMS_PS1,
            executable: false,
            requirements_name: "requirements.txt",
            requirements_text: REQUIREMENTS_WIN_X64,
        }),
        ("linux", "x86_64") => Ok(ModelBundle {
            script_name: "make-drums-model.sh",
            script_text: MAKE_DRUMS_SH,
            executable: true,
            requirements_name: "requirements-linux-x86_64.txt",
            requirements_text: REQUIREMENTS_LINUX_X64,
        }),
        ("linux", "aarch64") => Ok(ModelBundle {
            script_name: "make-drums-model.sh",
            script_text: MAKE_DRUMS_SH,
            executable: true,
            requirements_name: "requirements-linux-aarch64.txt",
            requirements_text: REQUIREMENTS_LINUX_ARM64,
        }),
        ("macos", "aarch64") => Ok(ModelBundle {
            script_name: "make-drums-model.sh",
            script_text: MAKE_DRUMS_SH,
            executable: true,
            requirements_name: "requirements-macos-arm64.txt",
            requirements_text: REQUIREMENTS_MACOS_ARM64,
        }),
        _ => Err(format!(
            "No locked model-export requirements exist for {os} ({arch})."
        )),
    }
}

/// The file `make-drums-model` writes next to itself by default.
pub const MADE_MODEL: &str = "htdemucs_ft_drums.onnx";

/// Where the model scripts are written: local app data, since the model is 185 MB
/// and shouldn't roam with the profile (D-121).
pub fn model_script_folder() -> Option<PathBuf> {
    local_folder().map(|d| d.join("drums-model"))
}

/// The model the script made, once it exists (D-121).
pub fn made_model() -> Option<PathBuf> {
    Some(model_script_folder()?.join(MADE_MODEL)).filter(|path| path.is_file())
}

/// Writes the model scripts for `(os, arch)` into `folder` and returns the path of the
/// one to run. Only the scripts are replaced; the Python environment and a made model
/// stay.
pub(crate) fn write_model_scripts_for(
    folder: &Path,
    os: &str,
    arch: &str,
) -> Result<PathBuf, String> {
    let bundle = model_bundle_for(os, arch)?;
    let io = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(folder).map_err(io)?;
    for (name, text) in [
        (bundle.script_name, bundle.script_text),
        ("export_drums_onnx.py", EXPORT_DRUMS_PY),
        ("reference.py", REFERENCE_PY),
        (bundle.requirements_name, bundle.requirements_text),
    ] {
        std::fs::write(folder.join(name), text).map_err(io)?;
    }
    #[cfg(unix)]
    if bundle.executable {
        use std::os::unix::fs::PermissionsExt;
        let script = folder.join(bundle.script_name);
        let mut perms = std::fs::metadata(&script).map_err(io)?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&script, perms).map_err(io)?;
    }
    Ok(folder.join(bundle.script_name))
}

/// Writes the model scripts for the current OS and architecture into `folder`.
pub(super) fn write_model_scripts(folder: &Path) -> Result<PathBuf, String> {
    write_model_scripts_for(folder, std::env::consts::OS, std::env::consts::ARCH)
}
