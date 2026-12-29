@echo off
setlocal
for %%V in (check build test package run dev) do if /i "%~1"=="%%V" (
  node "%~dp0web\build.mjs"
  if errorlevel 1 exit /b 1
)
if not defined ANDROID_HOME set "ANDROID_HOME=%ANDROID_SDK_ROOT%"
if not defined ANDROID_HOME set "ANDROID_HOME=%LOCALAPPDATA%\Android\Sdk"
if not defined JAVA_HOME for /d %%J in ("%USERPROFILE%\sdk\jdk-21*") do set "JAVA_HOME=%%~fJ"
if defined JAVA_HOME set "PATH=%JAVA_HOME%\bin;%PATH%"
set "PATH=%LOCALAPPDATA%\nsh\bin;%ANDROID_HOME%\platform-tools;%PATH%"
if not defined CARGO_TARGET_DIR set "CARGO_TARGET_DIR=%~dp0target"
nsh.exe %*
exit /b %ERRORLEVEL%
