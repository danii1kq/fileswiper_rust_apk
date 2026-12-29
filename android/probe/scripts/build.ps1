[CmdletBinding()]
param(
    [string]$Abi = "arm64-v8a,x86_64",
    [switch]$SkipHelper,
    [switch]$SkipTests,
    [switch]$SkipPackage,
    [switch]$Online
)

# Builds the debug-only FileSwiper Android phase 0 probe from android/probe.
# It never runs nsh from the repository root and keeps outputs under android/probe/.build.
$ErrorActionPreference = "Stop"
$probe = Split-Path -Parent $PSScriptRoot
$build = Join-Path $probe ".build"
$helper = Join-Path $probe "helper"
$native = Join-Path $probe "native"
$libs = Join-Path $probe "libs"
$aar = Join-Path $libs "probe-helper.aar"

if (-not $env:JAVA_HOME) {
    $jdk = Get-ChildItem (Join-Path $env:USERPROFILE "sdk") -Directory -Filter "jdk-21*" -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if ($jdk) { $env:JAVA_HOME = $jdk.FullName }
}
if (-not $env:JAVA_HOME -or -not (Test-Path (Join-Path $env:JAVA_HOME "bin\javac.exe"))) {
    throw "JAVA_HOME is not set and no local JDK 21 was found under %USERPROFILE%\sdk"
}
if (-not $env:ANDROID_HOME) {
    $env:ANDROID_HOME = if ($env:ANDROID_SDK_ROOT) {
        $env:ANDROID_SDK_ROOT
    } else {
        Join-Path $env:LOCALAPPDATA "Android\Sdk"
    }
}
$androidJar = Join-Path $env:ANDROID_HOME "platforms\android-36\android.jar"
if (-not (Test-Path $androidJar)) { throw "Android SDK platform android-36 not found at $androidJar" }

$nsh = if ($env:NSH_EXE) { $env:NSH_EXE } else { Join-Path $env:LOCALAPPDATA "nsh\bin\nsh.exe" }
if (-not (Test-Path $nsh)) { throw "nsh.exe not found at $nsh (set NSH_EXE to override)" }

$env:PATH = (Join-Path $env:JAVA_HOME "bin") + ";" + $env:PATH
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $build "target" }

New-Item -ItemType Directory -Force -Path $build, $libs | Out-Null

if (-not $SkipHelper) {
    & (Join-Path $PSScriptRoot "fixtures.ps1") -Root $probe -AndroidJar $androidJar
    Write-Host "Building helper AAR..."
    $classes = Join-Path $build "helper-classes"
    $staging = Join-Path $build "helper-aar"
    Remove-Item -Recurse -Force $classes, $staging -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force -Path $classes, $staging | Out-Null
    $sources = Get-ChildItem (Join-Path $helper "java") -Recurse -Filter *.java | ForEach-Object { $_.FullName }
    if (-not $sources) { throw "No helper Java sources found" }
    & (Join-Path $env:JAVA_HOME "bin\javac.exe") --release 11 -Xlint:all -encoding UTF-8 `
        -classpath $androidJar -d $classes @sources
    if ($LASTEXITCODE -ne 0) { throw "javac failed with exit code $LASTEXITCODE" }
    & (Join-Path $env:JAVA_HOME "bin\jar.exe") cfM (Join-Path $staging "classes.jar") -C $classes .
    if ($LASTEXITCODE -ne 0) { throw "jar (classes.jar) failed with exit code $LASTEXITCODE" }
    Copy-Item (Join-Path $helper "AndroidManifest.xml") (Join-Path $staging "AndroidManifest.xml") -Force
    & (Join-Path $env:JAVA_HOME "bin\jar.exe") cfM $aar -C $staging .
    if ($LASTEXITCODE -ne 0) { throw "jar (AAR) failed with exit code $LASTEXITCODE" }
    Write-Host "Helper AAR: $aar"
}

if (-not $SkipTests) {
    Write-Host "Running host Rust unit tests (pure decision/journal logic)..."
    Push-Location $native
    try {
        $cargoArgs = @("test", "--locked")
        if (-not $Online) { $cargoArgs += "--offline" }
        & cargo @cargoArgs
        if ($LASTEXITCODE -ne 0) { throw "cargo test failed with exit code $LASTEXITCODE" }
    } finally {
        Pop-Location
    }
}

if (-not $SkipPackage) {
    if (-not (Test-Path $aar)) { throw "Missing $aar; run without -SkipHelper first" }
    Write-Host "Packaging probe APK with nsh (cwd $probe)..."
    Push-Location $probe
    try {
        $nshArgs = @("package", "App.tsx", "--target", "android", "--abi", $Abi, "--out", ".build/out")
        if (-not $Online) { $nshArgs = @("--offline") + $nshArgs }
        & $nsh @nshArgs
        if ($LASTEXITCODE -ne 0) { throw "nsh package failed with exit code $LASTEXITCODE" }
    } finally {
        Pop-Location
    }
    $apk = Join-Path $build "out\FileSwiperProbe.apk"
    if (Test-Path $apk) {
        Write-Host "APK: $apk"
        & (Join-Path $PSScriptRoot "verify-apk.ps1") -Apk $apk
    } else {
        throw "Missing probe APK: $apk"
    }
}
