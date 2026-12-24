<#
Essaie Calque sur un vrai Windows : ouvre chaque vue, lance un niveau, donne un avis, et garde une image de
chaque étape. Fait pour la machine de GitHub (.github/workflows/windows.yml).

Ne jamais le lancer sur l'ordinateur de Kévin : il prend la souris et le clavier.
#>
param(
    [Parameter(Mandatory)] [string] $Programme,
    [Parameter(Mandatory)] [string] $Godot,
    [string] $Sortie = 'sortie'
)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw "Cet essai prend la souris et le clavier : il ne tourne que sur la machine de GitHub." }

New-Item -ItemType Directory -Force $Sortie | Out-Null
$Sortie = (Resolve-Path $Sortie).Path
$Programme = (Resolve-Path $Programme).Path
$env:GODOT = (Resolve-Path $Godot).Path
$env:CALQUE_PROFIL = Join-Path $Sortie 'profil'
$livrables = Join-Path $Sortie 'livrables'
Copy-Item -Recurse "$PSScriptRoot\livrables" $livrables
Copy-Item -Recurse "$PSScriptRoot\niveau" "$livrables\cabane\2026-12-21-0900-levels\niveau"

Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class Win {
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint quoi);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
    [DllImport("user32.dll")] public static extern void keybd_event(byte t, byte s, uint f, IntPtr e);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Cadre c);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder t, int n);
    delegate bool Chaque(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(Chaque f, IntPtr l);
    [StructLayout(LayoutKind.Sequential)] public struct Cadre { public int G, H, D, B; }
    public static Cadre Place(IntPtr h) { Cadre c; GetWindowRect(h, out c); return c; }
    public static string Classe(IntPtr h) { var t = new StringBuilder(256); GetClassName(h, t, 256); return t.ToString(); }
    public static IntPtr[] Fenetres(int pid) {
        var l = new List<IntPtr>();
        EnumWindows((h, _) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid) l.Add(h); return true; }, IntPtr.Zero);
        return l.ToArray();
    }
}
'@
[Win]::SetProcessDPIAware() | Out-Null

$rates = 0
$bilan = Join-Path $Sortie 'bilan.txt'
function Dire($texte) { $texte | Tee-Object -Append $bilan }
function Verifier($quoi, $vrai, $detail = '') {
    if ($vrai) { Dire "OK    $quoi $detail" } else { $script:rates++; Dire "RATE  $quoi $detail" }
}
function Attendre([scriptblock] $quoi, $secondes = 10) {
    $fin = (Get-Date).AddSeconds($secondes)
    do { $r = & $quoi; if ($r) { return $r }; Start-Sleep -Milliseconds 100 } while ((Get-Date) -lt $fin)
    return $null
}
$photos = 0
function Photo($nom) {
    $script:photos++
    $e = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = New-Object System.Drawing.Bitmap $e.Width, $e.Height
    $g = [System.Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen($e.Location, [System.Drawing.Point]::Empty, $e.Size)
    $b.Save((Join-Path $Sortie ('{0:00}-{1}.png' -f $script:photos, $nom)))
    $g.Dispose(); $b.Dispose()
}
function Cliquer-A($x, $y) {
    [Win]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 80
    [Win]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40
    [Win]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 350
}
function Molette($crans) { foreach ($i in 1..[Math]::Abs($crans)) { [Win]::mouse_event(0x800, 0, 0, 120 * [Math]::Sign($crans), [IntPtr]::Zero); Start-Sleep -Milliseconds 60 } }
function Touches([byte[]] $t) {
    foreach ($k in $t) { [Win]::keybd_event($k, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 20 }
    [array]::Reverse($t)
    foreach ($k in $t) { [Win]::keybd_event($k, 0, 2, [IntPtr]::Zero); Start-Sleep -Milliseconds 20 }
    Start-Sleep -Milliseconds 300
}
# Trouve une chose de la fenêtre par son nom, comme le ferait un lecteur d'écran.
function Trouver($nom, $secondes = 5) {
    Attendre {
        $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $nom
        $racine = [System.Windows.Automation.AutomationElement]::FromHandle($script:fenetre)
        $tous = $racine.FindAll([System.Windows.Automation.TreeScope]::Descendants, $c)
        $tous | Where-Object { -not $_.Current.BoundingRectangle.IsEmpty -and $_.Current.BoundingRectangle.Width -gt 0 } | Select-Object -First 1
    } $secondes
}
function Cliquer($nom) {
    $e = Trouver $nom
    if (-not $e) { Verifier "trouver « $nom »" $false; return }
    $r = $e.Current.BoundingRectangle
    Cliquer-A ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2))
}

