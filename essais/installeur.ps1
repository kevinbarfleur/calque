<#
Suit la personne qui reçoit l'installeur : elle choisit un dossier, ouvre Calque, installe la version suivante
pendant qu'il est ouvert, puis l'enlève. Garde une image de chaque page.

Fait pour la machine de GitHub (.github/workflows/windows.yml) : il prend la souris et le clavier.
#>
param(
    [Parameter(Mandatory)] [string] $Installeur,
    [string] $Sortie = 'sortie'
)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw "Cet essai prend la souris et le clavier : il ne tourne que sur la machine de GitHub." }

New-Item -ItemType Directory -Force $Sortie | Out-Null
$Sortie = (Resolve-Path $Sortie).Path
$Installeur = (Resolve-Path $Installeur).Path
. "$PSScriptRoot\gestes.ps1"

$profil = "$env:LOCALAPPDATA\Calque"
$dossier = "$env:USERPROFILE\Chez Zoé\Mes outils\Calque"
$programme = "$dossier\Calque.exe"
$raccourcis = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Calque.lnk", "$([Environment]::GetFolderPath('Desktop'))\Calque.lnk"
# L'installeur se déplie d'abord : sa fenêtre est celle d'un programme qu'il lance.
function Ouvrir-L-Installeur {
    $script:lance = Start-Process $Installeur -PassThru
    $script:fenetre = Attendre {
        Get-CimInstance Win32_Process -Filter "ParentProcessId = $($script:lance.Id)" | ForEach-Object { [Win]::Fenetres($_.ProcessId) } |
            Where-Object { [Win]::IsWindowVisible($_) -and [Win]::Classe($_) -eq 'TWizardForm' } | Select-Object -First 1
    } 30
    Verifier "l'installeur s'ouvre" ([bool]$script:fenetre)
    if (-not $script:fenetre) { Photo 'rien'; exit 1 }
    [Win]::SetForegroundWindow($script:fenetre) | Out-Null; Start-Sleep 1
}
# Le Calque ouvert, quel que soit celui qui l'a lancé.
function Le-Calque($sauf = 0) { Attendre { Get-Process Calque -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $sauf -and $_.Path -eq $programme -and (LaFenetre $_.Id) } | Select-Object -First 1 } 30 }

# --- Elle choisit un dossier, et l'installe
Dire ("l'installeur pèse {0:0.0} Mo" -f ((Get-Item $Installeur).Length / 1MB))
Ouvrir-L-Installeur; Photo 'dossier'; Noms 'noms-dossier.txt'
Cliquer-A ([Win]::Place($fenetre).G + 200) ((Trouver 'Also put a shortcut on the Desktop').Y - 40)
[System.Windows.Forms.SendKeys]::SendWait('^a'); [System.Windows.Forms.SendKeys]::SendWait($dossier); Start-Sleep 1; Photo 'dossier-choisi'
Cliquer 'Install'
Verifier "il s'installe" ([bool](Trouver 'Finish' '' 60)); Start-Sleep 1; Photo 'fini'; Noms 'noms-fini.txt'
Verifier 'dans le dossier choisi' (Test-Path $programme) $programme
Verifier 'il écrit où il est' ((Get-Content "$profil\programme.txt" -Raw -Encoding UTF8) -ceq $programme)
$suivre = (Get-ItemProperty 'HKCU:\Software\Classes\calque\shell\open\command' -ErrorAction SilentlyContinue).'(default)'
Verifier 'un lien calque:// ouvrira ce programme' ($suivre -eq "`"$programme`" --ouvrir `"%1`"") $suivre
Verifier 'ses deux raccourcis sont là' (@($raccourcis | Where-Object { Test-Path $_ }).Count -eq 2)
$connue = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' | Where-Object DisplayName -eq 'Calque'
Verifier 'Windows la compte parmi ses applications' ((Split-Path -Leaf $Installeur) -eq "Calque-Setup-$($connue.DisplayVersion).exe") "version $($connue.DisplayVersion)"
Cliquer 'Finish'
$calque = Le-Calque
Verifier "Terminer ouvre Calque" ([bool]$calque)
if (-not $calque) { Photo 'sans-calque'; exit 1 }
$fenetre = LaFenetre $calque.Id
Verifier 'sur le message à donner à son agent' ([bool](Trouver 'Copy the message')); Start-Sleep 2; Photo 'calque'

# --- Une nouvelle version arrive pendant qu'il est ouvert
Ouvrir-L-Installeur; Photo 'nouvelle-version'; Noms 'noms-nouvelle.txt'
if (Trouver 'Install' '' 1) { Cliquer 'Install' }
Verifier 'la nouvelle version se pose' ([bool](Trouver 'Finish' '' 60)); Start-Sleep 1; Photo 'nouvelle-finie'
Verifier 'après avoir fermé Calque' ($calque.WaitForExit(2000))
Verifier "sans laisser l'ancien" ((Test-Path $programme) -and -not (Test-Path "$dossier\Calque-avant.exe")) ((Get-ChildItem $dossier).Name -join ', ')
Cliquer 'Finish'
$calque = Le-Calque $calque.Id
Verifier 'et Calque revient' ([bool]$calque)

# --- Un agent l'installe sans fenêtre, toujours par-dessus
$avant = Get-Date
$sans = Start-Process $Installeur '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -PassThru -Wait
Verifier "il s'installe aussi sans fenêtre" ($sans.ExitCode -eq 0 -and (Test-Path $programme) -and $calque.WaitForExit(2000)) ("code {0}, en {1:0.0} s" -f $sans.ExitCode, ((Get-Date) - $avant).TotalSeconds)

# --- Elle l'enlève : ce qu'elle a fait reste
$calque = Start-Process $programme -PassThru
$fenetre = Attendre { LaFenetre $calque.Id } 30; Start-Sleep 2
$garde = @(Get-ChildItem -Recurse -File $profil | Where-Object Name -ne 'programme.txt').Count
$enlever = Start-Process "$dossier\unins000.exe" -PassThru
$fenetre = Attendre { (Get-Process | Where-Object MainWindowTitle -eq 'Remove Calque' | Select-Object -First 1).MainWindowHandle } 20
Start-Sleep 1; Photo 'enlever'
Cliquer 'Yes'; Start-Sleep 4; Photo 'enleve'
$fenetre = Attendre { (Get-Process | Where-Object MainWindowTitle -eq 'Remove Calque' | Select-Object -First 1).MainWindowHandle } 20
Cliquer 'OK'; Start-Sleep 2
Verifier "enlevé, il ne reste rien du programme" (-not (Test-Path $dossier) -and -not (Test-Path "$profil\programme.txt") -and -not ($raccourcis | Where-Object { Test-Path $_ }) -and $calque.HasExited) $(if (Test-Path $dossier) { (Get-ChildItem $dossier).Name -join ', ' })
Verifier "ni du lien" (-not (Test-Path 'HKCU:\Software\Classes\calque'))
Verifier 'et ses réglages sont gardés' (@(Get-ChildItem -Recurse -File $profil).Count -ge $garde) "$garde fichiers"

Dire $(if ($rates) { "$rates essais ratés" } else { 'tout est bon' })
exit [int]($rates -gt 0)
