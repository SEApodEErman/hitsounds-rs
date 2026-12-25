<#
.SYNOPSIS
    Builds the shared QA and deterministic video-capture binary for hitsounds-rs.

.DESCRIPTION
    Compiles hitsounds-rs with `--profile capture --features film-capture` into a single
    shared Cargo target directory (`sandbox/_capture-build/target`) and copies only the
    runnable files (`hitsounds-rs.exe` + `onnxruntime.dll`, ~61 MB) into
    `sandbox/_capture-build/bin/`.

    Why this exists:
    - Avoids cloning the repo or building a separate 1-2 GB `target/` per video or QA run.
    - `[profile.capture]` disables LTO, debug symbols, and incremental caches while keeping
      `opt-level = 2` and `debug-assertions = true`, so ONE binary supports both:
        1. Lightweight QA hooks: `HITSOUNDS_RS_QA_SIZE`, `HITSOUNDS_RS_QA_INPUT`,
           `HITSOUNDS_RS_QA_CAPTURE`
        2. Lockstep 60 fps film capture: `HITSOUNDS_RS_FILM=<tcp_port>`
    - Pass `-TrimTarget` when you finish recording to delete the shared `target/` build
      cache while keeping the ready-to-run binary in `sandbox/_capture-build/bin/`.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools/build-capture.ps1
    powershell -ExecutionPolicy Bypass -File tools/build-capture.ps1 -TrimTarget
#>
param(
    [string]$OutDir = "",
    [string]$TargetDir = "",
    [switch]$TrimTarget
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
if (-not $OutDir) {
    $OutDir = Join-Path $repoRoot "sandbox\_capture-build\bin"
}
if (-not $TargetDir) {
    $TargetDir = Join-Path $repoRoot "sandbox\_capture-build\target"
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null

Write-Host "Building hitsounds-rs (--profile capture --features film-capture)..."
Write-Host "  Shared CARGO_TARGET_DIR: $TargetDir"

$prevTarget = $env:CARGO_TARGET_DIR
$env:CARGO_TARGET_DIR = $TargetDir
try {
    Push-Location $repoRoot
    try {
        & cargo build --profile capture --features film-capture -p hitsounds-rs
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build failed with exit code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
} finally {
    if ($null -eq $prevTarget) {
        Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
    } else {
        $env:CARGO_TARGET_DIR = $prevTarget
    }
}

$profileDir = Join-Path $TargetDir "capture"
$exeSrc = Join-Path $profileDir "hitsounds-rs.exe"
$dllSrc = Join-Path $profileDir "onnxruntime.dll"

if (-not (Test-Path -LiteralPath $exeSrc)) {
    throw "Expected binary not found at $exeSrc"
}

Copy-Item -LiteralPath $exeSrc -Destination (Join-Path $OutDir "hitsounds-rs.exe") -Force
if (Test-Path -LiteralPath $dllSrc) {
    Copy-Item -LiteralPath $dllSrc -Destination (Join-Path $OutDir "onnxruntime.dll") -Force
}

if ($TrimTarget) {
    Write-Host "Trimming shared build cache under $TargetDir..."
    Remove-Item -LiteralPath $TargetDir -Recurse -Force -ErrorAction SilentlyContinue
}

$binSizeMB = [math]::Round(((Get-ChildItem -LiteralPath $OutDir -File | Measure-Object Length -Sum).Sum) / 1MB, 1)
$targetSizeMB = if (Test-Path -LiteralPath $TargetDir) {
    [math]::Round(((Get-ChildItem -LiteralPath $TargetDir -Recurse -File -Force -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum) / 1MB, 1)
} else {
    0
}

Write-Host ""
Write-Host "Capture build ready:"
Write-Host "  Binary:      $(Join-Path $OutDir 'hitsounds-rs.exe') ($binSizeMB MB in bin/)"
Write-Host "  Build cache: $targetSizeMB MB in $TargetDir"
Write-Host ""
Write-Host "Usage tips:"
Write-Host "  - Always isolate user settings with HITSOUNDS_RS_CONFIG_DIR=<sandbox-folder>"
Write-Host "  - QA hooks:     HITSOUNDS_RS_QA_SIZE, HITSOUNDS_RS_QA_INPUT, HITSOUNDS_RS_QA_CAPTURE"
Write-Host "  - Film driver:  HITSOUNDS_RS_FILM=<tcp_port>"
Write-Host "  - Storage care: Re-run with -TrimTarget once finished to keep only the ~$binSizeMB MB binary."
