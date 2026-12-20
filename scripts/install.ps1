<#
.SYNOPSIS
Installs Calque on this computer as an application, or updates it.

.DESCRIPTION
Builds the release (unless -NoBuild), then installs it for the current user, without administrator rights:

  %LOCALAPPDATA%\Programs\Calque\Calque.exe     the application, with its icon (branding/icon.svg)
  %LOCALAPPDATA%\Programs\Calque\appctl.exe     the agents' remote for it; `appctl launch` starts the Calque.exe beside it
  %LOCALAPPDATA%\Programs\Calque\install.json   what is installed: version, commit, when, from where
  %LOCALAPPDATA%\Programs\Calque\uninstall.ps1  removes all of it

It adds Calque to the Start menu (and to the desktop unless -NoDesktopShortcut), to Settings > Apps > Installed apps,
and to Win+R ("calque"). It launches nothing. The shortcuts show the icon of the taskbar's theme (light or dark);
Calque keeps them in step when the theme changes.

Run it again after a change to the application: the new build replaces the installed one. When Calque is open, its
executable cannot be overwritten but can be renamed: the running one is set aside and the new one is used from the
next launch; what was set aside is removed by the next install.

The person's profile (%APPDATA%\calque) is the application's, not the install's: installing and uninstalling never
touch it.

.EXAMPLE
pwsh -NoProfile -File scripts/install.ps1
#>
[CmdletBinding()]
param(
    # Install the release already built in native\target\release instead of building it first.
    [switch]$NoBuild,
    # Do not put a shortcut on the desktop (the Start menu always has one).
    [switch]$NoDesktopShortcut
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$release = Join-Path $repo 'native\target\release'
$dest = Join-Path $env:LOCALAPPDATA 'Programs\Calque'
$startMenu = Join-Path ([Environment]::GetFolderPath('Programs')) 'Calque.lnk'
$desktopLink = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Calque.lnk'
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Calque'
$appPathKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\Calque.exe'

if (-not $NoBuild) {
    Write-Host 'Building the release (native\build.ps1 build --release -p desktop -p control)...'
    & pwsh -NoProfile -File (Join-Path $repo 'native\build.ps1') build --release -p desktop -p control
    if ($LASTEXITCODE -ne 0) { throw "the release build failed (exit $LASTEXITCODE): nothing was installed" }
}

$files = @{ 'calque.exe' = 'Calque.exe'; 'appctl.exe' = 'appctl.exe' }
foreach ($built in $files.Keys) {
    if (-not (Test-Path (Join-Path $release $built))) {
        throw "$built is missing from ${release}: build it (native\build.ps1 build --release -p desktop -p control) or drop -NoBuild"
    }
}

New-Item -ItemType Directory -Force -Path $dest | Out-Null

# What an earlier install set aside, now that it is no longer running.
Get-ChildItem $dest -Filter '*.set-aside-*' -ErrorAction SilentlyContinue | ForEach-Object {
    Remove-Item $_.FullName -Force -ErrorAction SilentlyContinue
}

$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$setAside = @()
foreach ($built in $files.Keys) {
    $target = Join-Path $dest $files[$built]
    if (Test-Path $target) {
        try {
            Remove-Item $target -Force
        } catch {
            # Running: Windows lets a running executable be renamed, not overwritten.
            Rename-Item $target "$($files[$built]).set-aside-$stamp"
            $setAside += $files[$built]
        }
    }
    Copy-Item (Join-Path $release $built) $target
}
Copy-Item (Join-Path $PSScriptRoot 'uninstall.ps1') (Join-Path $dest 'uninstall.ps1') -Force

$exe = Join-Path $dest 'Calque.exe'
$version = (Get-Item $exe).VersionInfo.ProductVersion
$commit = (git -C $repo rev-parse HEAD 2>$null)
$modified = [bool](git -C $repo status --porcelain 2>$null)
[ordered]@{
    name      = 'Calque'
    version   = $version
    commit    = $commit
    modified  = $modified
    installed = (Get-Date -Format 's')
    source    = $repo
    exe       = $exe
    appctl    = (Join-Path $dest 'appctl.exe')
} | ConvertTo-Json | Set-Content -Path (Join-Path $dest 'install.json') -Encoding utf8

# The executable holds two icons: 0 for the light theme (dark sheets), 1 for the dark theme (light sheets). The
# shortcuts start with the taskbar's theme; Calque points them again at each launch and theme change (theme_icon.rs).
$light = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -ErrorAction SilentlyContinue).SystemUsesLightTheme
$iconIndex = if ($light -eq 0) { 1 } else { 0 }

$shell = New-Object -ComObject WScript.Shell
$links = @($startMenu)
if (-not $NoDesktopShortcut) { $links += $desktopLink }
foreach ($path in $links) {
    $link = $shell.CreateShortcut($path)
    $link.TargetPath = $exe
    $link.WorkingDirectory = $dest
    $link.IconLocation = "$exe,$iconIndex"
    $link.Description = 'Calque: the places agents make, to look at, compare and judge'
    $link.Save()
}

$size = [int]((Get-ChildItem $dest -File | Measure-Object Length -Sum).Sum / 1KB)
$pwsh = (Get-Command pwsh).Source
New-Item -Path $uninstallKey -Force | Out-Null
$entries = @{
    DisplayName     = 'Calque'
    DisplayVersion  = $version
    Publisher       = 'Calque (built on this computer)'
    DisplayIcon     = "$exe,$iconIndex"
    InstallLocation = $dest
    UninstallString = "`"$pwsh`" -NoProfile -ExecutionPolicy Bypass -File `"$(Join-Path $dest 'uninstall.ps1')`""
    InstallDate     = (Get-Date -Format 'yyyyMMdd')
}
foreach ($name in $entries.Keys) { Set-ItemProperty -Path $uninstallKey -Name $name -Value $entries[$name] }
Set-ItemProperty -Path $uninstallKey -Name EstimatedSize -Value $size -Type DWord
Set-ItemProperty -Path $uninstallKey -Name NoModify -Value 1 -Type DWord
Set-ItemProperty -Path $uninstallKey -Name NoRepair -Value 1 -Type DWord
New-Item -Path $appPathKey -Force | Out-Null
Set-ItemProperty -Path $appPathKey -Name '(default)' -Value $exe
Set-ItemProperty -Path $appPathKey -Name Path -Value $dest

# Explorer keeps icons in a cache: refresh it, so the shortcuts show the new icon at once.
$refresh = Join-Path $env:SystemRoot 'System32\ie4uinit.exe'
if (Test-Path $refresh) { Start-Process -FilePath $refresh -ArgumentList '-show' -WindowStyle Hidden -Wait }

Write-Host "Calque $version installed in $dest (commit $($commit.Substring(0, 7))$(if ($modified) { ', with uncommitted changes' }))."
Write-Host "Start menu: $startMenu"
if (-not $NoDesktopShortcut) { Write-Host "Desktop: $desktopLink" }
if ($setAside) { Write-Host "Calque was open: the new version starts at its next launch ($($setAside -join ', ') set aside)." }
