param(
    [switch]$SkipBackend,
    [switch]$SkipDesktop,
    [switch]$SkipInstaller,
    [switch]$AllowStaleArtifacts
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Split-Path -Parent $PSScriptRoot)).Path
$dist = Join-Path $root "dist"
$buildDir = Join-Path $dist "build"
$stage = Join-Path $dist "stage"
$versionFile = Join-Path $root "VERSION"

if (-not (Test-Path -LiteralPath $versionFile -PathType Leaf)) {
    throw "Missing product version file: $versionFile"
}
$productVersion = (Get-Content -LiteralPath $versionFile -Raw).Trim()
if ($productVersion -notmatch '^\d+\.\d+\.\d+\.\d+$') {
    throw "VERSION must contain exactly four numeric components: $productVersion"
}
$vParts = $productVersion.Split('.')
$expectedCargoVersion = "$($vParts[0]).$($vParts[1]).$($vParts[2])+$($vParts[3])"
foreach ($cargoPath in @((Join-Path $root "desktop\Cargo.toml"), (Join-Path $root "backend\Cargo.toml"))) {
    $cargoVersionMatch = Select-String -LiteralPath $cargoPath -Pattern '^\s*version\s*=\s*"([^"]+)"' |
        Select-Object -First 1
    if (-not $cargoVersionMatch) {
        throw "Could not read package version from $cargoPath"
    }
    $cargoVersion = $cargoVersionMatch.Matches[0].Groups[1].Value
    if ($cargoVersion -ne $expectedCargoVersion) {
        throw "VERSION $productVersion expects Cargo version $expectedCargoVersion in $cargoPath, got $cargoVersion"
    }
}

function Get-ShortGitSha {
    try {
        $sha = (& git -C $root rev-parse --short=12 HEAD 2>$null | Out-String).Trim()
        if ($LASTEXITCODE -eq 0 -and $sha) {
            return $sha
        }
    } catch {
    }
    return $null
}

function Get-NewestSourceTime {
    param([string]$Name, [string[]]$Paths)
    $files = foreach ($path in $Paths) {
        $full = Join-Path $root $path
        if (Test-Path -LiteralPath $full -PathType Container) {
            Get-ChildItem -LiteralPath $full -File -Recurse
        } elseif (Test-Path -LiteralPath $full -PathType Leaf) {
            Get-Item -LiteralPath $full
        }
    }
    $newest = $files | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1
    if (-not $newest) {
        throw "No source files found for $Name"
    }
    return $newest.LastWriteTimeUtc
}

function Assert-ArtifactFresh {
    param(
        [string]$Name,
        [datetime]$SourceTime,
        [string]$Artifact
    )
    if (-not (Test-Path -LiteralPath $Artifact -PathType Leaf)) {
        throw "Missing $Name release binary: $Artifact"
    }
    $artifactTime = (Get-Item -LiteralPath $Artifact).LastWriteTimeUtc
    if ($SourceTime -gt $artifactTime.AddSeconds(2)) {
        throw "$Name source is newer than its release binary. Refusing stale artifact. Source=$SourceTime Binary=$artifactTime"
    }
}

