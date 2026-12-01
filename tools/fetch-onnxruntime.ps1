# Downloads Microsoft's plain CPU build of ONNX Runtime for drum separation (D-72) and
# puts onnxruntime.dll and its licence files in crates/hitsounds-rs/runtime/. The build of
# hitsounds-rs then copies them next to the exe. Run once per checkout, and again
# when the version below changes:
#
#     powershell -ExecutionPolicy Bypass -File tools/fetch-onnxruntime.ps1
#
# The version is pinned, and both the package and the DLL are checked against their
# SHA-256, so every build ships the same DLL. It comes from Microsoft's NuGet package
# Microsoft.ML.OnnxRuntime: the GitHub release this used to fetch went away with the
# microsoft/onnxruntime repository in November 2026. The package's win-x64 DLL,
# LICENSE and ThirdPartyNotices.txt are byte for byte the files of the GitHub
# release's onnxruntime-win-x64-1.31.1.zip (D-74).

$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
$Version = '1.31.1'
$PackageSha256 = '6871ccbc97f3d5bdb4095a1dcec33aa78d56f6ed8de5980ef5fa1d9f2e7c679a'
$DllSha256 = 'cb2fa518b18356617f6f9f460c012501da2819ec7e5c1d80bd8f5de20492db0c'
$Name = "microsoft.ml.onnxruntime.$Version"
$Url = "https://api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntime/$Version/$Name.nupkg"
$Target = Join-Path $PSScriptRoot '..\crates\hitsounds-rs\runtime'

function Assert-Sha256($Path, $Expected) {
    $Actual = (Get-FileHash -Algorithm SHA256 $Path).Hash.ToLowerInvariant()
    if ($Actual -ne $Expected) {
        throw "SHA-256 mismatch for $(Split-Path -Leaf $Path): expected $Expected, got $Actual"
    }
}

$Work = Join-Path ([System.IO.Path]::GetTempPath()) ("hitsounds-rs-ort-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $Work | Out-Null
try {
    # A .nupkg is a zip; Expand-Archive wants the extension.
    $Zip = Join-Path $Work "$Name.zip"
    Write-Host "Downloading ONNX Runtime $Version (CPU) from NuGet..."
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -Uri $Url -OutFile $Zip -UseBasicParsing
    Assert-Sha256 $Zip $PackageSha256
    $Source = Join-Path $Work 'package'
    Expand-Archive -Path $Zip -DestinationPath $Source
    $Dll = Join-Path $Source 'runtimes\win-x64\native\onnxruntime.dll'
    Assert-Sha256 $Dll $DllSha256
    New-Item -ItemType Directory -Force -Path $Target | Out-Null
    Copy-Item $Dll (Join-Path $Target 'onnxruntime.dll')
    Copy-Item (Join-Path $Source 'LICENSE') (Join-Path $Target 'onnxruntime-LICENSE.txt')
    Copy-Item (Join-Path $Source 'ThirdPartyNotices.txt') (Join-Path $Target 'onnxruntime-ThirdPartyNotices.txt')
    Set-Content -Path (Join-Path $Target 'VERSION') -Value $Version -Encoding ascii
    Write-Host "ONNX Runtime $Version is in $((Resolve-Path $Target).Path)"
}
finally {
    if (Test-Path $Work) { Remove-Item -Recurse -Force $Work }
}
