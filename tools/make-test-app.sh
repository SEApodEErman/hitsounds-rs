#!/usr/bin/env bash
# Packs a release build into a test download for macOS or Linux (port Phase 3a,
# roadmap/cross-platform.md). Not the Phase 7 packaging: no .dmg, no AppImage, no
# drum separation (D-168, Phase 6), and no signed checksums.
#
#   macOS: dist/hitsounds-rs-<version>-macos-arm64.zip, holding an ad-hoc-signed
#          hitsounds-rs.app (D-169) with a minimal Info.plist and an .icns icon.
#   Linux: dist/hitsounds-rs-<version>-linux-x86_64.tar.gz, the binary and licenses.
#
# Run from the repository root after `cargo build --release -p hitsounds-rs`.
set -euo pipefail

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
binary=target/release/hitsounds-rs
mkdir -p dist

case "$(uname -s)" in
Darwin)
    app=dist/hitsounds-rs.app
    rm -rf "$app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    cp "$binary" "$app/Contents/MacOS/hitsounds-rs"
    cp LICENSE* THIRD_PARTY_NOTICES.md "$app/Contents/Resources/" 2>/dev/null || true

    # The icon: every size iconutil takes up to the 256 px source.
    iconset=$(mktemp -d)/hitsounds-rs.iconset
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
    stage=$(mktemp -d)/hitsounds-rs-${version}
    mkdir -p "$stage"
    cp "$binary" "$stage/"
    cp LICENSE* THIRD_PARTY_NOTICES.md "$stage/" 2>/dev/null || true
    tar -C "$(dirname "$stage")" -czf "dist/hitsounds-rs-${version}-linux-x86_64.tar.gz" \
        "$(basename "$stage")"
    ;;
*)
    echo "make-test-app.sh packs macOS and Linux builds only" >&2
    exit 1
    ;;
esac
ls -l dist
