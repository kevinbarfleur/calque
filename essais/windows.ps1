<#
Essaie Calque sur un vrai Windows : ouvre chaque vue, lance un niveau, donne un avis, et garde une image de
chaque étape. Fait pour la machine de GitHub (.github/workflows/windows.yml).

Ne jamais le lancer sur l'ordinateur de Kévin : il prend la souris et le clavier.
#>
param(
    [Parameter(Mandatory)] [string] $Programme,
    [string] $Sortie = 'sortie'
)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw "Cet essai prend la souris et le clavier : il ne tourne que sur la machine de GitHub." }

New-Item -ItemType Directory -Force $Sortie | Out-Null
$Sortie = (Resolve-Path $Sortie).Path
$Programme = (Resolve-Path $Programme).Path
$env:CALQUE_PROFIL = Join-Path $Sortie 'profil'
$livrables = Join-Path $Sortie 'livrables'
# Les livrables arrivent en paquets, comme ceux que les fils envoient. Celui du niveau, plus gros que ce
# que le chemin accepte d'un coup, est en plusieurs morceaux.
$env:CALQUE_LIVRABLES = Join-Path $Sortie 'fils\livrables'
Copy-Item -Recurse "$PSScriptRoot\livrables" (New-Item -ItemType Directory (Split-Path $env:CALQUE_LIVRABLES))
$env:PYTHONUTF8 = 1
python "$PSScriptRoot\..\outils\deposer.py" --reste | Out-Null
Copy-Item -Recurse (Join-Path $Sortie 'fils\envois') $livrables
Copy-Item "$PSScriptRoot\livrables\fils.json" $livrables
$paquets = @(Get-ChildItem -Recurse $livrables -Filter 'paquet.zip.*').Count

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
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int quoi);
    [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint quoi);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
    [DllImport("user32.dll")] public static extern void keybd_event(byte t, byte s, uint f, IntPtr e);
    [DllImport("user32.dll")] public static extern bool RegisterHotKey(IntPtr h, int id, uint avec, uint touche);
    [DllImport("user32.dll")] public static extern bool UnregisterHotKey(IntPtr h, int id);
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
function Dire($texte) { Write-Host $texte; Add-Content -Encoding UTF8 $bilan $texte }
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
# Ctrl + Tab, la touche Tab restant enfoncée une seconde : elle se répète, comme sous un vrai doigt.
function CtrlTabLong {
    [Win]::keybd_event(0x11, 0, 0, [IntPtr]::Zero)
    foreach ($i in 1..20) { [Win]::keybd_event(0x09, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 50 }
    [Win]::keybd_event(0x09, 0, 2, [IntPtr]::Zero); [Win]::keybd_event(0x11, 0, 2, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 400
}
# Trouve une chose de la fenêtre par son nom, comme le ferait un lecteur d'écran. Rend son milieu et sa
# largeur. Le bouton des vues et celui d'une carte peuvent porter le même nom : la sorte les sépare.
function Trouver($nom, $sorte = '', $secondes = 5) {
    Attendre {
        $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $nom
        $racine = [System.Windows.Automation.AutomationElement]::FromHandle($script:fenetre)
        foreach ($e in $racine.FindAll([System.Windows.Automation.TreeScope]::Descendants, $c)) {
            $r = $e.Current.BoundingRectangle
            if ($r.IsEmpty -or $r.Width -le 0) { continue }
            if ($sorte -and $e.Current.ControlType.ProgrammaticName -ne "ControlType.$sorte") { continue }
            return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2); Largeur = [int]$r.Width }
        }
    } $secondes
}
function Cliquer($nom, $sorte = '') {
    $e = Trouver $nom $sorte
    if (-not $e) { Verifier "trouver « $nom »" $false; return }
    Cliquer-A $e.X $e.Y
}
# Tout ce qui a un nom dans la fenêtre, pour chercher pourquoi un essai rate.
function Noms($fichier) {
    [System.Windows.Automation.AutomationElement]::FromHandle($script:fenetre).FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) |
        ForEach-Object { $r = $_.Current.BoundingRectangle; "$($_.Current.ControlType.ProgrammaticName) | $($_.Current.Name) | $($r.X),$($r.Y) $($r.Width)x$($r.Height)" } |
        Set-Content -Encoding UTF8 (Join-Path $Sortie $fichier)
}
# La fenêtre du moteur de pages, si elle est montrée.
function Page { [Win]::Fenetres($script:calque.Id) | Where-Object { [Win]::Classe($_) -eq 'CalquePage' -and [Win]::IsWindowVisible($_) } | Select-Object -First 1 }
# La part d'une couleur dans une fenêtre, d'après ce que l'écran montre vraiment.
function Part($h, $r, $v, $b) {
    $c = [Win]::Place($h)
    $image = New-Object System.Drawing.Bitmap ($c.D - $c.G), ($c.B - $c.H)
    $g = [System.Drawing.Graphics]::FromImage($image)
    $g.CopyFromScreen($c.G, $c.H, 0, 0, $image.Size)
    $vus = 0; $tous = 0
    for ($x = 0; $x -lt $image.Width; $x += 8) {
        for ($y = 0; $y -lt $image.Height; $y += 8) {
            $p = $image.GetPixel($x, $y); $tous++
            if ([Math]::Abs($p.R - $r) + [Math]::Abs($p.G - $v) + [Math]::Abs($p.B - $b) -lt 12) { $vus++ }
        }
    }
    $g.Dispose(); $image.Dispose()
    100 * $vus / $tous
}
# Le cube de la page d'essai se voit : son fond jaune vient de la 3D.
function Cube($secondes = 10) { Attendre { $p = Page; if ($p) { $part = Part $p 240 196 94; if ($part -gt 5) { $part } } } $secondes }
# Les programmes du moteur de pages, par leur rôle : celui qui dessine, ceux qui tiennent une page.
function Moteur-De-Pages($role) { @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" | Where-Object { $_.CommandLine -match "--type=$role" }) }
# Les photos qui attendent dans l'avis commencé sur un sujet.
function Photos-Jointes($sujet) { @(Get-ChildItem -Recurse "$env:CALQUE_PROFIL\brouillons\$sujet" -Filter 'photo-*.png' -ErrorAction SilentlyContinue).Count }
function DansLaFenetre($h) {
    $d = [Win]::Place($h); $c = [Win]::Place($script:fenetre)
    $d.G -ge $c.G -and $d.D -le $c.D -and $d.H -ge $c.H -and $d.B -le $c.B -and ($d.D - $d.G) -gt 600
}

try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { Dire "résolution inchangée : $_" }
Start-Sleep 2
$ecran = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
Dire "écran : $($ecran.Width) x $($ecran.Height)"
function Processeur { Get-CimInstance Win32_Processor | Select-Object -First 1 }
$puce = Processeur
Dire "processeur : $($puce.Name), $($puce.NumberOfLogicalProcessors) cœurs"

# Sans carte graphique, c'est le processeur qui dessine le niveau. Il n'en reste parfois rien pour les
# autres, et un simple lancement a déjà pris près d'une minute. Le niveau passe donc après tout le monde.
function LaisserLaPlace($jeu) { (Get-Process -Id $jeu.ProcessId).PriorityClass = 'BelowNormal' }

# --- L'ouverture
$avant = Get-Date
$calque = Start-Process $Programme -ArgumentList '--livrables', "`"$livrables`"", '--sujet', 'cabane', '--vue', 'carte', '--muet' -PassThru
$fenetre = Attendre { [Win]::Fenetres($calque.Id) | Where-Object { [Win]::IsWindowVisible($_) -and [Win]::Place($_).D - [Win]::Place($_).G -gt 400 } | Select-Object -First 1 } 30
Verifier "la fenêtre s'ouvre" ([bool]$fenetre) ("en {0:0.0} s" -f ((Get-Date) - $avant).TotalSeconds)
if (-not $fenetre) { Photo 'rien'; Get-Content "$env:CALQUE_PROFIL\journal.txt" -ErrorAction SilentlyContinue | Out-Host; exit 1 }
[Win]::SetForegroundWindow($fenetre) | Out-Null
Verifier 'les paquets se rangent' ([bool](Attendre { -not (Get-ChildItem -Recurse $livrables -Filter 'paquet.zip.*') } 30)) ("{0} morceaux, {1:0.0} s après le lancement" -f $paquets, ((Get-Date) - $avant).TotalSeconds)
Start-Sleep 3
Photo 'carte'
Noms 'noms.txt'

# --- La carte : le zoom, puis un lieu
$place = [Win]::Place($fenetre)
$centre = @([int](($place.G + $place.D) / 2 - 40), [int](($place.H + $place.B) / 2))
[Win]::SetCursorPos($centre[0], $centre[1]) | Out-Null
Molette 4; Start-Sleep 1; Photo 'zoom'
Cliquer "Voir l'image entière"; Start-Sleep 1

# --- Les autres vues, au clavier puis à la souris
Touches 0x11, 0x33; Start-Sleep 1; Photo 'dessins'
Cliquer 'Fiche'; Start-Sleep 1; Photo 'fiche'

# --- Une page, un film, une musique : le moteur de pages de Windows, dans la fenêtre
$cle = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
$moteur = "HKLM:\SOFTWARE\WOW6432Node\$cle", "HKLM:\SOFTWARE\$cle", "HKCU:\Software\$cle" | ForEach-Object { (Get-ItemProperty $_ -ErrorAction SilentlyContinue).pv } | Select-Object -First 1
Dire "moteur de pages de Windows : $(if ($moteur) { $moteur } else { 'absent' })"
Cliquer 'La chanson'
$page = Attendre { Page } 30
Verifier 'la page se montre dans Calque' ([bool]$page)
Start-Sleep 2; Photo 'page'
if ($page) {
    Verifier 'la page appartient à Calque' ([Win]::GetWindow($page, 4) -eq $fenetre)
    Verifier 'la page tient dans la fenêtre' (DansLaFenetre $page)
    $jaune = Cube
    Verifier 'la page dessine en 3D' ([bool]$jaune) ("{0:0} % du jaune de la 3D" -f $jaune)
    Cliquer 'Photo pour ton avis'; Start-Sleep 1; Photo 'photo-de-la-page'
    Verifier 'la page a sa photo' ((Photos-Jointes 'chanson') -eq 1)
    # Le programme du moteur qui dessine s'arrête parfois ; Windows en relance un autre, la page reste.
    $avant = Moteur-De-Pages 'gpu-process'
    $avant | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
    $neuf = Attendre { Moteur-De-Pages 'gpu-process' | Where-Object { $_.ProcessId -notin $avant.ProcessId } } 10
    Start-Sleep 2 # L'écran garde un instant l'ancienne image.
    Verifier 'la page reste quand son dessin repart de zéro' ($avant -and $neuf -and (Cube)); Photo 'page-redessinee'
    # Celui qui tient la page peut s'arrêter aussi : là, Calque le dit et propose de recommencer.
    Moteur-De-Pages 'renderer' | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    Verifier "une page qui s'arrête le dit" ([bool](Trouver 'Réessayer') -and -not (Page)); Photo 'page-arretee'
    Cliquer 'Réessayer'
    Verifier 'Réessayer la ramène' ([bool](Cube 20)); Photo 'page-revenue'
    $page = Page
    # Un raccourci de Calque marche aussi quand la page a le clavier.
    $p = [Win]::Place($page)
    Cliquer-A ([int](($p.G + $p.D) / 2)) ([int]($p.B - 40))
    Verifier 'un clic donne le clavier à la page' ([Win]::GetForegroundWindow() -eq $page)
    Touches 0x11, 0x50; Start-Sleep 1
    Verifier 'depuis la page, Ctrl + P joint une photo et laisse le clavier' ((Photos-Jointes 'chanson') -eq 2 -and [Win]::GetForegroundWindow() -eq $page)
    Touches 0x11, 0x32; Start-Sleep 3
    Verifier 'depuis la page, Ctrl + 2 passe au film' ([bool](Select-String -Path "$env:CALQUE_PROFIL\journal.txt" -Pattern 'lecteur.html' -Quiet) -and [Win]::GetForegroundWindow() -eq $fenetre)
    # Un clic lance le film. Sa photo dit à quel moment elle a été prise.
    Cliquer 'Film'; Start-Sleep 3
    Verifier 'le film se montre dans Calque' ([bool](Page))
    $p = [Win]::Place((Page))
    Cliquer-A ([int](($p.G + $p.D) / 2)) ([int](($p.H + $p.B) / 2)); Start-Sleep 1
    Touches 0x11, 0x50; Start-Sleep 1; Photo 'film'
    $ou = Get-Content "$env:CALQUE_PROFIL\brouillons\chanson\*\photo-03.json" -Raw -Encoding UTF8 -ErrorAction SilentlyContinue | ConvertFrom-Json
    Verifier "la photo d'un film dit à quel moment" ($ou.secondes -gt 0) "à $($ou.secondes) s"
    # La barre d'espace lance la musique. « Noter le moment » l'écrit dans l'avis, qui attend la suite.
    Cliquer 'Musique'; Start-Sleep 3
    Verifier 'la musique se montre dans Calque' ([bool](Page))
    $p = [Win]::Place((Page))
    Cliquer-A ($p.G + 40) ($p.H + 40); Touches 0x20; Start-Sleep 2
    Cliquer 'Noter le moment'; [System.Windows.Forms.SendKeys]::SendWait('un peu fort.'); Start-Sleep 1; Photo 'musique'
    $note = Get-Content "$env:CALQUE_PROFIL\brouillons\chanson\*\avis.txt" -Raw -Encoding UTF8 -ErrorAction SilentlyContinue
    Verifier "l'avis dit à quel moment du morceau" ($note -match '^À 0 min 0[1-3] : un peu fort\.$') $note
}
Cliquer 'La cabane'; Start-Sleep 1
Verifier 'la page se cache quand on la quitte' (-not (Page))

# --- Le niveau, depuis un lieu de la carte
Cliquer 'Carte'
Cliquer 'Le coffre'; Start-Sleep 1; Photo 'lieu'
$debut = Get-Date
Cliquer 'Y aller'
$jeu = Attendre { Get-CimInstance Win32_Process -Filter "ParentProcessId = $($calque.Id)" | Where-Object Name -eq 'Cabane.exe' | Select-Object -First 1 } 15
Verifier 'le niveau se lance' ([bool]$jeu) $(if ($jeu) { $jeu.CommandLine })
if ($jeu) {
    LaisserLaPlace $jeu
    $vue = Attendre { [Win]::Fenetres($jeu.ProcessId) | Where-Object { [Win]::Classe($_) -eq 'Engine' -and [Win]::IsWindowVisible($_) } | Select-Object -First 1 } 60
    Verifier 'le niveau a sa fenêtre' ([bool]$vue) ("en {0:0.0} s" -f ((Get-Date) - $debut).TotalSeconds)
    Start-Sleep 8
    Dire "pour information : processeur pris à $((Processeur).LoadPercentage) %"
    Photo 'niveau'; Noms 'noms-niveau.txt'
    $n = [Win]::Place($vue); $c = [Win]::Place($fenetre)
    Verifier 'le niveau appartient à Calque' ([Win]::GetWindow($vue, 4) -eq $fenetre)
    Verifier 'le niveau tient dans la fenêtre' (DansLaFenetre $vue) "niveau $($n.G),$($n.H) $($n.D),$($n.B) dans $($c.G),$($c.H) $($c.D),$($c.B)"
    $voulu = "--position $($n.G),$($n.H) --resolution $($n.D - $n.G)x$($n.B - $n.H)"
    Verifier 'le niveau est né à sa place, sans sauter' ($jeu.CommandLine -like "*$voulu*") $voulu
    # La carte montre où l'on est, et change d'étage toute seule.
    function PresDe($lieu) {
        $ici = Trouver 'Tu es ici'; $la = Trouver $lieu
        if (-not $ici -or -not $la) { return "marque : $([bool]$ici), lieu : $([bool]$la)" }
        [int][Math]::Sqrt([Math]::Pow($ici.X - $la.X, 2) + [Math]::Pow($ici.Y - $la.Y, 2))
    }
    Cliquer 'Carte' 'RadioButton'; Start-Sleep 1; Photo 'carte-avec-le-joueur'; Noms 'noms-carte.txt'
    Verifier 'la carte cache le niveau' (-not [Win]::IsWindowVisible($vue))
    $ecart = PresDe 'Le coffre'
    Verifier 'le joueur est arrivé au coffre' ($ecart -is [int] -and $ecart -le 30) "à $ecart pixels"
    Cliquer "Sur l'estrade"; Start-Sleep 1
    Cliquer "Le bout de l'estrade"; Start-Sleep 1; Photo 'lieu-en-haut'
    Cliquer 'Y aller'; Start-Sleep 3; Photo 'niveau-en-haut'
    Verifier 'y aller remontre le même niveau' ([Win]::IsWindowVisible($vue))
    Cliquer 'Carte' 'RadioButton'; Start-Sleep 1; Photo 'carte-en-haut'
    $ecart = PresDe "Le bout de l'estrade"
    Verifier "la carte s'ouvre à l'étage du joueur" ($ecart -is [int] -and $ecart -le 30) "à $ecart pixels"
    Cliquer 'Jouer' 'RadioButton'; Start-Sleep 1; Photo 'retour-au-niveau'
    Verifier 'revenir remontre le niveau' ([Win]::IsWindowVisible($vue))
    # Le clavier va au niveau quand on clique dedans, et revient avec Maj + Échap.
    Cliquer-A ([int](($n.G + $n.D) / 2)) ([int](($n.H + $n.B) / 2))
    Verifier 'un clic donne le clavier au niveau' ([Win]::GetForegroundWindow() -eq $vue)
    Touches 0x5A; Touches 0x51; Start-Sleep 1
    Photo 'on-joue'
    # Ctrl + P prend une photo sans quitter le niveau, même quand la colonne de l'avis est rangée.
    Touches 0x11, 0x50; Start-Sleep 1; Photo 'photo-en-jouant'
    Verifier 'Ctrl + P joint une photo sans quitter le niveau' ((Photos-Jointes 'cabane') -eq 1 -and [Win]::GetForegroundWindow() -eq $vue)
    Touches 0x10, 0x1B; Start-Sleep 1
    Verifier 'Maj + Échap rend le clavier à Calque' ([Win]::GetForegroundWindow() -eq $fenetre)
    # Ctrl + Tab va du niveau à la carte et revient, sans la souris.
    Start-Sleep -Milliseconds 300
    $prise = [Win]::RegisterHotKey([IntPtr]::Zero, 7, 2, 9)
    if ($prise) { [Win]::UnregisterHotKey([IntPtr]::Zero, 7) | Out-Null }
    Verifier 'Ctrl + Tab reste aux autres programmes quand on ne joue pas' $prise
    Cliquer-A ([int](($n.G + $n.D) / 2)) ([int](($n.H + $n.B) / 2))
    Touches 0x11, 0x09
    Verifier 'Ctrl + Tab passe du niveau à la carte' ((Attendre { -not [Win]::IsWindowVisible($vue) } 3) -and [Win]::GetForegroundWindow() -eq $fenetre -and (Trouver 'Tu es ici'))
    Photo 'bascule-carte'
    Touches 0x11, 0x09
    $la = Attendre { [Win]::IsWindowVisible($vue) -and [Win]::GetForegroundWindow() -eq $vue } 3
    Verifier 'Ctrl + Tab ramène au niveau, clavier compris' $la
    Touches 0x5A; Photo 'bascule-niveau'
    CtrlTabLong
    Verifier 'une touche gardée enfoncée quitte le niveau une seule fois' (-not [Win]::IsWindowVisible($vue) -and [Win]::GetForegroundWindow() -eq $fenetre)
    CtrlTabLong
    Verifier 'et y revient une seule fois' ([Win]::IsWindowVisible($vue) -and [Win]::GetForegroundWindow() -eq $vue)
    Touches 0x10, 0x1B
    # Déplacer la fenêtre emmène le niveau, l'agrandir aussi.
    $x = $c.G + 400; $y = $c.H + 20
    [Win]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 100
    [Win]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero)
    foreach ($i in 1..10) { [Win]::SetCursorPos($x + 6 * $i, $y + 4 * $i) | Out-Null; Start-Sleep -Milliseconds 40 }
    [Win]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 1
    $n2 = [Win]::Place($vue); $c2 = [Win]::Place($fenetre)
    Verifier 'le niveau suit la fenêtre' (($c2.G -ne $c.G) -and [Math]::Abs(($n2.G - $c2.G) - ($n.G - $c.G)) -le 1 -and [Math]::Abs(($n2.H - $c2.H) - ($n.H - $c.H)) -le 1) "fenêtre bougée de $($c2.G - $c.G),$($c2.H - $c.H), niveau de $($n2.G - $n.G),$($n2.H - $n.H)"
    Photo 'deplace'
    [Win]::ShowWindow($fenetre, 3) | Out-Null; Start-Sleep 2; Photo 'agrandi'
    $n3 = [Win]::Place($vue)
    Verifier 'le niveau grandit avec la fenêtre' (($n3.D - $n3.G) -gt ($n2.D - $n2.G) -and (DansLaFenetre $vue)) "de $($n2.D - $n2.G) à $($n3.D - $n3.G) pixels de large"
    [Win]::ShowWindow($fenetre, 9) | Out-Null; Start-Sleep 1
    # Une photo du niveau, jointe à l'avis.
    Cliquer 'Photo pour ton avis'; Start-Sleep 1; Photo 'photo-jointe'
}

# --- L'avis
Cliquer 'Ton avis' 'Edit'
[System.Windows.Forms.SendKeys]::SendWait('Les colonnes sont trop hautes.')
Start-Sleep 1; Photo 'avis-ecrit'
Cliquer 'Envoyer à Levels'; Start-Sleep 1; Photo 'avis-envoye'
$retour = Get-ChildItem "$livrables\cabane\retours\*\retour.json" -ErrorAction SilentlyContinue | Select-Object -First 1
Verifier "l'avis est enregistré" ([bool]$retour)
if ($retour) {
    $json = Get-Content $retour.FullName -Raw -Encoding UTF8 | ConvertFrom-Json
    Dire (Get-Content $retour.FullName -Raw -Encoding UTF8)
    Verifier "l'avis dit ce qui a été écrit" ($json.texte -eq 'Les colonnes sont trop hautes.')
    Verifier "l'avis a ses photos" ($json.photos.Count -eq $(if ($jeu) { 2 } else { 0 }) -and -not ($json.photos | Where-Object { (Get-Item (Join-Path $retour.DirectoryName $_)).Length -lt 10000 }))
    if ($jeu) {
        $lieu = "Le bout de l'estrade"
        Verifier "l'avis dit où il a été écrit, et où la photo a été prise" ($json.ou.pres_de -eq $lieu -and $json.ou_des_photos.'photo-1.png'.pres_de -eq $lieu -and $json.ou_des_photos.'photo-2.png'.pres_de -eq $lieu)
        $journal = Join-Path $retour.DirectoryName 'niveau.txt'
        Verifier "l'avis emporte ce que le niveau a écrit" ($json.journal -eq 'niveau.txt' -and (Test-Path $journal) -and (Get-Content $journal -Raw) -match 'Godot Engine')
    }
    Copy-Item (Join-Path $retour.DirectoryName '*.png'), (Join-Path $retour.DirectoryName 'niveau.txt') $Sortie -ErrorAction SilentlyContinue
}
$colle = [System.Windows.Forms.Clipboard]::GetText()
Verifier 'le message est prêt à coller' ($colle -like 'Les colonnes sont trop hautes.*Depuis Calque*') "`n$colle"

# --- Le même niveau, dessiné comme les vrais. La machine de GitHub n'a pas de carte graphique : c'est lent,
# et un échec ici ne dit rien de l'ordinateur de Kévin.
if ($jeu) {
    Cliquer 'Jouer' 'RadioButton'; Cliquer 'Avec Direct3D 12'; Start-Sleep 1; Photo 'choisir-direct3d'
    Cliquer 'Jouer' 'Button'
    $jeu2 = Attendre { Get-CimInstance Win32_Process -Filter "ParentProcessId = $($calque.Id)" | Where-Object { $_.Name -eq 'Cabane.exe' -and $_.ProcessId -ne $jeu.ProcessId } | Select-Object -First 1 } 15
    if ($jeu2) {
        LaisserLaPlace $jeu2
        $vue2 = Attendre { [Win]::Fenetres($jeu2.ProcessId) | Where-Object { [Win]::Classe($_) -eq 'Engine' -and [Win]::IsWindowVisible($_) } | Select-Object -First 1 } 40
        Start-Sleep 6; Photo 'direct3d'
        Dire "pour information : Direct3D 12, fenêtre $([bool]$vue2)"
        $jeu = $jeu2
    } else { Dire 'pour information : le niveau en Direct3D 12 ne s''est pas lancé' }
}

# --- Un second lancement ramène la fenêtre déjà ouverte
[Win]::ShowWindow($fenetre, 6) | Out-Null; Start-Sleep 1
$debut = Get-Date
$second = Start-Process $Programme -ArgumentList '--livrables', "`"$livrables`"", '--muet' -PassThru
Verifier 'un second lancement ne reste pas' ($second.WaitForExit(8000)) ("{0:0.0} s" -f ((Get-Date) - $debut).TotalSeconds)
Verifier 'il ramène la fenêtre déjà ouverte' ([bool](Attendre { [Win]::GetForegroundWindow() -eq $fenetre -and [Win]::Place($fenetre).D -gt 400 } 3))

# --- L'arrêt : le niveau ne survit pas à Calque, un avis commencé, si
Cliquer 'Jouer' 'RadioButton'
Cliquer 'Ton avis' 'Edit'
[System.Windows.Forms.SendKeys]::SendWait('Il manque une porte.')
if ($jeu) {
    $calque.CloseMainWindow() | Out-Null
    Verifier 'Calque se ferme' ($calque.WaitForExit(8000))
    Start-Sleep 1
    Verifier 'le niveau se ferme avec lui' (-not (Get-Process -Id $jeu.ProcessId -ErrorAction SilentlyContinue))
}
if (-not $calque.HasExited) { $calque.Kill() }
$garde = Get-ChildItem -Recurse "$env:CALQUE_PROFIL\brouillons\cabane" -Filter 'avis.txt' -ErrorAction SilentlyContinue | Select-Object -First 1
Verifier "l'avis commencé est gardé" ($garde -and (Get-Content $garde.FullName -Raw -Encoding UTF8) -eq 'Il manque une porte.')

# --- Une nouvelle version, posée à côté des livrables
function LaFenetre($pid_) { [Win]::Fenetres($pid_) | Where-Object { [Win]::IsWindowVisible($_) -and [Win]::Place($_).D - [Win]::Place($_).G -gt 400 } | Select-Object -First 1 }
Copy-Item "$env:CALQUE_PROFIL\journal.txt" (Join-Path $Sortie 'journal-premier.txt')
$calque = Start-Process $Programme -ArgumentList '--livrables', "`"$livrables`"", '--sujet', 'cabane', '--vue', 'jouer' -PassThru
$fenetre = Attendre { LaFenetre $calque.Id } 30
[Win]::SetForegroundWindow($fenetre) | Out-Null; Start-Sleep 3; Photo 'avis-retrouve'
# Cette fois Calque n'est pas muet : une page s'entend tant qu'on la voit, et se tait quand on la quitte.
function Son { Select-String -Path "$env:CALQUE_PROFIL\journal.txt" -Pattern "page : elle (s'entend|se tait)" | Select-Object -Last 1 | ForEach-Object { $_.Matches[0].Groups[1].Value } }
Cliquer 'La chanson'; Attendre { Page } 30 | Out-Null; Start-Sleep 1; $montree = Son
Cliquer 'La cabane'; Start-Sleep 1; $quittee = Son
Verifier "une page s'entend, puis se tait quand on la quitte" ($montree -eq "s'entend" -and $quittee -eq 'se tait') "$montree, puis $quittee"
# Le même programme avec un octet de plus : Windows l'ouvre pareil, et ce n'est plus le même fichier.
$arrivee = Join-Path $Sortie 'Calque.exe'
Copy-Item $Programme $arrivee; $flux = [IO.File]::Open($arrivee, 'Append'); $flux.WriteByte(0); $flux.Close()
Verifier 'la nouvelle version se voit' ([bool](Trouver 'Nouvelle version' '' 10)); Photo 'nouvelle-version'
Cliquer 'Nouvelle version'
Verifier "l'ancienne se ferme" ($calque.WaitForExit(15000))
$releve = Attendre { Get-Process | Where-Object { $_.Path -eq $Programme } | Select-Object -First 1 } 10
$fenetre = if ($releve) { Attendre { LaFenetre $releve.Id } 20 }
Verifier 'la nouvelle prend sa place' ([bool]$fenetre -and (Get-Item $Programme).Length -eq (Get-Item $arrivee).Length)
Verifier "l'ancienne s'efface" ([bool](Attendre { -not (Test-Path (Join-Path (Split-Path $Programme) 'Calque-avant.exe')) } 10))
Start-Sleep 5; Photo 'releve'
Verifier 'il ne reste rien à remplacer' (-not (Trouver 'Nouvelle version' '' 1))
if ($releve) { $calque = $releve; $calque.CloseMainWindow() | Out-Null; $calque.WaitForExit(8000) | Out-Null }
if (-not $calque.HasExited) { $calque.Kill() }
Verifier 'Calque retient sa fenêtre' (Test-Path "$env:CALQUE_PROFIL\reglages.json")
Copy-Item "$env:CALQUE_PROFIL\*" $Sortie -ErrorAction SilentlyContinue
Remove-Item -Recurse -Force $livrables, $arrivee, (Join-Path $Sortie 'fils'), $env:CALQUE_PROFIL -ErrorAction SilentlyContinue
Dire "$rates essai(s) raté(s)"
exit $rates
