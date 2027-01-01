<#
Essaie Calque sur un vrai Windows : ouvre chaque vue, range la liste, lance un niveau, laisse des notes, et
garde une image de chaque étape. Fait pour la machine de GitHub (.github/workflows/windows.yml).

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

. "$PSScriptRoot\gestes.ps1"

# --- L'ouverture
$avant = Get-Date
$calque = Start-Process $Programme -ArgumentList '--livrables', "`"$livrables`"", '--sujet', 'cabane', '--vue', 'carte', '--muet' -PassThru
$fenetre = Attendre { LaFenetre $calque.Id } 30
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
Cliquer 'See the whole image'; Start-Sleep 1

# --- Les autres vues, au clavier puis à la souris
Touches 0x11, 0x33; Start-Sleep 1; Photo 'dessins'
Cliquer 'Text'; Start-Sleep 1; Photo 'fiche'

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
    Cliquer 'Photo of the view'; Start-Sleep 1; Photo 'photo-de-la-page'
    Verifier 'la note de la page a sa photo' (Photos-Jointes 'chanson' 'page' 1)
    # Le programme du moteur qui dessine s'arrête parfois ; Windows en relance un autre, la page reste.
    $avant = Moteur-De-Pages 'gpu-process'
    $avant | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
    $neuf = Attendre { Moteur-De-Pages 'gpu-process' | Where-Object { $_.ProcessId -notin $avant.ProcessId } } 10
    Start-Sleep 2 # L'écran garde un instant l'ancienne image.
    Verifier 'la page reste quand son dessin repart de zéro' ($avant -and $neuf -and (Cube)); Photo 'page-redessinee'
    # Celui qui tient la page peut s'arrêter aussi : là, Calque le dit et propose de recommencer.
    Moteur-De-Pages 'renderer' | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    Verifier "une page qui s'arrête le dit" ([bool](Trouver 'Try again') -and -not (Page)) ((Get-Content "$env:CALQUE_PROFIL\journal.txt" -Encoding UTF8 | Select-Object -Last 3) -join ' ; '); Photo 'page-arretee'
    Cliquer 'Try again'
    Verifier 'Réessayer la ramène' ([bool](Cube 20)); Photo 'page-revenue'
    $page = Page
    # Un raccourci de Calque marche aussi quand la page a le clavier.
    $p = [Win]::Place($page)
    Cliquer-A ([int](($p.G + $p.D) / 2)) ([int]($p.B - 40))
    Verifier 'un clic donne le clavier à la page' ([Win]::GetForegroundWindow() -eq $page)
    Touches 0x11, 0x50; Start-Sleep 1
    Verifier 'depuis la page, Ctrl + P joint une photo et laisse le clavier' ((Photos-Jointes 'chanson' 'page' 2) -and [Win]::GetForegroundWindow() -eq $page)
    Touches 0x11, 0x32; Start-Sleep 3
    Verifier 'depuis la page, Ctrl + 2 passe au film' ([bool](Select-String -Path "$env:CALQUE_PROFIL\journal.txt" -Pattern 'lecteur.html' -Quiet) -and [Win]::GetForegroundWindow() -eq $fenetre)
    # Un clic lance le film. Sa photo dit à quel moment elle a été prise.
    Cliquer 'Film'; Start-Sleep 3
    Verifier 'le film se montre dans Calque' ([bool](Page))
    $p = [Win]::Place((Page))
    Cliquer-A ([int](($p.G + $p.D) / 2)) ([int](($p.H + $p.B) / 2)); Start-Sleep 1
    Touches 0x11, 0x50; Start-Sleep 1; Photo 'film'
    # Le film est une autre vue : il a sa note à lui.
    $ou = (La-Note 'chanson' 'film').ou_des_photos.'photo-1.png'
    Verifier "la photo d'un film dit à quel moment" ($ou.secondes -gt 0) "à $($ou.secondes) s"
    # La barre d'espace lance la musique. « Noter le moment » l'écrit dans la note, qui attend la suite.
    Cliquer 'Music'; Start-Sleep 3
    Verifier 'la musique se montre dans Calque' ([bool](Page))
    $p = [Win]::Place((Page))
    Cliquer-A ($p.G + 40) ($p.H + 40); Touches 0x20; Start-Sleep 2
    Cliquer 'Note the moment'; Taper 'un peu fort.'; Start-Sleep 1; Photo 'musique'
    $note = La-Note 'chanson' 'musique'
    Verifier 'la note dit à quel moment du morceau' ($note.texte -match '^At 0 min 0[1-3]: un peu fort\.$') $note.texte
    # Une image copiée ailleurs, comme une capture d'écran.
    [System.Windows.Forms.Clipboard]::SetImage((New-Object System.Drawing.Bitmap 320, 200))
    Cliquer 'Paste an image'
    Verifier 'une image collée rejoint la note' (Photos-Jointes 'chanson' 'musique' 1)
    Cliquer 'All good'; Start-Sleep 1; Photo 'c-est-bon'
    $note = La-Note 'chanson' 'musique'
    Verifier "« C'est bon » s'ajoute à la note" ($note.avis -eq 'bon' -and $note.texte -match 'un peu fort' -and $note.photos.Count -eq 1)
}

# --- La liste : la personne fait un dossier, y glisse un sujet, en archive un autre
function Rangement { $fichier = "$livrables\dossiers.json"; if (Test-Path $fichier) { Get-Content $fichier -Raw -Encoding UTF8 | ConvertFrom-Json } }
function Dedans($nom) { (Rangement).dossiers | Where-Object nom -eq $nom | ForEach-Object { $_.sujets } }
Cliquer 'New folder'; Taper 'Lieux'; Start-Sleep 1; Photo 'nouveau-dossier'; Taper '{ENTER}'
Verifier 'un dossier se crée' ([bool](Trouver 'Lieux') -and (Rangement).dossiers.nom -eq 'Lieux')
$prise = Trouver 'La cabane' 'ListItem'; $but = Trouver 'Lieux'
Glisser $prise.X $prise.Y $but.X $but.Y; Photo 'range'
Verifier "un sujet s'y glisse à la souris" ([bool](Attendre { (Dedans 'Lieux') -contains 'cabane' } 3))
Clic-Droit 'La chanson' 'ListItem'; Photo 'menu'
Cliquer 'Archive'
Verifier "un autre s'archive par son menu" ([bool](Attendre { (Rangement).archives.chanson } 3) -and (Trouver 'Archives'))
# Le menu se suit aussi aux flèches. Sa première ligne renomme.
Clic-Droit 'Lieux' 'ListItem'; Taper '{DOWN}'; Start-Sleep 1; Photo 'menu-au-clavier'; Taper '{ENTER}'; Start-Sleep 1; Taper 'Les lieux{ENTER}'
Verifier 'un dossier se renomme au clavier, depuis son menu' ([bool](Attendre { (Rangement).dossiers.nom -contains 'Les lieux' } 3))
# Puis un agent range à son tour, sans ouvrir de fenêtre. Ce qu'elle a placé elle-même ne bouge que si elle l'a demandé.
$dit = & $Programme --livrables $livrables --ranger 'La chanson' --dossier 'Musiques' | Out-String
Verifier 'un agent ne défait pas ce que la personne a rangé' ($dit -match 'Nothing moved: the person arranged this themselves' -and (Dedans 'Archives') -contains 'chanson') $dit.Trim()
$dit = & $Programme --livrables $livrables --ranger 'La chanson' --dossier 'Musiques' --force | Out-String
Verifier 'un agent range par une commande' ([bool](Trouver 'Musiques') -and (Dedans 'Musiques') -contains 'chanson') $dit.Trim()
$dit = & $Programme --livrables $livrables --rangement | Out-String
Verifier 'et lit la liste comme la personne la voit' ($dit -match '(?s)“Les lieux”\s+- La cabane .*“Musiques”\s+- La chanson ') "`n$dit"
Start-Sleep 1; Photo 'liste-rangee'; Noms 'noms-liste.txt'
Cliquer 'La cabane' 'ListItem'; Start-Sleep 1
Verifier 'la page se cache quand on la quitte' (-not (Page))

