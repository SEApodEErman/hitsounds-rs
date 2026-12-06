use std::path::{Path, PathBuf};

/// ONNX Runtime files that ship next to the exe for drum separation (D-72), fetched
/// into `runtime/` by `tools/fetch-onnxruntime.ps1`.
const RUNTIME_FILES: [&str; 3] = [
    "onnxruntime.dll",
    "onnxruntime-LICENSE.txt",
    "onnxruntime-ThirdPartyNotices.txt",
];

fn main() -> std::io::Result<()> {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows_resources()?;
        // TODO(port 6): the runtime's name on macOS and Linux (D-168).
        bundle_runtime()?;
        // D-132: the DLLs the exe imports are looked up in System32 only, never next to
        // it, so a DLL planted beside a portable copy (say in Downloads) isn't loaded.
        // 0x800 is LOAD_LIBRARY_SEARCH_SYSTEM32.
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        }
    }
    Ok(())
}

/// The exe's icon and version info. `winresource` is a build dependency only on a
/// Windows host, which is the only host that builds the Windows app.
#[cfg(windows)]
fn windows_resources() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    winresource::WindowsResource::new()
        .set("ProductName", "hitsounds-rs")
        .set("FileDescription", "hitsounds-rs")
        .set_icon("assets/icon.ico")
        .compile()
}

#[cfg(not(windows))]
fn windows_resources() -> std::io::Result<()> {
    Err(std::io::Error::other(
        "the Windows app is built on a Windows host, for its icon and version info",
    ))
}

/// Copies the runtime into the profile folder (`target/<profile>/`), where the exe is (D-74).
fn bundle_runtime() -> std::io::Result<()> {
    let source = Path::new("runtime");
    for file in RUNTIME_FILES {
        println!("cargo:rerun-if-changed=runtime/{file}");
    }
    if !source.join(RUNTIME_FILES[0]).is_file() {
        println!(
            "cargo:warning=ONNX Runtime is missing, so drum separation will be unavailable. Run tools/fetch-onnxruntime.ps1 once."
        );
        return Ok(());
    }
    // Cargo 1.100 changed OUT_DIR from build/<package>-<hash>/out to
    // build/<package>/<hash>/out. Find the build folder instead of assuming a depth.
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let Some(profile) = out
        .ancestors()
        .find(|path| path.ends_with("build"))
        .and_then(Path::parent)
    else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "Cannot find the profile folder from OUT_DIR {}",
                out.display()
            ),
        ));
    };
    for file in RUNTIME_FILES {
        let from = source.join(file);
        let to = profile.join(file);
        let stale = std::fs::metadata(&to)
            .and_then(|m| m.modified())
            .ok()
            .zip(std::fs::metadata(&from).and_then(|m| m.modified()).ok())
            .is_none_or(|(to, from)| to < from);
        if from.is_file() && stale {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}
