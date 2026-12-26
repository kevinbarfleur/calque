<#
Les gestes communs aux essais sur Windows : voir l'écran, trouver une chose par son nom, cliquer, taper.
Se lit au début d'un essai, une fois $Sortie choisi. L'essai range la fenêtre de Calque dans $fenetre, son
programme dans $calque, et le dossier des livrables dans $livrables.
#>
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
# Les réponses de Calque sont en français, accents compris.
[Console]::OutputEncoding = [Text.Encoding]::UTF8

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
# Le clic droit ouvre les menus de la liste.
function Clic-Droit($nom, $sorte = '') {
    $e = Trouver $nom $sorte
    if (-not $e) { Verifier "trouver « $nom »" $false; return }
    [Win]::SetCursorPos($e.X, $e.Y) | Out-Null; Start-Sleep -Milliseconds 80
    [Win]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 40
    [Win]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 500
}
# Prend ce qui est à un endroit et le lâche à un autre, en plusieurs pas, comme une main.
function Glisser($x, $y, $vers_x, $vers_y) {
    [Win]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 100
    [Win]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero)
    foreach ($i in 1..10) { [Win]::SetCursorPos([int]($x + ($vers_x - $x) * $i / 10), [int]($y + ($vers_y - $y) * $i / 10)) | Out-Null; Start-Sleep -Milliseconds 40 }
    [Win]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 500
}
function Molette($crans) { foreach ($i in 1..[Math]::Abs($crans)) { [Win]::mouse_event(0x800, 0, 0, 120 * [Math]::Sign($crans), [IntPtr]::Zero); Start-Sleep -Milliseconds 60 } }
function Touches([byte[]] $t) {
    foreach ($k in $t) { [Win]::keybd_event($k, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 20 }
    [array]::Reverse($t)
    foreach ($k in $t) { [Win]::keybd_event($k, 0, 2, [IntPtr]::Zero); Start-Sleep -Milliseconds 20 }
    Start-Sleep -Milliseconds 300
}
# Écrit là où est le clavier. « {ENTER} », « ^{END} » : les touches, comme SendKeys les nomme.
function Taper($texte) { [System.Windows.Forms.SendKeys]::SendWait($texte) }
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
# La grande fenêtre d'un programme.
function LaFenetre($pid_) { [Win]::Fenetres($pid_) | Where-Object { [Win]::IsWindowVisible($_) -and [Win]::Place($_).D - [Win]::Place($_).G -gt 400 } | Select-Object -First 1 }
# Tout ce qui a un nom dans une fenêtre, celle de Calque ou une autre, pour chercher pourquoi un essai rate.
function Noms($fichier, $ou = $script:fenetre) {
    [System.Windows.Automation.AutomationElement]::FromHandle($ou).FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) |
        ForEach-Object { $r = $_.Current.BoundingRectangle; "$($_.Current.ControlType.ProgrammaticName) | $($_.Current.Name) | $($r.X),$($r.Y) $($r.Width)x$($r.Height)" } |
        Set-Content -Encoding UTF8 (Join-Path $Sortie $fichier)
}
# La fenêtre du moteur de pages, si elle est montrée.
function Page { [Win]::Fenetres($script:calque.Id) | Where-Object { [Win]::Classe($_) -eq 'CalquePage' -and [Win]::IsWindowVisible($_) } | Select-Object -First 1 }
# Trouve une chose de la page montrée, par le début de son nom. Le moteur ne décrit une page que quand on la
# lui demande : la première fois, il lui faut un moment.
function Dans-La-Page($debut, $sorte = 'Button', $secondes = 20) {
    $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ControlTypeProperty), ([System.Windows.Automation.ControlType]::$sorte)
    Attendre {
        $page = Page
        if (-not $page) { return }
        # La page peut changer pendant qu'on la lit : on recommence.
        try {
            foreach ($e in [System.Windows.Automation.AutomationElement]::FromHandle($page).FindAll([System.Windows.Automation.TreeScope]::Descendants, $c)) {
                $r = $e.Current.BoundingRectangle
                if ($r.IsEmpty -or -not $e.Current.Name.StartsWith($debut)) { continue }
                return [pscustomobject]@{ X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2); Nom = $e.Current.Name }
            }
        } catch [System.Windows.Automation.ElementNotAvailableException] { }
    } $secondes
}
# Clique sur un bouton de la page, en descendant jusqu'à lui.
function Cliquer-Dans-La-Page($debut) {
    $p = [Win]::Place((Page))
    [Win]::SetCursorPos([int](($p.G + $p.D) / 2), [int](($p.H + $p.B) / 2)) | Out-Null
    foreach ($fois in 1..12) {
        $e = Dans-La-Page $debut
        if (-not $e) { Verifier "trouver « $debut » dans la page" $false; return }
        if ($e.Y -lt $p.B - 60) { break }
        Molette -2; Start-Sleep -Milliseconds 700
    }
    Cliquer-A $e.X $e.Y
}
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
# La note laissée sur une vue, telle que Calque l'a écrite à côté du sujet, dans $livrables. Elle s'enregistre
# toute seule, une demi-seconde après la dernière lettre.
function La-Note($sujet, $vue) {
    foreach ($fichier in Get-ChildItem "$script:livrables\$sujet\retours\*\retour.json" -ErrorAction SilentlyContinue) {
        $note = Get-Content $fichier.FullName -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($note.vue -eq $vue) { return $note | Add-Member -PassThru dossier $fichier.DirectoryName }
    }
}
# Elle a ce nombre de photos, sans attendre plus de trois secondes.
function Photos-Jointes($sujet, $vue, $combien) { [bool](Attendre { (La-Note $sujet $vue).photos.Count -eq $combien } 3) }
function DansLaFenetre($h) {
    $d = [Win]::Place($h); $c = [Win]::Place($script:fenetre)
    $d.G -ge $c.G -and $d.D -le $c.D -and $d.H -ge $c.H -and $d.B -le $c.B -and ($d.D - $d.G) -gt 600
}