# --- Le niveau, depuis un lieu de la carte
Qui-Travaille 'avant le niveau'
Cliquer 'Map'
Cliquer 'Le coffre'; Start-Sleep 1; Photo 'lieu'
$debut = Get-Date
Cliquer 'Go there'
$jeu = Le-Jeu 'Cabane.exe' 15
Verifier 'le niveau se lance' ([bool]$jeu) $(if ($jeu) { $jeu.CommandLine })
if ($jeu) {
    LaisserLaPlace $jeu
    $vue = Sa-Fenetre $jeu
    Verifier 'le niveau a sa fenêtre' ([bool]$vue) ("en {0:0.0} s" -f ((Get-Date) - $debut).TotalSeconds)
    Start-Sleep 8
    Qui-Travaille 'avec le niveau'
    Photo 'niveau'; Noms 'noms-niveau.txt'
    $n = [Win]::Place($vue); $c = [Win]::Place($fenetre)
    Verifier 'le niveau appartient à Calque' ([Win]::GetWindow($vue, 4) -eq $fenetre)
    Verifier 'le niveau tient dans la fenêtre' (DansLaFenetre $vue) "niveau $($n.G),$($n.H) $($n.D),$($n.B) dans $($c.G),$($c.H) $($c.D),$($c.B)"
    $voulu = "--position $($n.G),$($n.H) --resolution $($n.D - $n.G)x$($n.B - $n.H)"
    Verifier 'le niveau est né à sa place, sans sauter' ($jeu.CommandLine -like "*$voulu*") $voulu
    # La carte montre où l'on est, et change d'étage toute seule.
    function PresDe($lieu) {
        $ici = Trouver 'You are here'; $la = Trouver $lieu
        if (-not $ici -or -not $la) { return "marque : $([bool]$ici), lieu : $([bool]$la)" }
        [int][Math]::Sqrt([Math]::Pow($ici.X - $la.X, 2) + [Math]::Pow($ici.Y - $la.Y, 2))
    }
    Cliquer 'Map' 'RadioButton'; Start-Sleep 1; Photo 'carte-avec-le-joueur'; Noms 'noms-carte.txt'
    Verifier 'la carte cache le niveau' (-not [Win]::IsWindowVisible($vue))
    $ecart = PresDe 'Le coffre'
    Verifier 'le joueur est arrivé au coffre' ($ecart -is [int] -and $ecart -le 30) "à $ecart pixels"
    Cliquer "Sur l'estrade"; Start-Sleep 1
    Cliquer "Le bout de l'estrade"; Start-Sleep 1; Photo 'lieu-en-haut'
    Cliquer 'Go there'; Start-Sleep 3; Photo 'niveau-en-haut'
    Verifier 'y aller remontre le même niveau' ([Win]::IsWindowVisible($vue))
    Cliquer 'Map' 'RadioButton'; Start-Sleep 1; Photo 'carte-en-haut'
    $ecart = PresDe "Le bout de l'estrade"
    Verifier "la carte s'ouvre à l'étage du joueur" ($ecart -is [int] -and $ecart -le 30) "à $ecart pixels"
    Cliquer 'Play' 'RadioButton'; Start-Sleep 1; Photo 'retour-au-niveau'
    Verifier 'revenir remontre le niveau' ([Win]::IsWindowVisible($vue))
    # Le clavier va au niveau quand on clique dedans, et revient avec Maj + Échap.
    Cliquer-A ([int](($n.G + $n.D) / 2)) ([int](($n.H + $n.B) / 2))
    Verifier 'un clic donne le clavier au niveau' ([Win]::GetForegroundWindow() -eq $vue)
    Touches 0x5A; Touches 0x51; Start-Sleep 1
    Photo 'on-joue'
    # Ctrl + P prend une photo sans quitter le niveau, même quand la colonne de la note est rangée.
    Touches 0x11, 0x50; Start-Sleep 1; Photo 'photo-en-jouant'
    Verifier 'Ctrl + P joint une photo sans quitter le niveau' ((Photos-Jointes 'cabane' 'jouer' 1) -and [Win]::GetForegroundWindow() -eq $vue)
    Touches 0x10, 0x1B; Start-Sleep 1
    Verifier 'Maj + Échap rend le clavier à Calque' ([Win]::GetForegroundWindow() -eq $fenetre)
    # Ctrl + Tab va du niveau à la carte et revient, sans la souris.
    Start-Sleep -Milliseconds 300
    $prise = [Win]::RegisterHotKey([IntPtr]::Zero, 7, 2, 9)
    if ($prise) { [Win]::UnregisterHotKey([IntPtr]::Zero, 7) | Out-Null }
    Verifier 'Ctrl + Tab reste aux autres programmes quand on ne joue pas' $prise
    Cliquer-A ([int](($n.G + $n.D) / 2)) ([int](($n.H + $n.B) / 2))
    Touches 0x11, 0x09
    Verifier 'Ctrl + Tab passe du niveau à la carte' ((Attendre { -not [Win]::IsWindowVisible($vue) } 3) -and [Win]::GetForegroundWindow() -eq $fenetre -and (Trouver 'You are here'))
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
    Glisser $x $y ($x + 60) ($y + 40); Start-Sleep 1
    $n2 = [Win]::Place($vue); $c2 = [Win]::Place($fenetre)
    Verifier 'le niveau suit la fenêtre' (($c2.G -ne $c.G) -and [Math]::Abs(($n2.G - $c2.G) - ($n.G - $c.G)) -le 1 -and [Math]::Abs(($n2.H - $c2.H) - ($n.H - $c.H)) -le 1) "fenêtre bougée de $($c2.G - $c.G),$($c2.H - $c.H), niveau de $($n2.G - $n.G),$($n2.H - $n.H)"
    Photo 'deplace'
    [Win]::ShowWindow($fenetre, 3) | Out-Null; Start-Sleep 2; Photo 'agrandi'
    $n3 = [Win]::Place($vue)
    Verifier 'le niveau grandit avec la fenêtre' (($n3.D - $n3.G) -gt ($n2.D - $n2.G) -and (DansLaFenetre $vue)) "de $($n2.D - $n2.G) à $($n3.D - $n3.G) pixels de large"
    [Win]::ShowWindow($fenetre, 9) | Out-Null; Start-Sleep 1
    Cliquer 'Photo of the view'; Start-Sleep 1; Photo 'photo-jointe'
}

