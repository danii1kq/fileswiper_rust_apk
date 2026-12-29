[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Apk
)

# Static checks of a packaged probe APK: merged manifest, helper classes in dex and the
# Rust JNI entry symbol in libnsh.so. No device or adb is used.
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.IO.Compression.FileSystem

$probe = Split-Path -Parent $PSScriptRoot
$Apk = (Resolve-Path $Apk).Path
if (-not $env:ANDROID_HOME) {
    $env:ANDROID_HOME = if ($env:ANDROID_SDK_ROOT) { $env:ANDROID_SDK_ROOT } else { Join-Path $env:LOCALAPPDATA "Android\Sdk" }
}
$aapt2 = Join-Path $env:ANDROID_HOME "build-tools\35.0.1\aapt2.exe"
if (-not (Test-Path $aapt2)) { throw "aapt2 not found at $aapt2" }
$ndkRoot = Join-Path $env:ANDROID_HOME "ndk"
$llvmNm = Get-ChildItem $ndkRoot -Directory -ErrorAction SilentlyContinue |
    Sort-Object Name -Descending |
    ForEach-Object { Join-Path $_.FullName "toolchains\llvm\prebuilt\windows-x86_64\bin\llvm-nm.exe" } |
    Where-Object { Test-Path $_ } |
    Select-Object -First 1

$verifyDir = Join-Path $probe ".build\verify"
Remove-Item -Recurse -Force $verifyDir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $verifyDir | Out-Null

$failures = New-Object System.Collections.Generic.List[string]
function Check([bool]$Condition, [string]$Message) {
    if ($Condition) {
        Write-Host "PASS: $Message"
    } else {
        Write-Host "FAIL: $Message"
        $failures.Add($Message)
    }
}

$manifest = (& $aapt2 dump xmltree $Apk --file AndroidManifest.xml 2>&1 | Out-String)
if (-not $manifest -or $manifest -match 'ERROR') { throw "aapt2 dump xmltree failed: $manifest" }
Set-Content -Path (Join-Path $verifyDir "AndroidManifest.xmltree.txt") -Value $manifest -Encoding UTF8

$elements = New-Object System.Collections.ArrayList
$current = $null
foreach ($line in ($manifest -split "`r?`n")) {
    if ($line -match '^\s*E: (\S+)') {
        $current = @{ type = $Matches[1]; attrs = @{} }
        [void]$elements.Add($current)
    } elseif ($current -and $line -match '^\s*A: (?:http://schemas\.android\.com/apk/res/android:)?([^\(=]+?)(?:\([^)]*\))?=(.*)$') {
        $key = $Matches[1].Trim()
        $raw = $Matches[2].Trim()
        if ($raw -match '^"([^"]*)"') {
            $value = $Matches[1]
        } elseif ($raw -match '^(true|false|-?\d+|0x[0-9a-fA-F]+)') {
            $value = $Matches[1]
        } else {
            $value = $raw
        }
        $current.attrs[$key] = $value
    }
}
function Find-Element([string]$Type, [string]$NameLike) {
    return $elements | Where-Object {
        $_.type -eq $Type -and $_.attrs.ContainsKey("name") -and $_.attrs["name"] -like $NameLike
    }
}

$pkg = "io.github.danii1kq.fileswiper.probe"
$helper = "io.github.danii1kq.fileswiper.probe.helper"

$manifestEl = $elements | Where-Object { $_.type -eq "manifest" } | Select-Object -First 1
Check ($manifestEl -and $manifestEl.attrs["package"] -eq $pkg) "application id is $pkg"
Check ([bool](Find-Element "package" "io.github.danii1kq.fileswiper.fixtures")) "fixture owner is visible to the probe"

$usesSdk = $elements | Where-Object { $_.type -eq "uses-sdk" } | Select-Object -First 1
Check ($usesSdk -and $usesSdk.attrs["minSdkVersion"] -eq "26") "minSdkVersion is 26"
Check ($usesSdk -and $usesSdk.attrs["targetSdkVersion"] -eq "36") "targetSdkVersion is 36"

