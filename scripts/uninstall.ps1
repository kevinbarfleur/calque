<#
.SYNOPSIS
Removes Calque from this computer: its folder, shortcuts and registry entries.

.DESCRIPTION
scripts/install.ps1 copies this file into the install folder; Settings > Apps > Installed apps runs it from there.
The person's profile (%APPDATA%\calque) and the game's data are kept. Refuses while Calque is open.
#>
$ErrorActionPreference = 'Stop'
$dest = Join-Path $env:LOCALAPPDATA 'Programs\Calque'
$exe = Join-Path $dest 'Calque.exe'

$running = Get-Process -ErrorAction SilentlyContinue | Where-Object {
    $_.Path -and $_.Path.StartsWith($dest, [StringComparison]::OrdinalIgnoreCase)
}
if ($running) {
    Write-Host "Calque is open (process $($running.Id -join ', ')): close it, then uninstall again."
    exit 1
}

foreach ($link in @(
        (Join-Path ([Environment]::GetFolderPath('Programs')) 'Calque.lnk'),
        (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Calque.lnk'))) {
    if (Test-Path $link) {
        $target = (New-Object -ComObject WScript.Shell).CreateShortcut($link).TargetPath
        if ($target -ieq $exe) { Remove-Item $link -Force }
    }
}
Remove-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Calque' -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\Calque.exe' -Recurse -Force -ErrorAction SilentlyContinue
# This script runs from the folder it removes: the files go, the folder itself once the script has ended.
Get-ChildItem $dest -File | Where-Object { $_.Name -ne 'uninstall.ps1' } | Remove-Item -Force
Start-Process -WindowStyle Hidden -FilePath (Get-Command pwsh).Source -ArgumentList @(
    '-NoProfile', '-Command', "Start-Sleep 2; Remove-Item -LiteralPath '$dest' -Recurse -Force")
Write-Host "Calque is uninstalled. Its profile, $env:APPDATA\calque, is kept."