# --- La note du niveau
Cliquer 'Your note' 'Edit'
Taper 'Les colonnes sont trop hautes.'; Start-Sleep 1; Photo 'note'
$note = La-Note 'cabane' 'jouer'
Verifier 'la note est enregistrée pendant qu''on écrit' ($note.texte -eq 'Les colonnes sont trop hautes.')
if ($note) {
    Dire (Get-Content "$($note.dossier)\retour.json" -Raw -Encoding UTF8)
    Verifier 'elle a ses photos' ($note.photos.Count -eq $(if ($jeu) { 2 } else { 0 }) -and -not ($note.photos | Where-Object { (Get-Item (Join-Path $note.dossier $_)).Length -lt 10000 }))
    if ($jeu) {
        $lieu = "Le bout de l'estrade"
        Verifier "elle dit où elle a été écrite, et où la photo a été prise" ($note.ou.pres_de -eq $lieu -and $note.ou_des_photos.'photo-1.png'.pres_de -eq $lieu -and $note.ou_des_photos.'photo-2.png'.pres_de -eq $lieu)
        $journal = Join-Path $note.dossier 'niveau.txt'
        Verifier 'elle emporte ce que le niveau a écrit' ($note.journal -eq 'niveau.txt' -and (Test-Path $journal) -and (Get-Content $journal -Raw) -match 'Godot Engine')
        Verifier 'le niveau a pu ouvrir un deuxième programme' ((Get-Content $journal -Raw -Encoding UTF8) -match 'programme : ouvert')
    }
    Copy-Item (Join-Path $note.dossier '*.png'), (Join-Path $note.dossier 'niveau.txt') $Sortie -ErrorAction SilentlyContinue
}