$permissions = $elements | Where-Object { $_.type -eq "uses-permission" }
$permNames = @($permissions | ForEach-Object { $_.attrs["name"] })
Check ($permNames -contains "android.permission.READ_MEDIA_IMAGES") "declares READ_MEDIA_IMAGES"
Check ($permNames -contains "android.permission.READ_MEDIA_VISUAL_USER_SELECTED") "declares READ_MEDIA_VISUAL_USER_SELECTED"
$legacy = $permissions | Where-Object { $_.attrs["name"] -eq "android.permission.READ_EXTERNAL_STORAGE" } | Select-Object -First 1
Check ($legacy -and $legacy.attrs["maxSdkVersion"] -eq "32") "READ_EXTERNAL_STORAGE is capped at maxSdkVersion 32"
foreach ($forbidden in @(
        "android.permission.MANAGE_EXTERNAL_STORAGE",
        "android.permission.MANAGE_MEDIA",
        "android.permission.WRITE_EXTERNAL_STORAGE",
        "android.permission.ACCESS_MEDIA_LOCATION")) {
    Check (-not ($permNames -contains $forbidden)) "does not declare $forbidden"
}
Write-Host ("INFO: declared permissions: " + (($permNames | Sort-Object) -join ", "))

$provider = Find-Element "provider" "*ProbeInitProvider"
Check ($provider -and $provider.attrs["name"] -eq "$helper.ProbeInitProvider") "merged manifest has $helper.ProbeInitProvider"
Check ($provider -and $provider.attrs["authorities"] -eq "$pkg.probe-init") "ProbeInitProvider authority is $pkg.probe-init"
Check ($provider -and $provider.attrs["exported"] -eq "false") "ProbeInitProvider is not exported"

$activity = Find-Element "activity" "*TrashRequestActivity"
Check ($activity -and $activity.attrs["name"] -eq "$helper.TrashRequestActivity") "merged manifest has $helper.TrashRequestActivity"
Check ($activity -and $activity.attrs["exported"] -eq "false") "TrashRequestActivity is not exported"

$zip = [IO.Compression.ZipFile]::OpenRead($Apk)
try {
    $dexEntries = @($zip.Entries | Where-Object { $_.FullName -match '^classes\d*\.dex$' })
    Check ($dexEntries.Count -ge 1) "APK contains classes dex"
    $dexDump = Join-Path (Split-Path $aapt2) 'dexdump.exe'
    $classes = @{}
    foreach ($entry in $dexEntries) {
        $file = Join-Path $verifyDir $entry.FullName
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $file, $true)
        & $dexDump $file | ForEach-Object {
            if ($_ -match "Class descriptor\s*:\s*'([^']+)'") {
                $classes[$Matches[1]] = $entry.FullName
            }
        }
        if ($LASTEXITCODE) { throw "Cannot inspect $file" }
    }
    # NSH can package the AAR in classes2.dex. Android API 26 supports multidex.
    Check ($classes.ContainsKey("Lcom/longbridge/nsh/AppActivity;")) "dex defines NSH AppActivity"
    foreach ($cls in @(
            "ProbeInitProvider",
            "ProbeBridge",
            "MediaFixtures",
            "TrashCoordinator",
            "TrashRequestActivity",
            "SafDocuments")) {
        Check ($classes.ContainsKey("L$($helper.Replace('.', '/'))/$cls;")) "dex defines $helper.$cls"
    }

    $libEntries = @($zip.Entries | Where-Object { $_.FullName -match '^lib/([^/]+)/libnsh\.so$' })
    Check ($libEntries.Count -ge 1) "APK contains libnsh.so"
    $symbol = "Java_io_github_danii1kq_fileswiper_probe_helper_ProbeInitProvider_nativeInit"
    foreach ($entry in $libEntries) {
        if ($entry.FullName -notmatch '^lib/([^/]+)/libnsh\.so$') { continue }
        $abi = $Matches[1]
        $soPath = Join-Path $verifyDir ("libnsh-$abi.so")
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $soPath, $true)
        if ($llvmNm) {
            $symbols = (& $llvmNm -D --defined-only $soPath 2>&1 | Out-String)
            Check ($symbols -match [Regex]::Escape($symbol)) "libnsh.so ($abi) exports JNI nativeInit symbol"
        } else {
            $bytes = [IO.File]::ReadAllBytes($soPath)
            Check ([Text.Encoding]::ASCII.GetString($bytes).Contains($symbol)) "libnsh.so ($abi) contains JNI nativeInit symbol"
        }
    }
    Write-Host ("INFO: ABIs: " + (($libEntries | ForEach-Object { $_.FullName -replace '^lib/([^/]+)/.*$', '$1' }) -join ", "))
} finally {
    $zip.Dispose()
}

if ($failures.Count -gt 0) {
    throw ("verify-apk failed: " + ($failures -join "; "))
}
Write-Host "All static APK checks passed for $Apk"
