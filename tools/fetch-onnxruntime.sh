#!/usr/bin/env bash
# Downloads Microsoft's plain CPU build of ONNX Runtime for drum separation (D-72,
# D-168) and puts libonnxruntime.so or libonnxruntime.dylib and its licence files in
# crates/hitsounds-rs/runtime/. The build of hitsounds-rs then copies them next to the
# binary. Run once per checkout, and again when the version below changes:
#
#     bash tools/fetch-onnxruntime.sh
#
# The version is pinned, and both the package and the extracted library are checked
# against their SHA-256 (D-74). Comes from Microsoft's NuGet package
# Microsoft.ML.OnnxRuntime.
set -euo pipefail

version="1.31.1"
package_sha256="6871ccbc97f3d5bdb4095a1dcec33aa78d56f6ed8de5980ef5fa1d9f2e7c679a"
name="microsoft.ml.onnxruntime.${version}"
url="https://api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntime/${version}/${name}.nupkg"

repo_root=$(cd "$(dirname "$0")/.." && pwd)
target="${repo_root}/crates/hitsounds-rs/runtime"

os=$(uname -s)
arch=$(uname -m)
case "${os}:${arch}" in
Linux:x86_64)
    rid="linux-x64"
    lib_name="libonnxruntime.so"
    lib_sha256="a96f132e5eb5ca04e23a7d2fc1078fb95aa591e8d71d0f237702ece3a1e0f4ea"
    ;;
Linux:aarch64 | Linux:arm64)
    rid="linux-arm64"
    lib_name="libonnxruntime.so"
    lib_sha256="7e17c55d675be73f67a218dbecb55522395f61dafb3da03ebc7ade56a4c2f813"
    ;;
Darwin:arm64 | Darwin:aarch64)
    rid="osx-arm64"
    lib_name="libonnxruntime.dylib"
    lib_sha256="2685dc296147c47b0dbd8e0615547b12fc0c445d158d1f374cbd0705d9626fdc"
    ;;
Darwin:x86_64)
    echo "Microsoft.ML.OnnxRuntime ${version} does not ship a macOS x86_64 (osx-x64) build." >&2
    exit 1
    ;;
*)
    echo "Unsupported platform for fetch-onnxruntime.sh: ${os} ${arch}" >&2
    exit 1
    ;;
esac

sha256_of() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{print tolower($1)}'
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | awk '{print tolower($1)}'
    else
        echo "Need sha256sum or shasum to verify ONNX Runtime downloads." >&2
        exit 1
    fi
}

assert_sha256() {
    local path=$1
    local expected=$2
    local actual
    actual=$(sha256_of "$path")
    if [ "$actual" != "$expected" ]; then
        echo "SHA-256 mismatch for $(basename "$path"): expected $expected, got $actual" >&2
        exit 1
    fi
}

extract_nupkg() {
    local archive=$1
    local dest=$2
    local entry=$3
    if command -v unzip >/dev/null 2>&1; then
        unzip -q -o "$archive" "$entry" LICENSE ThirdPartyNotices.txt -d "$dest"
    elif command -v python3 >/dev/null 2>&1; then
        python3 - "$archive" "$dest" "$entry" <<'PY'
import sys, zipfile
archive, dest, entry = sys.argv[1], sys.argv[2], sys.argv[3]
with zipfile.ZipFile(archive) as zf:
    for name in (entry, "LICENSE", "ThirdPartyNotices.txt"):
        zf.extract(name, dest)
PY
    else
        echo "Need unzip or python3 to unpack ${archive}." >&2
        exit 1
    fi
}

work=$(mktemp -d)
cleanup() {
    rm -rf "$work"
}
trap cleanup EXIT

zip="${work}/${name}.nupkg"
source="${work}/package"
entry="runtimes/${rid}/native/${lib_name}"

echo "Downloading ONNX Runtime ${version} (CPU, ${rid}) from NuGet..."
curl -fsSL -o "$zip" "$url"
assert_sha256 "$zip" "$package_sha256"

extract_nupkg "$zip" "$source" "$entry"
lib="${source}/${entry}"
assert_sha256 "$lib" "$lib_sha256"

mkdir -p "$target"
cp "$lib" "${target}/${lib_name}"
chmod 0755 "${target}/${lib_name}"
cp "${source}/LICENSE" "${target}/onnxruntime-LICENSE.txt"
cp "${source}/ThirdPartyNotices.txt" "${target}/onnxruntime-ThirdPartyNotices.txt"
printf '%s\n' "$version" > "${target}/VERSION"

echo "ONNX Runtime ${version} (${rid}) is in ${target}"