try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { Dire "résolution inchangée : $_" }
Start-Sleep 2
$ecran = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
Dire "écran : $($ecran.Width) x $($ecran.Height)"

# --- L'ouverture
$avant = Get-Date
$calque = Start-Process $Programme -ArgumentList '--livrables', "`"$livrables`"", '--sujet', 'cabane', '--vue', 'carte', '--muet' -PassThru
$fenetre = Attendre { [Win]::Fenetres($calque.Id) | Where-Object { [Win]::IsWindowVisible($_) -and [Win]::Place($_).D - [Win]::Place($_).G -gt 400 } | Select-Object -First 1 } 30
Verifier "la fenêtre s'ouvre" ([bool]$fenetre) ("en {0:0.0} s" -f ((Get-Date) - $avant).TotalSeconds)
if (-not $fenetre) { Photo 'rien'; Get-Content "$env:CALQUE_PROFIL\journal.txt" -ErrorAction SilentlyContinue | Out-Host; exit 1 }
[Win]::SetForegroundWindow($fenetre) | Out-Null
Start-Sleep 3
Photo 'carte'
$noms = [System.Windows.Automation.AutomationElement]::FromHandle($fenetre).FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { "$($_.Current.ControlType.ProgrammaticName) | $($_.Current.Name)" }
$noms | Set-Content (Join-Path $Sortie 'noms.txt')

# --- La carte : un lieu, le zoom, la légende
$place = [Win]::Place($fenetre)
$centre = @([int](($place.G + $place.D) / 2 - 40), [int](($place.H + $place.B) / 2))
[Win]::SetCursorPos($centre[0], $centre[1]) | Out-Null
Molette 4; Start-Sleep 1; Photo 'zoom'

# --- Les autres vues, au clavier puis à la souris
Touches 0x11, 0x33; Start-Sleep 1; Photo 'dessins'
Cliquer 'Fiche'; Start-Sleep 1; Photo 'fiche'

# --- Le niveau
Cliquer 'Jouer'; Start-Sleep 1; Photo 'avant-de-jouer'
$boutons = $null
$e = Attendre {
    $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), 'Jouer'
    $t = [System.Windows.Automation.AutomationElement]::FromHandle($script:fenetre).FindAll([System.Windows.Automation.TreeScope]::Descendants, $c)
    $t | Sort-Object { -$_.Current.BoundingRectangle.Y } | Select-Object -First 1
} 5
if ($e) { $r = $e.Current.BoundingRectangle; Cliquer-A ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2)) }
$jeu = Attendre { Get-CimInstance Win32_Process -Filter "ParentProcessId = $($calque.Id)" | Where-Object Name -like 'Godot*' | Select-Object -First 1 } 15
Verifier 'le niveau se lance' ([bool]$jeu) $(if ($jeu) { $jeu.CommandLine })
if ($jeu) {
    $vue = Attendre { [Win]::Fenetres($jeu.ProcessId) | Where-Object { [Win]::Classe($_) -eq 'Engine' -and [Win]::IsWindowVisible($_) } | Select-Object -First 1 } 60
    Verifier 'le niveau a sa fenêtre' ([bool]$vue) ("en {0:0.0} s" -f ((Get-Date) - $avant).TotalSeconds)
    Start-Sleep 8
    Photo 'niveau'
    $n = [Win]::Place($vue); $c = [Win]::Place($fenetre)
    Verifier 'le niveau appartient à Calque' ([Win]::GetWindow($vue, 4) -eq $fenetre)
    Verifier 'le niveau tient dans la fenêtre' ($n.G -ge $c.G -and $n.D -le $c.D -and $n.H -ge $c.H -and $n.B -le $c.B -and ($n.D - $n.G) -gt 600) "niveau $($n.G),$($n.H) $($n.D),$($n.B) dans $($c.G),$($c.H) $($c.D),$($c.B)"
    # Le clavier va au niveau quand on clique dedans, et revient avec Maj + Échap.
    Cliquer-A ([int](($n.G + $n.D) / 2)) ([int](($n.H + $n.B) / 2))
    Verifier 'un clic donne le clavier au niveau' ([Win]::GetForegroundWindow() -eq $vue)
    Touches 0x5A; Touches 0x51; Start-Sleep 1
    Photo 'on-joue'
    Touches 0x10, 0x1B; Start-Sleep 1
    Verifier 'Maj + Échap rend le clavier à Calque' ([Win]::GetForegroundWindow() -eq $fenetre)
    # Déplacer la fenêtre emmène le niveau.
    $x = $c.G + 400; $y = $c.H + 20
    [Win]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 100
    [Win]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero)
    foreach ($i in 1..10) { [Win]::SetCursorPos($x + 6 * $i, $y + 4 * $i) | Out-Null; Start-Sleep -Milliseconds 40 }
    [Win]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 1
    $n2 = [Win]::Place($vue); $c2 = [Win]::Place($fenetre)
    Verifier 'le niveau suit la fenêtre' (($c2.G -ne $c.G) -and [Math]::Abs(($n2.G - $c2.G) - ($n.G - $c.G)) -le 1 -and [Math]::Abs(($n2.H - $c2.H) - ($n.H - $c.H)) -le 1) "fenêtre bougée de $($c2.G - $c.G),$($c2.H - $c.H), niveau de $($n2.G - $n.G),$($n2.H - $n.H)"
    Photo 'deplace'
    # Passer à la carte cache le niveau, revenir le remontre, sans le relancer.
    Cliquer 'Carte'; Start-Sleep 1; Photo 'carte-pendant-le-niveau'
    Verifier 'la carte cache le niveau' (-not [Win]::IsWindowVisible($vue))
    Cliquer 'Jouer'; Start-Sleep 1; Photo 'retour-au-niveau'
    Verifier 'revenir remontre le même niveau' ([Win]::IsWindowVisible($vue))
    # Une photo du niveau, jointe à l'avis.
    Cliquer 'Photo pour ton avis'; Start-Sleep 1; Photo 'photo-jointe'
}

# --- L'avis
Cliquer 'Ton avis'
[System.Windows.Forms.SendKeys]::SendWait('Les colonnes sont trop hautes.')
Start-Sleep 1; Photo 'avis-ecrit'
Cliquer 'Envoyer à Levels'; Start-Sleep 1; Photo 'avis-envoye'
$retour = Get-ChildItem "$livrables\cabane\retours\*\retour.json" -ErrorAction SilentlyContinue | Select-Object -First 1
Verifier "l'avis est enregistré" ([bool]$retour)
if ($retour) {
    $json = Get-Content $retour.FullName -Raw -Encoding UTF8 | ConvertFrom-Json
    Dire (Get-Content $retour.FullName -Raw -Encoding UTF8)
    Verifier "l'avis dit ce qui a été écrit" ($json.texte -eq 'Les colonnes sont trop hautes.')
    Verifier "l'avis a sa photo" ($json.photos.Count -eq 1 -and (Get-Item (Join-Path $retour.DirectoryName $json.photos[0])).Length -gt 10000)
    Copy-Item (Join-Path $retour.DirectoryName '*.png') $Sortie
}
$colle = [System.Windows.Forms.Clipboard]::GetText()
Verifier 'le message est prêt à coller' ($colle -like 'Les colonnes sont trop hautes.*Depuis Calque*') "`n$colle"

# --- L'arrêt : le niveau ne survit pas à Calque
if ($jeu) {
    $calque.CloseMainWindow() | Out-Null
    Verifier 'Calque se ferme' ($calque.WaitForExit(8000))
    Start-Sleep 1
    Verifier 'le niveau se ferme avec lui' (-not (Get-Process -Id $jeu.ProcessId -ErrorAction SilentlyContinue))
}
if (-not $calque.HasExited) { $calque.Kill() }
Verifier 'Calque retient sa fenêtre' (Test-Path "$env:CALQUE_PROFIL\reglages.json")
Copy-Item "$env:CALQUE_PROFIL\*" $Sortie -ErrorAction SilentlyContinue
Remove-Item -Recurse -Force $livrables, $env:CALQUE_PROFIL -ErrorAction SilentlyContinue
Dire "$rates essai(s) raté(s)"
exit $rates