try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { Dire "résolution inchangée : $_" }
Start-Sleep 2
$ecran = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
Dire "écran : $($ecran.Width) x $($ecran.Height)"
$puce = Get-CimInstance Win32_Processor | Select-Object -First 1
Dire "processeur : $($puce.Name), $($puce.NumberOfLogicalProcessors) cœurs"

# Sans carte graphique, c'est le processeur qui dessine le niveau. Il n'en reste parfois rien pour les
# autres, et un simple lancement a déjà pris près d'une minute. Le niveau passe donc après tout le monde.
function LaisserLaPlace($jeu) { (Get-Process -Id $jeu.ProcessId).PriorityClass = 'BelowNormal' }
# Le jeu que Calque a lancé, et sa fenêtre. Quand il en remplace un autre, $sauf est le numéro de l'ancien.
function Le-Jeu($nom, $secondes = 30, $sauf = 0) { Attendre { Get-CimInstance Win32_Process -Filter "ParentProcessId = $($script:calque.Id)" | Where-Object { $_.Name -eq $nom -and $_.ProcessId -ne $sauf } | Select-Object -First 1 } $secondes }
function Sa-Fenetre($jeu, $secondes = 60) { Attendre { [Win]::Fenetres($jeu.ProcessId) | Where-Object { [Win]::Classe($_) -eq 'Engine' -and [Win]::IsWindowVisible($_) } | Select-Object -First 1 } $secondes }

# La part d'un cœur que prend un programme, pendant deux secondes.
function Sa-Part($id) {
    $avant = (Get-Process -Id $id).CPU
    $debut = Get-Date; Start-Sleep 2
    [int](100 * ((Get-Process -Id $id).CPU - $avant) / ((Get-Date) - $debut).TotalSeconds)
}

# Les programmes les plus occupés pendant deux secondes, en parts d'un cœur : de quoi comprendre un essai lent.
function Qui-Travaille($quand) {
    $avant = @{}; Get-Process | ForEach-Object { $avant[$_.Id] = $_.CPU }
    $debut = Get-Date; Start-Sleep 2
    $dit = Get-Process | Where-Object { $null -ne $_.CPU -and $null -ne $avant[$_.Id] } |
        ForEach-Object { [pscustomobject]@{ Nom = $_.ProcessName; Part = [int](100 * ($_.CPU - $avant[$_.Id]) / ((Get-Date) - $debut).TotalSeconds) } } |
        Where-Object Part -gt 1 | Sort-Object Part -Descending | Select-Object -First 5 | ForEach-Object { "$($_.Nom) $($_.Part) %" }
    Dire "pour information, ${quand} : $($dit -join ', ')"
}
