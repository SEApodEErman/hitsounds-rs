#!/usr/bin/env bash
# Packages a release build for macOS or Linux (D-169), beside package.ps1 for Windows.
#
#   macOS: dist/hitsounds-rs-<version>-macos-arm64.dmg, holding an ad-hoc-signed
#          hitsounds-rs.app with libonnxruntime.dylib in Contents/Frameworks/ (D-168),
#          an Info.plist and an .icns icon, beside a link to /Applications.
#          dist/symbols/hitsounds-rs-<version>-macos-arm64.dSYM.zip has its debug
#          symbols, for reading crash logs (not a release file).
#   Linux: dist/hitsounds-rs-<version>-linux-x86_64.AppImage, on the static type 2
#          runtime so it doesn't need libfuse2. The binary keeps its line tables, and
#          libonnxruntime.so sits next to it.
#
# Neither is code signed beyond the ad-hoc signature (D-169). SHA256SUMS.txt is
# written by the release workflow over every OS's files (D-128).
#
# Run from the repository root after `bash tools/fetch-onnxruntime.sh` and
# `cargo build --release -p hitsounds-rs`. A build in another target folder is found
# through CARGO_TARGET_DIR.
set -euo pipefail

# One scratch folder for the bundle, the icon set and the AppDir, removed however the
# script ends, so a failed run leaves nothing in the temp folder.
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
binary="${CARGO_TARGET_DIR:-target}/release/hitsounds-rs"
runtime_dir=crates/hitsounds-rs/runtime
assets_dir=crates/hitsounds-rs/assets
icon="$assets_dir/icon.png"
mkdir -p dist

if [ ! -f "$binary" ]; then
    echo "Missing $binary. Run cargo build --release -p hitsounds-rs first." >&2
    exit 1
fi

require_runtime() {
    for req in "$runtime_dir/$1" \
        "$runtime_dir/onnxruntime-LICENSE.txt" \
        "$runtime_dir/onnxruntime-ThirdPartyNotices.txt"
    do
        if [ ! -f "$req" ]; then
            echo "Missing $req. Run bash tools/fetch-onnxruntime.sh first." >&2
            exit 1
        fi
    done
}

# Licenses go with every package, the same files as package.ps1 ships (D-208). No
# `|| true`: a license that fails to copy must stop the build, not ship a package
# without it.
copy_licenses() {
    cp LICENSE* THIRD_PARTY_NOTICES.md THIRD_PARTY_LICENSES.txt \
        "$assets_dir/Inter-OFL.txt" \
        "$assets_dir/IBMPlexMono-OFL.txt" \
        "$assets_dir/NotoSansCJK-OFL.txt" \
        "$assets_dir/Phosphor-MIT.txt" \
        "$runtime_dir/onnxruntime-LICENSE.txt" \
        "$runtime_dir/onnxruntime-ThirdPartyNotices.txt" \
        "$1/"
}

sha256_of() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{print tolower($1)}'
    else
        shasum -a 256 "$1" | awk '{print tolower($1)}'
    fi
}

# Downloads `url` to `path` once and checks it against `sha256` (D-129).
fetch_pinned() {
    local url=$1 path=$2 sha256=$3
    if [ ! -f "$path" ] || [ "$(sha256_of "$path")" != "$sha256" ]; then
        curl -fsSL --retry 3 -o "$path.part" "$url"
        mv "$path.part" "$path"
    fi
    local actual
    actual=$(sha256_of "$path")
    if [ "$actual" != "$sha256" ]; then
        echo "SHA-256 mismatch for $(basename "$path"): expected $sha256, got $actual" >&2
        rm -f "$path"
        exit 1
    fi
}

