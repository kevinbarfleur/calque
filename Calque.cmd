@echo off
rem Opens Calque: the installed application (scripts\install.ps1), else the last release build.
rem Install or update it with: pwsh -NoProfile -File scripts\install.ps1
setlocal
set "APP=%LOCALAPPDATA%\Programs\Calque\Calque.exe"
if not exist "%APP%" set "APP=%~dp0native\target\release\calque.exe"
if not exist "%APP%" (
  echo Calque is not installed yet.
  echo Install it with: pwsh -NoProfile -File "%~dp0scripts\install.ps1"
  pause
  exit /b 1
)
start "" "%APP%"