# --- Le même niveau, dessiné comme les vrais. La machine de GitHub n'a pas de carte graphique : c'est lent,
# et un échec ici ne dit rien de l'ordinateur de Kévin.
if ($jeu) {
    # Un niveau tourne : choisir un autre départ l'ouvre tout de suite, à sa place.
    function Changer($depart) {
        $quitte = $script:jeu.ProcessId
        Cliquer $depart 'Button'
        $neuf = Le-Jeu 'Cabane.exe' 15 $quitte
        if (-not $neuf) { return $false }
        LaisserLaPlace $neuf; $script:jeu = $neuf
        [bool](Sa-Fenetre $neuf) -and [bool](Attendre { -not (Get-Process -Id $quitte -ErrorAction SilentlyContinue) } 20)
    }
    Cliquer 'Play' 'RadioButton'
    Dire "pour information : Direct3D 12 s'ouvre à la place du premier : $(Changer 'Avec Direct3D 12')"
    Start-Sleep 6; Photo 'direct3d'
    Qui-Travaille 'avec Direct3D 12'
    # La suite essaie Calque, pas la machine : le niveau léger revient.
    Verifier "choisir un autre départ l'ouvre à la place de celui qui tourne" (Changer 'La cabane')
}

# --- La fenêtre réduite, le niveau laisse l'ordinateur à ce qu'on fait pendant ce temps
[Win]::ShowWindow($fenetre, 6) | Out-Null; Start-Sleep 1
if ($jeu) {
    $part = Sa-Part $jeu.ProcessId
    Verifier 'la fenêtre réduite, le niveau ne dessine plus' ($part -lt 50) "$part % d'un cœur"
}
Qui-Travaille 'la fenêtre réduite'