case "$(uname -s)" in
Darwin)
    if [ "$(uname -m)" != "arm64" ]; then
        # ONNX Runtime 1.31.1 has no Intel macOS build (fetch-onnxruntime.sh).
        echo "The macOS package is built on Apple Silicon only." >&2
        exit 1
    fi
    require_runtime libonnxruntime.dylib

    app="$scratch/dmg/hitsounds-rs.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Frameworks" "$app/Contents/Resources"
    cp "$binary" "$app/Contents/MacOS/hitsounds-rs"
    cp "$runtime_dir/libonnxruntime.dylib" "$app/Contents/Frameworks/libonnxruntime.dylib"
    chmod 0755 "$app/Contents/Frameworks/libonnxruntime.dylib"
    copy_licenses "$app/Contents/Resources"

    # The icon: every size iconutil takes up to the 256 px source.
    iconset="$scratch/hitsounds-rs.iconset"
    mkdir -p "$iconset"
    for size in 16 32 128 256; do
        sips -z "$size" "$size" "$icon" --out "$iconset/icon_${size}x${size}.png" >/dev/null
    done
    sips -z 32 32 "$icon" --out "$iconset/icon_16x16@2x.png" >/dev/null
    sips -z 64 64 "$icon" --out "$iconset/icon_32x32@2x.png" >/dev/null
    sips -z 256 256 "$icon" --out "$iconset/icon_128x128@2x.png" >/dev/null
    iconutil -c icns "$iconset" -o "$app/Contents/Resources/hitsounds-rs.icns"

    cat >"$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleDisplayName</key><string>hitsounds-rs</string>
    <key>CFBundleExecutable</key><string>hitsounds-rs</string>
    <key>CFBundleIconFile</key><string>hitsounds-rs</string>
    <key>CFBundleIdentifier</key><string>dev.hitsounds-rs.app</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleName</key><string>hitsounds-rs</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>${version}</string>
    <key>CFBundleVersion</key><string>${version}</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.music</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
    plutil -lint "$app/Contents/Info.plist"

    # D-169: Apple Silicon runs no unsigned arm64 code, so sign ad hoc. No hardened
    # runtime, so library validation doesn't stop the bundled dylib from loading.
    codesign --force --deep --sign - "$app"
    codesign --verify --deep --strict "$app"

    # The disk image: the app beside a link to /Applications, to drag it across.
    ln -s /Applications "$scratch/dmg/Applications"
    dmg="dist/hitsounds-rs-${version}-macos-arm64.dmg"
    rm -f "$dmg"
    hdiutil create -volname "hitsounds-rs ${version}" -srcfolder "$scratch/dmg" \
        -fs HFS+ -format UDZO -ov "$dmg" >/dev/null
    hdiutil verify "$dmg" >/dev/null

    # Debug symbols stay in the object files on macOS until dsymutil gathers them
    # (§17.11). Kept as a build file for reading crash logs, not shipped.
    mkdir -p dist/symbols
    dsymutil "$binary" -o "$scratch/hitsounds-rs.dSYM"
    ditto -c -k --keepParent "$scratch/hitsounds-rs.dSYM" \
        "dist/symbols/hitsounds-rs-${version}-macos-arm64.dSYM.zip"
    ;;
Linux)
    if [ "$(uname -m)" != "x86_64" ]; then
        echo "The Linux package is built for x86_64 only." >&2
        exit 1
    fi
    require_runtime libonnxruntime.so

    # appimagetool and the static runtime, pinned by version and SHA-256 (D-129). The
    # tool runs from the cache folder, never from the repository.
    tools="${XDG_CACHE_HOME:-$HOME/.cache}/hitsounds-rs-appimage"
    mkdir -p "$tools"
    appimagetool="$tools/appimagetool-1.9.1-x86_64.AppImage"
    runtime="$tools/runtime-20251108-x86_64"
    fetch_pinned \
        https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
        "$appimagetool" ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
    fetch_pinned \
        https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
        "$runtime" 2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
    chmod 0755 "$appimagetool"

    # The AppDir. ONNX Runtime sits next to the binary, where the app looks (D-168).
    # GL, Wayland, X11 and ALSA come from the host, never from the AppImage (§17.11).
    appdir="$scratch/hitsounds-rs.AppDir"
    mkdir -p "$appdir/usr/bin" "$appdir/usr/share/licenses/hitsounds-rs" \
        "$appdir/usr/share/applications" "$appdir/usr/share/icons/hicolor/256x256/apps"
    cp "$binary" "$appdir/usr/bin/hitsounds-rs"
    cp "$runtime_dir/libonnxruntime.so" "$appdir/usr/bin/libonnxruntime.so"
    chmod 0755 "$appdir/usr/bin/hitsounds-rs" "$appdir/usr/bin/libonnxruntime.so"
    copy_licenses "$appdir/usr/share/licenses/hitsounds-rs"
    ln -s usr/bin/hitsounds-rs "$appdir/AppRun"

    # The .desktop file is named for the app id, which the window reports to the
    # desktop, so the desktop matches the running window to this entry (§17.11).
    desktop="$appdir/dev.hitsounds-rs.app.desktop"
    cat >"$desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=hitsounds-rs
GenericName=Hitsounding editor
Comment=Hitsound osu! beatmaps like a DAW
Exec=hitsounds-rs
Icon=dev.hitsounds-rs.app
Categories=AudioVideo;Audio;
StartupWMClass=dev.hitsounds-rs.app
Terminal=false
DESKTOP
    cp "$desktop" "$appdir/usr/share/applications/"
    cp "$icon" "$appdir/dev.hitsounds-rs.app.png"
    cp "$icon" "$appdir/usr/share/icons/hicolor/256x256/apps/dev.hitsounds-rs.app.png"
    ln -s dev.hitsounds-rs.app.png "$appdir/.DirIcon"

    appimage="dist/hitsounds-rs-${version}-linux-x86_64.AppImage"
    rm -f "$appimage"
    # The tool is itself an AppImage: extract-and-run works without FUSE, as on CI.
    ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$appimagetool" --no-appstream \
        --runtime-file "$runtime" "$appdir" "$appimage"
    chmod 0755 "$appimage"
    # The runtime answers this itself, without mounting or starting the app: a check
    # that the static runtime is in front of the image.
    "$appimage" --appimage-offset >/dev/null
    ;;
*)
    echo "package.sh packages macOS and Linux builds; use package.ps1 on Windows" >&2
    exit 1
    ;;
esac
ls -l dist
