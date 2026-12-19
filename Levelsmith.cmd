@echo off
rem Opens Levelsmith from the last release build (native\target\release\desktop.exe).
rem Build it first with: cd native ^&^& pwsh -NoProfile -File build.ps1 build --release -p desktop -p control
setlocal
set "APP=%~dp0native\target\release\desktop.exe"
if not exist "%APP%" (
  echo Levelsmith is not built yet: %APP% is missing.
  echo Build it with: cd native ^&^& pwsh -NoProfile -File build.ps1 build --release -p desktop -p control
  pause
  exit /b 1
)
start "" "%APP%"
