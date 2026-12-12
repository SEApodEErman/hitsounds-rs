#!/usr/bin/env bash
# Makes the drums model for hitsounds-rs's drum separation in one go (D-71, D-121, D-168).
#
# hitsounds-rs never ships or downloads the Demucs weights, because their licence is
# unclear. This script runs on your computer, downloads the official weights from the
# Hugging Face repo adefossez/HTDemucs-ft and converts them to the ONNX file that
# hitsounds-rs loads. It needs only uv (https://docs.astral.sh/uv/), which brings its
# own Python, and about 2 GB of free disk space while it runs.
#
#     ./make-drums-model.sh
#
# It writes htdemucs_ft_drums.onnx next to this script, checks it against PyTorch
# Demucs, and removes its Python environment afterwards unless you pass
# --keep-environment.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
out="${here}/htdemucs_ft_drums.onnx"
keep_environment=0
no_pause=0

usage() {
    cat <<'EOF'
Usage: ./make-drums-model.sh [--out <path>] [--keep-environment] [--no-pause]
EOF
}

while [ "$#" -gt 0 ]; do
    case "$1" in
    --out)
        # An empty path is as missing as none: `--out ""` and `--out=` are refused too.
        if [ "$#" -lt 2 ] || [ -z "$2" ]; then
            echo "--out requires a path" >&2
            exit 2
        fi
        out=$2
        shift 2
        ;;
    --out=*)
        out=${1#--out=}
        if [ -z "$out" ]; then
            echo "--out requires a path" >&2
            exit 2
        fi
        shift
        ;;
    --keep-environment)
        keep_environment=1
        shift
        ;;
    --no-pause)
        no_pause=1
        shift
        ;;
    -h | --help)
        usage
        exit 0
        ;;
    *)
        echo "Unknown option: $1" >&2
        usage >&2
        exit 2
        ;;
    esac
done

venv="${here}/.venv"
python_bin="${venv}/bin/python"
# The export prints pages of tracer and cache warnings that are harmless here and
# look like failures to someone who doesn't use Python.
export PYTHONWARNINGS=ignore
export HF_HUB_DISABLE_SYMLINKS_WARNING=1

step() {
    printf '\n== %s\n' "$1"
}

finish() {
    local code=$1
    if [ "$no_pause" -eq 0 ] && [ -t 0 ]; then
        printf '\nPress Enter to close...'
        read -r _ || true
    fi
    exit "$code"
}

fail() {
    printf '\n%s\n' "$1" >&2
    finish 1
}

find_uv() {
    if command -v uv >/dev/null 2>&1; then
        command -v uv
        return 0
    fi
    for candidate in \
        "${HOME}/.local/bin/uv" \
        "${HOME}/.cargo/bin/uv" \
        "/opt/homebrew/bin/uv" \
        "/usr/local/bin/uv"
    do
        if [ -x "$candidate" ]; then
            printf '%s\n' "$candidate"
            return 0
        fi
    done
    return 1
}

run_step() {
    local what=$1
    shift
    if ! "$@"; then
        fail "${what} failed. Scroll up for the reason."
    fi
}

os=$(uname -s)
arch=$(uname -m)
case "${os}:${arch}" in
Linux:x86_64)
    req_name="requirements-linux-x86_64.txt"
    ;;
Linux:aarch64 | Linux:arm64)
    req_name="requirements-linux-aarch64.txt"
    ;;
Darwin:arm64 | Darwin:aarch64)
    req_name="requirements-macos-arm64.txt"
    ;;
*)
    fail "Unsupported platform (${os} ${arch}) for hitsounds-rs's pinned drums model export."
    ;;
esac

req="${here}/${req_name}"
if [ ! -f "$req" ]; then
    fail "Missing ${req_name} next to this script. Regenerate the script bundle from App settings."
fi

printf 'hitsounds-rs: make the drums model\n'
printf 'The model will be written to %s\n' "$out"

if ! uv_bin=$(find_uv); then
    printf '\nuv is not installed. It sets up Python for this script.\n'
    if [ "$os" = "Darwin" ]; then
        fail "Install uv from https://docs.astral.sh/uv/getting-started/installation/ (for example: brew install uv, or curl -LsSf https://astral.sh/uv/install.sh | sh) and run this script again."
    else
        fail "Install uv from https://docs.astral.sh/uv/getting-started/installation/ (for example: curl -LsSf https://astral.sh/uv/install.sh | sh) and run this script again."
    fi
fi

step "Setting up Python 3.12 (uv downloads it if needed)"
created_venv=0
if [ ! -x "$python_bin" ]; then
    if [ ! -e "$venv" ]; then
        created_venv=1
    fi
    run_step "Creating the Python environment" "$uv_bin" venv --python 3.12 "$venv"
fi

step "Installing PyTorch (CPU) and Demucs, about 1 GB"
# D-133: every package is pinned to a version and checked against its SHA-256, so the
# packages installed are the ones the locked requirements file specifies.
# --index-strategy unsafe-best-match lets Linux's CPU PyTorch wheel index work alongside
# PyPI while --require-hashes enforces the exact pinned archive hashes.
run_step "Installing PyTorch and Demucs" \
    "$uv_bin" pip install --python "$python_bin" --require-hashes --index-strategy unsafe-best-match -r "$req"

step "Downloading the official weights (80 MB) and exporting the model"
run_step "The export" "$python_bin" "${here}/export_drums_onnx.py" --out "$out"

step "Checking the model against PyTorch Demucs"
run_step "The check" "$python_bin" "${here}/reference.py" verify --model "$out"

if [ "$keep_environment" -eq 0 ] && [ "$created_venv" -eq 1 ]; then
    step "Removing the Python environment"
    rm -rf "$venv"
    printf 'uv keeps downloaded packages in its cache. Run "uv cache clean" to free that space too.\n'
fi

printf '\nDone. The model is %s\n' "$out"
printf 'Back in hitsounds-rs, App settings > Drum separation model offers to use it.\n'
finish 0