# --- Un second lancement ramène la fenêtre déjà ouverte
$debut = Get-Date
$second = Start-Process $Programme -ArgumentList '--livrables', "`"$livrables`"", '--muet' -PassThru
Verifier 'un second lancement ne reste pas' ($second.WaitForExit(8000)) ("{0:0.0} s" -f ((Get-Date) - $debut).TotalSeconds)
Verifier 'il ramène la fenêtre déjà ouverte' ([bool](Attendre { [Win]::GetForegroundWindow() -eq $fenetre -and [Win]::Place($fenetre).D -gt 400 } 3))
if ($jeu) {
    $part = Sa-Part $jeu.ProcessId
    Verifier 'et le niveau redessine' ($part -gt 60) "$part % d'un cœur"
    Photo 'revenue'
}

# --- L'arrêt : le niveau ne survit pas à Calque, la phrase qu'on tapait, si
Cliquer 'Play' 'RadioButton'
Cliquer 'Your note' 'Edit'
Taper '^{END}{ENTER}Il manque une porte.'
if ($jeu) {
    # Par le bouton, comme une personne : Windows lui donne les lettres, puis le clic, dans cet ordre.
    Cliquer 'Close'
    Verifier 'Calque se ferme' ($calque.WaitForExit(8000))
    Start-Sleep 1
    Verifier 'le niveau se ferme avec lui' (-not (Get-Process -Id $jeu.ProcessId -ErrorAction SilentlyContinue))
}
if (-not $calque.HasExited) { $calque.Kill() }
$note = La-Note 'cabane' 'jouer'
Verifier 'la phrase tapée juste avant est gardée' ($note.texte -eq "Les colonnes sont trop hautes.`nIl manque une porte.") "« $($note.texte) »"

