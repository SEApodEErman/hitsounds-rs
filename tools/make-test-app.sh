#!/usr/bin/env bash
# Packs a release build into a test download for macOS or Linux (roadmap/cross-platform.md,
# D-168, D-169). Not the Phase 7 packaging: no .dmg, no AppImage, and no signed checksums.
#
#   macOS: dist/hitsounds-rs-<version>-macos-arm64.zip, holding an ad-hoc-signed
#          hitsounds-rs.app (D-169) with libonnxruntime.dylib in Contents/Frameworks/,
#          a minimal Info.plist, and an .icns icon.
#   Linux: dist/hitsounds-rs-<version>-linux-x86_64.tar.gz, the binary,
#          libonnxruntime.so, and licenses.
#
# Run from the repository root after `tools/fetch-onnxruntime.sh` and
# `cargo build --release -p hitsounds-rs`.
set -euo pipefail

# One scratch folder for the icon set and the Linux staging folder, removed however the
# script ends, so a failed run leaves nothing in the temp folder.
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
binary=target/release/hitsounds-rs
runtime_dir=crates/hitsounds-rs/runtime
mkdir -p dist

case "$(uname -s)" in
Darwin)
    for req in \
        "$runtime_dir/libonnxruntime.dylib" \
        "$runtime_dir/onnxruntime-LICENSE.txt" \
        "$runtime_dir/onnxruntime-ThirdPartyNotices.txt"
    do
        if [ ! -f "$req" ]; then
            echo "Missing $req. Run bash tools/fetch-onnxruntime.sh first." >&2
            exit 1
        fi
    done

    app=dist/hitsounds-rs.app
    rm -rf "$app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Frameworks" "$app/Contents/Resources"
    cp "$binary" "$app/Contents/MacOS/hitsounds-rs"
    cp "$runtime_dir/libonnxruntime.dylib" "$app/Contents/Frameworks/libonnxruntime.dylib"
    chmod 0755 "$app/Contents/Frameworks/libonnxruntime.dylib"
    # No `|| true` here: a license that fails to copy must stop the build, not ship a
    # bundle without it (the ONNX files were checked above, the others are in the repo).
    cp LICENSE* THIRD_PARTY_NOTICES.md \
        "$runtime_dir/onnxruntime-LICENSE.txt" \
        "$runtime_dir/onnxruntime-ThirdPartyNotices.txt" \
        "$app/Contents/Resources/"

    # The icon: every size iconutil takes up to the 256 px source.
    iconset="$scratch/hitsounds-rs.iconset"
    mkdir -p "$iconset"
    source=crates/hitsounds-rs/assets/icon.png
    for size in 16 32 128 256; do
        sips -z "$size" "$size" "$source" --out "$iconset/icon_${size}x${size}.png" >/dev/null
    done
    sips -z 32 32 "$source" --out "$iconset/icon_16x16@2x.png" >/dev/null
    sips -z 64 64 "$source" --out "$iconset/icon_32x32@2x.png" >/dev/null
    sips -z 256 256 "$source" --out "$iconset/icon_128x128@2x.png" >/dev/null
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

    # D-169: Apple Silicon runs no unsigned arm64 code, so sign ad hoc.
    codesign --force --deep --sign - "$app"
    codesign --verify --deep --strict "$app"
    # ditto keeps the signature and attributes that a plain zip would lose.
    ditto -c -k --keepParent "$app" "dist/hitsounds-rs-${version}-macos-arm64.zip"
    ;;
Linux)
    for req in \
        "$runtime_dir/libonnxruntime.so" \
        "$runtime_dir/onnxruntime-LICENSE.txt" \
        "$runtime_dir/onnxruntime-ThirdPartyNotices.txt"
    do
        if [ ! -f "$req" ]; then
            echo "Missing $req. Run bash tools/fetch-onnxruntime.sh first." >&2
            exit 1
        fi
    done

    stage="$scratch/hitsounds-rs-${version}"
    mkdir -p "$stage"
    cp "$binary" "$stage/"
    cp "$runtime_dir/libonnxruntime.so" "$stage/"
    chmod 0755 "$stage/libonnxruntime.so"
    cp LICENSE* THIRD_PARTY_NOTICES.md \
        "$runtime_dir/onnxruntime-LICENSE.txt" \
        "$runtime_dir/onnxruntime-ThirdPartyNotices.txt" \
        "$stage/"
    tar -C "$scratch" -czf "dist/hitsounds-rs-${version}-linux-x86_64.tar.gz" \
        "$(basename "$stage")"
    ;;
*)
    echo "make-test-app.sh packs macOS and Linux builds only" >&2
    exit 1
    ;;
esac
ls -l dist
