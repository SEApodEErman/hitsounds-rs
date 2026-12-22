use std::path::{Path, PathBuf};

/// ONNX Runtime license files that ship alongside the shared library (D-72, D-168).
const LICENSE_FILES: [&str; 2] = [
    "onnxruntime-LICENSE.txt",
    "onnxruntime-ThirdPartyNotices.txt",
];

fn main() -> std::io::Result<()> {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let (runtime_lib, fetch_script) = match target_os.as_str() {
        "windows" => ("onnxruntime.dll", "tools/fetch-onnxruntime.ps1"),
        "macos" => ("libonnxruntime.dylib", "tools/fetch-onnxruntime.sh"),
        _ => ("libonnxruntime.so", "tools/fetch-onnxruntime.sh"),
    };
    if target_os == "windows" {
        windows_resources()?;
        // D-132: the DLLs the exe imports are looked up in System32 only, never next to
        // it, so a DLL planted beside a portable copy (say in Downloads) isn't loaded.
        // 0x800 is LOAD_LIBRARY_SEARCH_SYSTEM32.
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        }
    }
    bundle_runtime(runtime_lib, fetch_script)?;
    Ok(())
}

/// The app manifest: it runs as the user who started it, and it is long-path aware, so
/// where Windows allows paths past 260 characters (the `LongPathsEnabled` policy) the
/// file dialogs and the shell calls take them too. Rust's own file calls already handle
/// long paths without it (large-libraries.md §24).
#[cfg(windows)]
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings xmlns:ws2="http://schemas.microsoft.com/SMI/2016/WindowsSettings">
      <ws2:longPathAware>true</ws2:longPathAware>
    </windowsSettings>
  </application>
</assembly>
"#;

/// The exe's icon, version info and manifest. `winresource` is a build dependency only
/// on a Windows host, which is the only host that builds the Windows app.
#[cfg(windows)]
fn windows_resources() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    winresource::WindowsResource::new()
        .set("ProductName", "hitsounds-rs")
        .set("FileDescription", "hitsounds-rs")
        .set_icon("assets/icon.ico")
        .set_manifest(MANIFEST)
        .compile()
}

#[cfg(not(windows))]
fn windows_resources() -> std::io::Result<()> {
    Err(std::io::Error::other(
        "the Windows app is built on a Windows host, for its icon and version info",
    ))
}

/// Copies the runtime into the profile folder (`target/<profile>/`), where the binary is (D-74, D-168).
fn bundle_runtime(runtime_lib: &str, fetch_script: &str) -> std::io::Result<()> {
    let source = Path::new("runtime");
    let files = [runtime_lib, LICENSE_FILES[0], LICENSE_FILES[1]];
    for file in files {
        println!("cargo:rerun-if-changed=runtime/{file}");
    }
    if !source.join(runtime_lib).is_file() {
        println!(
            "cargo:warning=ONNX Runtime ({runtime_lib}) is missing, so drum separation will be unavailable. Run {fetch_script} once."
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
    for file in files {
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