# --- Une nouvelle version, posée à côté des livrables
Copy-Item "$env:CALQUE_PROFIL\journal.txt" (Join-Path $Sortie 'journal-premier.txt')
$calque = Start-Process $Programme -ArgumentList '--livrables', "`"$livrables`"", '--sujet', 'cabane', '--vue', 'jouer' -PassThru
$fenetre = Attendre { LaFenetre $calque.Id } 30
[Win]::SetForegroundWindow($fenetre) | Out-Null; Start-Sleep 3; Photo 'note-retrouvee'
# Cette fois Calque n'est pas muet : une page s'entend tant qu'on la voit, et se tait quand on la quitte.
function Son { Select-String -Path "$env:CALQUE_PROFIL\journal.txt" -Pattern 'page: it (can be heard|goes quiet)' | Select-Object -Last 1 | ForEach-Object { $_.Matches[0].Groups[1].Value } }
# Les dossiers sont fermés à l'ouverture, sauf celui du sujet demandé.
Verifier 'un dossier est fermé quand Calque s''ouvre' ([bool](Trouver 'Musiques' 'ListItem') -and -not (Trouver 'La chanson' 'ListItem' 1))
Cliquer 'Musiques' 'ListItem'
Cliquer 'La chanson' 'ListItem'; Attendre { Page } 30 | Out-Null; Start-Sleep 1; $montree = Son
Cliquer 'La cabane'; Start-Sleep 1; $quittee = Son
Verifier "une page s'entend, puis se tait quand on la quitte" ($montree -eq 'can be heard' -and $quittee -eq 'goes quiet') "$montree, puis $quittee"
# Le même programme avec un octet de plus : Windows l'ouvre pareil, et ce n'est plus le même fichier.
$arrivee = Join-Path $Sortie 'Calque.exe'
Copy-Item $Programme $arrivee; $flux = [IO.File]::Open($arrivee, 'Append'); $flux.WriteByte(0); $flux.Close()
Verifier 'la nouvelle version se voit' ([bool](Trouver 'New version' '' 10)); Photo 'nouvelle-version'
Cliquer 'New version'
Verifier "l'ancienne se ferme" ($calque.WaitForExit(15000))
$releve = Attendre { Get-Process | Where-Object { $_.Path -eq $Programme } | Select-Object -First 1 } 10
$fenetre = if ($releve) { Attendre { LaFenetre $releve.Id } 20 }
Verifier 'la nouvelle prend sa place' ([bool]$fenetre -and (Get-Item $Programme).Length -eq (Get-Item $arrivee).Length)
Verifier "l'ancienne s'efface" ([bool](Attendre { -not (Test-Path (Join-Path (Split-Path $Programme) 'Calque-avant.exe')) } 10))
Start-Sleep 5; Photo 'releve'
Verifier 'il ne reste rien à remplacer' (-not (Trouver 'New version' '' 1))

# --- Les chantiers : ce qui sert un même but tient sur une ligne, et ce qui bouge est tout en haut
function Livrer($sujet, $chantier) {
    $ici = New-Item -ItemType Directory -Force (Join-Path $Sortie 'a-livrer')
    $json = [ordered]@{ sujet = $sujet; fil = 'Tools'; dossier = 'Combat'; a_regarder = @('Est-ce mieux ?'); vues = @(@{ vue = 'fiche'; texte = "# $sujet" }) }
    if ($chantier) { $json.chantier = $chantier }
    [IO.File]::WriteAllText("$ici\depot.json", ($json | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false))
    & $Programme --livrables $livrables --deposer $ici | Out-String
    Start-Sleep -Milliseconds 1100 # Deux livraisons n'arrivent pas dans la même seconde.
}
if ($fenetre) {
    [Win]::SetForegroundWindow($fenetre) | Out-Null
    $dit = Livrer 'Premier essai' ''
    Verifier 'un nouveau sujet sans chantier est refusé' ($dit -match '“chantier” is missing' -and -not (Test-Path "$livrables\premier-essai")) "`n$dit"
    foreach ($nom in 'Premier essai', 'Second essai') { Livrer $nom 'Un combat lisible' | Out-Null }
    Livrer 'Un autre plan' 'Un autre plan' | Out-Null
    $but = 'Un combat lisible, 2 subjects'
    Verifier '« Now » montre le chantier une fois, et dit combien attendent' ([bool](Trouver 'Un combat lisible, 2 to open' 'ListItem' 10)); Photo 'now'
    Verifier 'et dessous, une ligne par sujet pas encore ouvert' ([bool](Trouver 'Second essai, Un combat lisible' 'ListItem') -and [bool](Trouver 'Premier essai, Un combat lisible' 'ListItem'))
    Verifier 'un sujet seul y dit ce qu''il demande' ([bool](Trouver 'Un autre plan, Combat · 1 question for you' 'ListItem'))
    Cliquer 'Combat, 3 new' 'ListItem'; Cliquer "$but, 2 new" 'ListItem'; Start-Sleep 1; Photo 'chantier-ouvert'; Noms 'noms-chantier.txt'
    Verifier 'ouvert, il montre le dernier, et replie les étapes d''avant' ([bool](Trouver 'Second essai' 'ListItem') -and -not (Trouver 'Premier essai' 'ListItem' 1))
    Cliquer '1 earlier step, 1 new' 'Button'
    Verifier 'les étapes d''avant se déplient' ([bool](Trouver 'Premier essai' 'ListItem')); Photo 'etapes'
    $prise = Trouver 'Un autre plan' 'ListItem'; $la = Trouver "$but, 2 new" 'ListItem'
    if ($prise -and $la) { Glisser $prise.X $prise.Y $la.X $la.Y }
    Verifier 'un sujet glissé sur un chantier y entre' ([bool](Attendre { (Rangement).a_la_main.chantiers -contains 'un-autre-plan' } 3)); Photo 'glisse-dans-un-chantier'
    $dit = & $Programme --livrables $livrables --ranger 'Un autre plan' --chantier none | Out-String
    Verifier 'et un agent ne l''en sort pas' ($dit -match 'is in the workstream “Un combat lisible”') $dit.Trim()
    # Lâché sur la ligne du dossier, il n'est plus dans le chantier.
    $prise = Trouver 'Un autre plan' 'ListItem'; $la = Trouver 'Combat, 3 new' 'ListItem'
    if ($prise -and $la) { Glisser $prise.X $prise.Y $la.X $la.Y }
    Verifier 'glissé sur le dossier, il en sort' ([bool](Attendre { ((Rangement).chantiers | Where-Object nom -eq '').sujets -contains 'un-autre-plan' } 3))
    Clic-Droit "$but, 2 new" 'ListItem'; Cliquer 'Rename'; Start-Sleep 1; Photo 'renommer-un-chantier'; Taper 'Des combats lisibles pour tous{ENTER}'
    Verifier 'un chantier se renomme' ([bool](Attendre { (Rangement).chantiers.nom -contains 'Des combats lisibles pour tous' } 3)); Photo 'chantier-renomme'
    # Un clic tout en haut : le sujet s'ouvre, et sa ligne ne s'en va pas sous la souris.
    $nom = 'Premier essai, Des combats lisibles pour tous'; $avant = Trouver $nom 'ListItem'
    Cliquer $nom 'ListItem'; $apres = Trouver $nom 'ListItem'; Photo 'ouvert-d-en-haut'
    Verifier 'ouvert d''en haut, un sujet garde sa place sous la souris' ($avant -and $apres -and $avant.Y -eq $apres.Y -and [bool](Trouver 'Des combats lisibles pour tous, 1 to open' 'ListItem')) "de $($avant.Y) à $($apres.Y)"
    # La souris sortie de la liste, l'autre ouvert, il n'a plus à y être.
    Cliquer 'Second essai, Des combats lisibles pour tous' 'ListItem'
    $place = [Win]::Place($fenetre); [Win]::SetCursorPos([int]($place.D - 500), [int](($place.H + $place.B) / 2)) | Out-Null
    Verifier 'et s''en va quand on passe à autre chose' ([bool](Attendre { -not (Trouver $nom 'ListItem' 0) } 5)); Photo 'plus-rien-n-attend'
}
if ($releve) { $calque = $releve; $calque.CloseMainWindow() | Out-Null; $calque.WaitForExit(8000) | Out-Null }
if (-not $calque.HasExited) { $calque.Kill() }
Verifier 'Calque retient sa fenêtre' (Test-Path "$env:CALQUE_PROFIL\reglages.json")
Copy-Item "$env:CALQUE_PROFIL\*" $Sortie -ErrorAction SilentlyContinue
Remove-Item -Recurse -Force $livrables, $arrivee, (Join-Path $Sortie 'fils'), $env:CALQUE_PROFIL -ErrorAction SilentlyContinue
Dire "$rates essai(s) raté(s)"
exit $rates