function Get-Sha256 {
    param([string]$Path)
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-RelativePath {
    param([string]$Base, [string]$Path)
    $baseFull = [System.IO.Path]::GetFullPath($Base).TrimEnd('\', '/')
    $pathFull = [System.IO.Path]::GetFullPath($Path)
    $prefix = $baseFull + [System.IO.Path]::DirectorySeparatorChar
    if (-not $pathFull.StartsWith($prefix, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "Path is outside expected root: $pathFull"
    }
    return $pathFull.Substring($prefix.Length)
}

function Copy-VerifiedFile {
    param([string]$Source, [string]$Destination)
    $parent = Split-Path -Parent $Destination
    if (-not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Force -Path $parent | Out-Null
    }
    Copy-Item -LiteralPath $Source -Destination $Destination -Force
    $sourceHash = Get-Sha256 $Source
    $destinationHash = Get-Sha256 $Destination
    if ($sourceHash -ne $destinationHash) {
        throw "Hash mismatch after copy: $Source -> $Destination"
    }
    [pscustomobject]@{
        Source = $Source
        Destination = $Destination
        Sha256 = $sourceHash
    }
}

if (($SkipBackend -or $SkipDesktop) -and -not $AllowStaleArtifacts) {
    throw "-SkipBackend/-SkipDesktop require explicit -AllowStaleArtifacts. Both binaries are rebuilt by default."
}

$shortSha = Get-ShortGitSha
$timestamp = Get-Date -Format "yyyyMMdd-HHmmss"
$packageTag = if ($shortSha) { "$shortSha-$timestamp" } else { $timestamp }
$buildId = $packageTag
$env:BAIDUPCS_BUILD_ID = $buildId

$backendSources = @(
    "VERSION",
    "backend/src",
    "backend/Cargo.toml",
    "backend/Cargo.lock",
    "backend/build.rs"
)
$desktopSources = @(
    "VERSION",
    "desktop/src",
    "desktop/Cargo.toml",
    "desktop/Cargo.lock",
    "desktop/build.rs",
    "desktop/assets/icon.ico",
    "desktop/assets/icon.png"
)
$backendSourceTime = Get-NewestSourceTime "backend" $backendSources
$desktopSourceTime = Get-NewestSourceTime "desktop" $desktopSources

$vcvarsCandidates = @(
    "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat"
)
$vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
if (Test-Path -LiteralPath $vswhere) {
    $vsInstall = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if ($vsInstall) {
        $vcvarsCandidates += Join-Path $vsInstall "VC\Auxiliary\Build\vcvars64.bat"
    }
}
$vcvars = $vcvarsCandidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $vcvars) {
    throw "vcvars64.bat not found. Install Visual Studio 2022 with the MSVC x64 toolchain."
}

function Invoke-VcCargo {
    param([string]$Directory, [string]$Arguments)
    $command = "call `"$vcvars`" >nul 2>nul && cd /d `"$Directory`" && cargo $Arguments"
    & cmd.exe /c $command
    if ($LASTEXITCODE -ne 0) {
        throw "cargo $Arguments failed in $Directory"
    }
}

Write-Host "Build ID: $buildId" -ForegroundColor Cyan
Write-Host "Product version: $productVersion" -ForegroundColor Cyan
Write-Host "Backend newest source: $backendSourceTime" -ForegroundColor DarkGray
Write-Host "Desktop newest source: $desktopSourceTime" -ForegroundColor DarkGray

$backendBuiltAt = $null
$desktopBuiltAt = $null
if (-not $SkipBackend) {
    Write-Host "Building backend sidecar (release, forced invocation)..." -ForegroundColor Cyan
    Invoke-VcCargo (Join-Path $root "backend") "build --release"
    $backendBuiltAt = Get-Date
}
if (-not $SkipDesktop) {
    Write-Host "Building desktop client (release, forced invocation)..." -ForegroundColor Cyan
    Invoke-VcCargo (Join-Path $root "desktop") "build --release --bin BaiduPCS-WinUI"
    $desktopBuiltAt = Get-Date
}

$backendExe = Join-Path $root "backend\target\release\baidu-netdisk-rust.exe"
$desktopExe = Join-Path $root "desktop\target\release\BaiduPCS-WinUI.exe"
Assert-ArtifactFresh "backend" $backendSourceTime $backendExe
Assert-ArtifactFresh "desktop" $desktopSourceTime $desktopExe

if (Test-Path -LiteralPath $stage) {
    $resolvedStage = (Resolve-Path -LiteralPath $stage).Path
    if (-not $resolvedStage.StartsWith($root + [IO.Path]::DirectorySeparatorChar)) {
        throw "Refusing to delete unexpected stage path: $resolvedStage"
    }
    [System.IO.Directory]::Delete($resolvedStage, $true)
}
New-Item -ItemType Directory -Force -Path $stage, $buildDir | Out-Null

$verified = @()
$verified += Copy-VerifiedFile $backendExe (Join-Path $stage "baidu-netdisk-rust.exe")
$verified += Copy-VerifiedFile $desktopExe (Join-Path $stage "BaiduPCS-WinUI.exe")
$verified += Copy-VerifiedFile (Join-Path $root "desktop\assets\icon.ico") (Join-Path $stage "icon.ico")
$verified += Copy-VerifiedFile $versionFile (Join-Path $stage "VERSION")
$verified += Copy-VerifiedFile (Join-Path $root "LICENSE") (Join-Path $stage "LICENSE")
$verified += Copy-VerifiedFile (Join-Path $root "THIRD-PARTY-NOTICES.txt") (Join-Path $stage "THIRD-PARTY-NOTICES.txt")

$desktopRelease = Join-Path $root "desktop\target\release"
$skipNames = @(
    "build", "deps", "incremental", ".fingerprint", "examples", "fixture_backend.exe",
    "BaiduPCS-WinUI.exe", "BaiduPCS-WinUI.pdb", "baidupcs-winui.pdb",
    "BaiduPCS.exe", "BaiduPCS.pdb", "baidupcs-desktop.pdb", "baidu-netdisk-rust.exe"
)
$runtimeFiles = Get-ChildItem -LiteralPath $desktopRelease -File -Recurse |
    Where-Object {
        $relative = Get-RelativePath $desktopRelease $_.FullName
        $top = $relative.Split([IO.Path]::DirectorySeparatorChar)[0]
        $skipNames -notcontains $top -and
        -not $top.StartsWith(".") -and
        $_.Extension -notin @(".d", ".pdb")
    }
foreach ($file in $runtimeFiles) {
    $relative = Get-RelativePath $desktopRelease $file.FullName
    $verified += Copy-VerifiedFile $file.FullName (Join-Path $stage $relative)
}

$buildInfo = [ordered]@{
    build_id = $buildId
    product_version = $productVersion
    git_sha = $shortSha
    package_tag = $packageTag
    backend_source_time_utc = $backendSourceTime.ToString("o")
    desktop_source_time_utc = $desktopSourceTime.ToString("o")
    backend_build_time_utc = if ($backendBuiltAt) { $backendBuiltAt.ToUniversalTime().ToString("o") } else { "skipped" }
    desktop_build_time_utc = if ($desktopBuiltAt) { $desktopBuiltAt.ToUniversalTime().ToString("o") } else { "skipped" }
    backend_sha256 = Get-Sha256 $backendExe
    desktop_sha256 = Get-Sha256 $desktopExe
}
$buildInfoPath = Join-Path $stage "build-info.json"
$buildInfo | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $buildInfoPath -Encoding utf8

$dumpDir = Join-Path $buildDir "dumpbin"
New-Item -ItemType Directory -Force -Path $dumpDir | Out-Null
foreach ($exe in @("BaiduPCS-WinUI.exe", "baidu-netdisk-rust.exe")) {
    $path = Join-Path $stage $exe
    $out = & cmd.exe /c "call `"$vcvars`" >nul 2>nul && dumpbin /dependents `"$path`""
    $text = ($out | Out-String)
    if ($text -notmatch "Image has the following dependencies") {
        throw "dumpbin failed for $exe"
    }
    Set-Content -LiteralPath (Join-Path $dumpDir "dumpbin-$exe.txt") -Value $text
}

$vcRuntime = @("MSVCP140.dll", "VCRUNTIME140.dll", "VCRUNTIME140_1.dll")
$needed = $false
foreach ($file in $vcRuntime) {
    $found = Select-String -LiteralPath (Join-Path $dumpDir "dumpbin-BaiduPCS-WinUI.exe.txt") -Pattern ([regex]::Escape($file)) -Quiet
    if (-not $found) {
        $found = Select-String -LiteralPath (Join-Path $dumpDir "dumpbin-baidu-netdisk-rust.exe.txt") -Pattern ([regex]::Escape($file)) -Quiet
    }
    if ($found) { $needed = $true }
}
if ($needed) {
    $vcRoot = Split-Path -Parent (Split-Path -Parent (Split-Path -Parent $vcvars))
    $redistRoot = Join-Path $vcRoot "Redist\MSVC"
    $crt = Get-ChildItem -LiteralPath $redistRoot -Directory |
        Where-Object { $_.Name -match '^\d+\.' } |
        Sort-Object Name -Descending |
        ForEach-Object {
            $x64Dir = Join-Path $_.FullName "x64"
            if (Test-Path -LiteralPath $x64Dir -PathType Container) {
                Get-ChildItem -LiteralPath $x64Dir -Directory -Filter "Microsoft.VC*.CRT" |
                    Sort-Object Name -Descending |
                    Select-Object -ExpandProperty FullName
            }
        } |
        Select-Object -First 1
    if (-not $crt) {
        throw "VC runtime is required but not found under $redistRoot"
    }
    Write-Host "Bundling app-local VC runtime from $crt" -ForegroundColor Yellow
    Get-ChildItem -LiteralPath $crt -Filter "*.dll" | ForEach-Object {
        $verified += Copy-VerifiedFile $_.FullName (Join-Path $stage $_.Name)
    }
}

$manifest = $verified | Sort-Object Destination | ForEach-Object {
    "{0}  {1}" -f $_.Sha256, ((Get-RelativePath $stage $_.Destination) -replace '\\', '/')
}
$manifestPath = Join-Path $buildDir "stage-sha256.txt"
$manifest | Set-Content -LiteralPath $manifestPath -Encoding utf8

$installer = $null
if (-not $SkipInstaller) {
    $isccCandidates = @(
        $env:ISCC_PATH,
        (Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe"),
        (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"),
        (Join-Path ${env:ProgramFiles} "Inno Setup 6\ISCC.exe")
    ) | Where-Object { $_ -and (Test-Path -LiteralPath $_) }
    $iscc = $isccCandidates | Select-Object -First 1
    if (-not $iscc) {
        throw "Inno Setup 6 not found. Install it or set ISCC_PATH."
    }
    Write-Host "Building installer with $iscc" -ForegroundColor Cyan
    & $iscc "/DProductVersion=$productVersion" "/DBuildTag=$packageTag" (Join-Path $root "installer\BaiduPCS-WinUI.iss")
    if ($LASTEXITCODE -ne 0) {
        throw "Inno Setup failed"
    }
    $installer = Join-Path $dist "BaiduPCS-WinUI-x64-Setup.exe"
    if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) {
        throw "Expected installer was not produced: $installer"
    }
}

$log = [ordered]@{
    build_id = $buildId
    product_version = $productVersion
    package_tag = $packageTag
    git_sha = $shortSha
    backend_newest_source_utc = $backendSourceTime.ToString("o")
    desktop_newest_source_utc = $desktopSourceTime.ToString("o")
    backend_release_utc = (Get-Item -LiteralPath $backendExe).LastWriteTimeUtc.ToString("o")
    desktop_release_utc = (Get-Item -LiteralPath $desktopExe).LastWriteTimeUtc.ToString("o")
    backend_sha256 = Get-Sha256 $backendExe
    desktop_sha256 = Get-Sha256 $desktopExe
    stage_backend_sha256 = Get-Sha256 (Join-Path $stage "baidu-netdisk-rust.exe")
    stage_desktop_sha256 = Get-Sha256 (Join-Path $stage "BaiduPCS-WinUI.exe")
    installer = if ($installer) { $installer } else { $null }
    installer_sha256 = if ($installer) { Get-Sha256 $installer } else { $null }
}
$logPath = Join-Path $buildDir "build-info.txt"
$log.GetEnumerator() | ForEach-Object { "{0}={1}" -f $_.Key, $_.Value } |
    Set-Content -LiteralPath $logPath -Encoding utf8

Write-Host "Staging complete and hash-verified: $stage" -ForegroundColor Green
Write-Host "Backend SHA256: $($log.backend_sha256)"
Write-Host "Desktop SHA256: $($log.desktop_sha256)"
if ($installer) {
    Write-Host "Installer: $installer" -ForegroundColor Green
    Write-Host "Installer SHA256: $($log.installer_sha256)"
}
Write-Host "Build log: $logPath"
