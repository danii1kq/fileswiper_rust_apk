# Run from build.ps1 with its SDK, JDK and output directory.
param([string]$Root, [string]$AndroidJar)
$ErrorActionPreference = "Stop"
$tools = Join-Path $env:ANDROID_HOME 'build-tools\35.0.1'
$work = Join-Path $Root '.build\fixtures'
$source = Join-Path $Root 'fixtures'
$key = Join-Path $env:USERPROFILE '.android\debug.keystore'
if (!(Test-Path $key)) { throw 'Android debug.keystore missing. Build the main debug APK first.' }
New-Item -ItemType Directory -Force -Path "$work\classes" | Out-Null
Push-Location $work
try {
    & javac --release 11 -cp $AndroidJar -d classes "$source\Fixtures.java"
    if ($LASTEXITCODE) { throw 'Fixture compilation failed' }
    & jar cfM owner.jar -C classes .
    if ($LASTEXITCODE) { throw 'Fixture archive failed' }
    & "$tools\d8.bat" --min-api 30 --lib $AndroidJar --output . owner.jar
    if ($LASTEXITCODE) { throw 'Fixture dex failed' }
    & "$tools\aapt2.exe" link -o unsigned.apk -I $AndroidJar --manifest "$source\AndroidManifest.xml"
    if ($LASTEXITCODE) { throw 'Fixture manifest failed' }
    & "$tools\aapt.exe" add unsigned.apk classes.dex
    if ($LASTEXITCODE) { throw 'Fixture packaging failed' }
    & "$tools\zipalign.exe" -f 4 unsigned.apk aligned.apk
    if ($LASTEXITCODE) { throw 'Fixture alignment failed' }
    & "$tools\apksigner.bat" sign --ks $key --ks-pass pass:android --ks-key-alias androiddebugkey --out FileSwiperFixtures.apk aligned.apk
    if ($LASTEXITCODE) { throw 'Fixture debug signing failed' }
    & "$tools\apksigner.bat" verify FileSwiperFixtures.apk
    if ($LASTEXITCODE) { throw 'Fixture signature failed' }
    Write-Host "Fixture owner: $work\FileSwiperFixtures.apk"
} finally {
    Pop-Location
}
