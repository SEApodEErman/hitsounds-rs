<#
.SYNOPSIS
    Safe, dry-run-by-default storage cleaner for Cargo caches and sandbox render intermediates.

.DESCRIPTION
    Scans Cargo targets (Cargo 1.100+ `build/<pkg>/<hash>/` + `incremental/`), idle T3
    worktree targets, unused `~/.cargo/registry` crates, and rebuildable `sandbox/`
    render intermediates while enforcing two strict safety rails:
      1. Active-agent guard: skips any file or directory modified within `-SkipRecentHours`
         (default: 2 hours), and skips Cargo targets while `cargo`/`rustc`/`rust-lld` runs.
      2. Master protection: never deletes published/master videos (`renders/*.mp4`,
         `video/*.mp4`, `share/`), `separation/htdemucs_ft_drums.onnx`, `release-v1/song/`,
         or `echo/` core assets.

    Dry run is the default. Pass `-Apply` to perform deletions.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools/cleanup-storage.ps1
    powershell -ExecutionPolicy Bypass -File tools/cleanup-storage.ps1 -Apply
    powershell -ExecutionPolicy Bypass -File tools/cleanup-storage.ps1 -Apply -IncludeRawCapture
#>
param(
    [switch]$Apply,
    [int]$SkipRecentHours = 2,
    [int]$RegistryMinAgeHours = 24,
    [int]$WorktreeIdleDays = 3,
    [switch]$IncludeRawCapture
)

$ErrorActionPreference = "Continue"

$repoRoot = Split-Path -Parent $PSScriptRoot
$sandboxRoot = Join-Path $repoRoot "sandbox"
$now = Get-Date
$recentCutoff = $now.AddHours(-$SkipRecentHours)
$regCutoff = $now.AddHours(-$RegistryMinAgeHours)
$wtCutoff = $now.AddDays(-$WorktreeIdleDays)

$mode = if ($Apply) { "APPLY" } else { "DRY-RUN" }
Write-Host "=== hitsounds-rs storage cleanup ($mode) ==="
Write-Host "Active-agent guard: skipping anything modified after $($recentCutoff.ToString('yyyy-MM-dd HH:mm'))"
Write-Host ""

$script:plannedBytes = [int64]0
$script:skippedRecent = 0

function Measure-Tree($path) {
    $item = Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
    if (-not $item) { return $null }
    if ($item.PSIsContainer) {
        $files = Get-ChildItem -LiteralPath $path -Recurse -File -Force -ErrorAction SilentlyContinue
        $bytes = ($files | Measure-Object Length -Sum).Sum
        if (-not $bytes) { $bytes = 0L }
        $newest = ($files | Sort-Object LastWriteTime -Descending | Select-Object -First 1).LastWriteTime
        if (-not $newest) { $newest = $item.LastWriteTime }
        return [PSCustomObject]@{ Bytes = [int64]$bytes; Newest = $newest; IsDir = $true }
    } else {
        return [PSCustomObject]@{ Bytes = [int64]$item.Length; Newest = $item.LastWriteTime; IsDir = $false }
    }
}

