# Makes the drums model for hitsounds-rs's drum separation in one go (D-71, D-121).
#
# hitsounds-rs never ships or downloads the Demucs weights, because their licence is
# unclear. This script runs on your computer, downloads the official weights from the
# Hugging Face repo adefossez/HTDemucs-ft and converts them to the ONNX file that
# hitsounds-rs loads. It needs only uv (https://docs.astral.sh/uv/), which brings its
# own Python, and about 2 GB of free disk space while it runs.
#
#     powershell -ExecutionPolicy Bypass -File make-drums-model.ps1
#
# Or right-click the file and choose "Run with PowerShell". It writes
# htdemucs_ft_drums.onnx next to this script, checks it against PyTorch Demucs, and
# removes its Python environment afterwards unless you pass -KeepEnvironment.
# Keep this file ASCII: Windows PowerShell 5.1 reads BOM-less scripts as ANSI.

param(
    [string]$Out,
    [switch]$KeepEnvironment,
    [switch]$NoPause
)

$ErrorActionPreference = 'Stop'
$Here = $PSScriptRoot
if (-not $Out) { $Out = Join-Path $Here 'htdemucs_ft_drums.onnx' }
$Venv = Join-Path $Here '.venv'
$Python = Join-Path $Venv 'Scripts\python.exe'
# The export prints pages of tracer and cache warnings that are harmless here and
# look like failures to someone who doesn't use Python.
$env:PYTHONWARNINGS = 'ignore'
$env:HF_HUB_DISABLE_SYMLINKS_WARNING = '1'

function Step([string]$text) { Write-Host ''; Write-Host "== $text" -ForegroundColor Cyan }

function Finish([int]$code) {
    if (-not $NoPause) {
        Write-Host ''
        Read-Host 'Press Enter to close this window' | Out-Null
    }
    exit $code
}

function Fail([string]$text) {
    Write-Host ''
    Write-Host $text -ForegroundColor Red
    Finish 1
}

function Find-Uv {
    $command = Get-Command uv.exe -ErrorAction SilentlyContinue
    if ($command) { return $command.Source }
    foreach ($candidate in @(
            (Join-Path $env:USERPROFILE '.local\bin\uv.exe'),
            (Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Links\uv.exe'),
            (Join-Path $env:USERPROFILE '.cargo\bin\uv.exe'))) {
        if (Test-Path $candidate) { return $candidate }
    }
    return $null
}

function Run([string]$exe, [string[]]$arguments, [string]$what) {
    & $exe @arguments
    if ($LASTEXITCODE -ne 0) { Fail "$what failed (exit code $LASTEXITCODE). Scroll up for the reason." }
}

Write-Host 'hitsounds-rs: make the drums model' -ForegroundColor Cyan
Write-Host "The model will be written to $Out"

$uv = Find-Uv
if (-not $uv) {
    Write-Host ''
    Write-Host 'uv is not installed. It sets up Python for this script.'
    $winget = Get-Command winget.exe -ErrorAction SilentlyContinue
    if (-not $winget) {
        Fail 'Install uv from https://docs.astral.sh/uv/getting-started/installation/ and run this script again.'
    }
    if ($NoPause) {
        Fail 'Install uv from https://docs.astral.sh/uv/getting-started/installation/ and run this script again.'
    }
    $answer = Read-Host 'Install uv now with winget? [Y/n]'
    if ($answer -and $answer -notmatch '^(y|yes)$') {
        Fail 'Install uv from https://docs.astral.sh/uv/getting-started/installation/ and run this script again.'
    }
    Run $winget.Source @('install', '--id', 'astral-sh.uv', '--exact', '--accept-source-agreements', '--accept-package-agreements') 'Installing uv'
    $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
    $uv = Find-Uv
    if (-not $uv) { Fail 'uv was installed but is not on PATH yet. Close this window and run the script again.' }
}

Step 'Setting up Python 3.12 (uv downloads it if needed)'
$CreatedVenv = $false
if (-not (Test-Path $Python)) {
    $CreatedVenv = -not (Test-Path $Venv)
    Run $uv @('venv', '--python', '3.12', $Venv) 'Creating the Python environment'
}

Step 'Installing PyTorch (CPU) and Demucs, about 1 GB'
# D-133: every package is pinned to a version and checked against its SHA-256, so the
# packages installed are the ones requirements.txt was locked with.
Run $uv @('pip', 'install', '--python', $Python, '--require-hashes', '-r', (Join-Path $Here 'requirements.txt')) 'Installing PyTorch and Demucs'

Step 'Downloading the official weights (80 MB) and exporting the model'
Run $Python @((Join-Path $Here 'export_drums_onnx.py'), '--out', $Out) 'The export'

Step 'Checking the model against PyTorch Demucs'
Run $Python @((Join-Path $Here 'reference.py'), 'verify', '--model', $Out) 'The check'

if (-not $KeepEnvironment -and $CreatedVenv) {
    Step 'Removing the Python environment'
    Remove-Item -Recurse -Force $Venv
    Write-Host 'uv keeps downloaded packages in its cache. Run "uv cache clean" to free that space too.'
}

Write-Host ''
Write-Host "Done. The model is $Out" -ForegroundColor Green
Write-Host 'Back in hitsounds-rs, App settings > Drum separation model offers to use it.'
Finish 0