function Remove-Guarded($path, $label) {
    if (-not (Test-Path -LiteralPath $path)) { return }
    $m = Measure-Tree $path
    if (-not $m) { return }
    if ($m.Newest -gt $recentCutoff) {
        $script:skippedRecent++
        Write-Host ("[SKIP-RECENT] {0,-52} (newest: {1})" -f $label, $m.Newest.ToString("yyyy-MM-dd HH:mm"))
        return
    }
    $script:plannedBytes += $m.Bytes
    $tag = if ($Apply) { "[REMOVED]" } else { "[WOULD-RM]" }
    Write-Host ("{0,-11} {1,-52} {2,8:N1} MB" -f $tag, $label, ($m.Bytes / 1MB))
    if ($Apply) {
        Remove-Item -LiteralPath $path -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# 1. Main Cargo target/ (stale incremental + superseded Cargo 1.100+ build hashes)
$cargoRunning = Get-Process -Name "cargo", "rustc", "rust-lld" -ErrorAction SilentlyContinue
if ($cargoRunning) {
    Write-Host "[SKIP-BUSY] Cargo/rustc is running; skipping target/ inspection."
} else {
    $targetDir = Join-Path $repoRoot "target"
    $incRoot = Join-Path $targetDir "debug\incremental"
    if (Test-Path -LiteralPath $incRoot) {
        $incBytes = [int64]0; $incDirs = @()
        Get-ChildItem -LiteralPath $incRoot -Directory -Force | ForEach-Object {
            $m = Measure-Tree $_.FullName
            if ($m -and $m.Newest -lt $recentCutoff) {
                $incBytes += $m.Bytes
                $incDirs += $_.FullName
            }
        }
        if ($incDirs.Count -gt 0) {
            $script:plannedBytes += $incBytes
            $tag = if ($Apply) { "[REMOVED]" } else { "[WOULD-RM]" }
            Write-Host ("{0,-11} {1,-52} {2,8:N1} MB ({3} dirs)" -f $tag, "target/debug/incremental", ($incBytes / 1MB), $incDirs.Count)
            if ($Apply) {
                foreach ($d in $incDirs) { Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue }
            }
        }
    }

    $bldRoot = Join-Path $targetDir "debug\build"
    if (Test-Path -LiteralPath $bldRoot) {
        $bldBytes = [int64]0; $bldDirs = @()
        Get-ChildItem -LiteralPath $bldRoot -Directory -Force | ForEach-Object {
            $hashes = @(Get-ChildItem -LiteralPath $_.FullName -Directory -Force | Where-Object {
                $_.Name -match '^[0-9a-f]{16}$'
            } | ForEach-Object {
                $m = Measure-Tree $_.FullName
                [PSCustomObject]@{ Path = $_.FullName; Bytes = $m.Bytes; Newest = $m.Newest }
            })
            if ($hashes.Count -gt 1) {
                $pkgNewest = ($hashes | Sort-Object Newest -Descending | Select-Object -First 1).Newest
                foreach ($h in $hashes) {
                    if (($pkgNewest - $h.Newest).TotalHours -gt 6 -and $h.Newest -lt $recentCutoff) {
                        $bldBytes += $h.Bytes
                        $bldDirs += $h.Path
                    }
                }
            }
        }
        if ($bldDirs.Count -gt 0) {
            $script:plannedBytes += $bldBytes
            $tag = if ($Apply) { "[REMOVED]" } else { "[WOULD-RM]" }
            Write-Host ("{0,-11} {1,-52} {2,8:N1} MB ({3} stale hashes)" -f $tag, "target/debug/build (superseded hashes)", ($bldBytes / 1MB), $bldDirs.Count)
            if ($Apply) {
                foreach ($d in $bldDirs) { Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue }
            }
        }
    }
}

# 2. Idle T3 worktree target/ folders (never deletes git checkouts or branches)
$wtRoot = Join-Path $env:USERPROFILE ".t3\worktrees\hitsounds-rs"
if (Test-Path -LiteralPath $wtRoot) {
    Get-ChildItem -LiteralPath $wtRoot -Directory -Force | ForEach-Object {
        $wtTarget = Join-Path $_.FullName "target"
        if (Test-Path -LiteralPath $wtTarget) {
            $m = Measure-Tree $wtTarget
            if ($m -and $m.Newest -lt $wtCutoff -and $m.Newest -lt $recentCutoff) {
                Remove-Guarded $wtTarget "worktree/$($_.Name)/target"
            }
        }
    }
}

# 3. Sandbox render chunks, intermediates & duplicate capture build caches
if (Test-Path -LiteralPath $sandboxRoot) {
    Get-ChildItem -LiteralPath $sandboxRoot -Directory -Force | ForEach-Object {
        $proj = $_
        # Never touch protected shared folders
        if ($proj.Name -in @("separation", "brand", "echo", "_capture-build")) { return }

        # Rebuildable render chunks & caches inside any video project
        foreach ($sub in @(
            "work\seq",
            "work\chunks",
            "work\final",
            "work\final-buried",
            "work\bars",
            "work\cuts",
            "work\redo",
            "work\draft",
            "work\audio",
            "work\master.wav",
            "teaser\work",
            "renders\drafts",
            "backups",
            ".hyperframes",
            "hf\.transcode-cache",
            "app-target",
            "app\target\release\build",
            "app\target\debug\build",
            "app\target\debug\incremental"
        )) {
            $p = Join-Path $proj.FullName $sub
            if (Test-Path -LiteralPath $p) {
                Remove-Guarded $p "sandbox/$($proj.Name)/$($sub -replace '\\','/')"
            }
        }

        if ($IncludeRawCapture) {
            foreach ($sub in @("app\takes", "app\ws", "osu\out", "capture\footage", "capture\build", "capture\stills")) {
                $p = Join-Path $proj.FullName $sub
                if (Test-Path -LiteralPath $p) {
                    Remove-Guarded $p "sandbox/$($proj.Name)/$($sub -replace '\\','/')"
                }
            }
        }
    }
}

# 4. Unused ~/.cargo/registry crates (> RegistryMinAgeHours old, not in workspace Cargo.locks)
$locks = @((Join-Path $repoRoot "Cargo.lock"))
$parentRepos = Split-Path -Parent $repoRoot
foreach ($sibling in (Get-ChildItem -LiteralPath $parentRepos -Directory -ErrorAction SilentlyContinue)) {
    $lk = Join-Path $sibling.FullName "Cargo.lock"
    if (Test-Path -LiteralPath $lk) { $locks += $lk }
}
$used = @{}
foreach ($lk in ($locks | Select-Object -Unique)) {
    $text = Get-Content -LiteralPath $lk -Raw -ErrorAction SilentlyContinue
    if (-not $text) { continue }
    foreach ($m in [regex]::Matches($text, '\[\[package\]\]\r?\nname = "([^"]+)"\r?\nversion = "([^"]+)"')) {
        $used["$($m.Groups[1].Value)-$($m.Groups[2].Value)"] = $true
    }
}

$regBytes = [int64]0; $regTargets = @()
Get-ChildItem -LiteralPath (Join-Path $env:USERPROFILE ".cargo\registry\src") -Directory -ErrorAction SilentlyContinue | ForEach-Object {
    Get-ChildItem -LiteralPath $_.FullName -Directory -ErrorAction SilentlyContinue | ForEach-Object {
        if (-not $used.ContainsKey($_.Name)) {
            $m = Measure-Tree $_.FullName
            if ($m -and $m.Newest -lt $regCutoff) {
                $regBytes += $m.Bytes
                $regTargets += $_.FullName
            }
        }
    }
}
Get-ChildItem -LiteralPath (Join-Path $env:USERPROFILE ".cargo\registry\cache") -Directory -ErrorAction SilentlyContinue | ForEach-Object {
    Get-ChildItem -LiteralPath $_.FullName -File -Filter "*.crate" -ErrorAction SilentlyContinue | ForEach-Object {
        if (-not $used.ContainsKey($_.BaseName) -and $_.LastWriteTime -lt $regCutoff) {
            $regBytes += $_.Length
            $regTargets += $_.FullName
        }
    }
}
if ($regTargets.Count -gt 0) {
    $script:plannedBytes += $regBytes
    $tag = if ($Apply) { "[REMOVED]" } else { "[WOULD-RM]" }
    Write-Host ("{0,-11} {1,-52} {2,8:N1} MB ({3} crates)" -f $tag, "~/.cargo/registry (unused >${RegistryMinAgeHours}h)", ($regBytes / 1MB), $regTargets.Count)
    if ($Apply) {
        foreach ($t in $regTargets) { Remove-Item -LiteralPath $t -Recurse -Force -ErrorAction SilentlyContinue }
    }
}

Write-Host ""
if ($Apply) {
    Write-Host ("Freed: {0:N2} GB (skipped {1} recently touched items)" -f ($script:plannedBytes / 1GB), $script:skippedRecent)
} else {
    Write-Host ("Dry-run total reclaimable: {0:N2} GB (skipped {1} recently touched items)" -f ($script:plannedBytes / 1GB), $script:skippedRecent)
    Write-Host "Re-run with -Apply to delete these items."
}
