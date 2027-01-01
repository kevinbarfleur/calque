<#
Suit la personne qui reçoit Calque, et l'agent qui travaille sur son jeu, de l'installation à la réponse à une
note. Le jeu est un auto-battler en 2D (essais/combat). L'agent ne connaît que le message qu'on lui colle, puis
la skill : ses commandes sont prises dans le texte, mot pour mot.

Fait pour la machine de GitHub (.github/workflows/windows.yml) : il prend la souris et le clavier.
#>
param(
    [Parameter(Mandatory)] [string] $Installeur,
    [string] $Sortie = 'sortie',
    [string] $Godot = 'godot'
)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw "Cet essai prend la souris et le clavier : il ne tourne que sur la machine de GitHub." }

New-Item -ItemType Directory -Force $Sortie | Out-Null
$Sortie = (Resolve-Path $Sortie).Path
$Godot = (Resolve-Path $Godot).Path
# Un nom avec un accent et des espaces, comme il y en a partout.
$chez = (New-Item -ItemType Directory (Join-Path $env:TEMP 'Chez Zoé')).FullName
$projet = Join-Path $chez 'mon jeu'
$programme = Join-Path $chez 'Calque\Calque.exe'
$livrables = "$env:USERPROFILE\Calque\livrables"
Copy-Item -Recurse "$PSScriptRoot\combat" $projet
# L'agent n'a pas encore écrit la fiche du projet.
Remove-Item "$projet\CALQUE.md"
# Les modèles d'export de Godot, là où il les cherche.
$modeles = New-Item -ItemType Directory -Force "$env:APPDATA\Godot\export_templates\4.8.stable"
Copy-Item "$Godot\modele.exe" "$modeles\windows_release_x86_64.exe"

. "$PSScriptRoot\gestes.ps1"
$sans_marque = New-Object Text.UTF8Encoding $false

# Ce que fait l'agent : une commande dans Git Bash ou dans PowerShell, depuis le dossier du jeu.
function En-Bash($texte, $ici = $projet) {
    $fichier = Join-Path $env:TEMP 'commande.sh'
    Ecrire $fichier $texte.Replace("`r", '')
    Push-Location $ici
    try { (& 'C:\Program Files\Git\bin\bash.exe' -l $fichier.Replace('\', '/') | Out-String).Trim() } finally { Pop-Location }
}
function En-PowerShell($texte, $lequel = 'powershell') {
    $fichier = Join-Path $env:TEMP 'commande.ps1'
    [IO.File]::WriteAllText($fichier, $texte, (New-Object Text.UTF8Encoding $true))
    Push-Location $projet
    try { (& $lequel -NoProfile -ExecutionPolicy Bypass -File $fichier | Out-String).Trim() } finally { Pop-Location }
}
# Un exemple de la skill, comme il y est écrit.
function Exemple($fichier, $langue, $rang = 0) {
    $texte = [IO.File]::ReadAllText("$projet\.claude\skills\calque\$fichier").Replace("`r", '')
    [regex]::Matches($texte, '(?s)```' + $langue + '\n(.*?)```')[$rang].Groups[1].Value
}
function Ecrire($fichier, $texte) { [IO.File]::WriteAllText($fichier, $texte, $sans_marque) }

# --- La personne installe Calque, l'ouvre, et copie le message pour son agent
$pose = Start-Process (Resolve-Path $Installeur).Path '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/DIR=`"$chez\Calque`"" -PassThru -Wait
Verifier "Calque s'installe" ($pose.ExitCode -eq 0 -and (Test-Path $programme)) "code $($pose.ExitCode)"
$calque = Start-Process $programme -PassThru
$fenetre = Attendre { LaFenetre $calque.Id } 30
Verifier "la fenêtre s'ouvre" ([bool]$fenetre)
if (-not $fenetre) { Photo 'rien'; exit 1 }
[Win]::SetForegroundWindow($fenetre) | Out-Null; Start-Sleep 1; Photo 'accueil'; Noms 'noms-accueil.txt'
Cliquer 'Copy the message'; Photo 'message'
$message = [System.Windows.Forms.Clipboard]::GetText()
Verifier 'le message dit où trouver Calque, et quoi lui demander' ($message -match '%LOCALAPPDATA%\\Calque\\programme\.txt' -and $message -match '“--skill \.”') "`n$message"

# --- L'agent suit le message : il trouve le programme, et pose la skill. Puis il suit les commandes de la skill
$commande = '"$(cat "$LOCALAPPDATA/Calque/programme.txt")" --skill .'
$dit = En-Bash $commande
Verifier 'la skill se pose dans le projet' ((Test-Path "$projet\.claude\skills\calque\SKILL.md") -and (Test-Path "$projet\.agents\skills\calque\SKILL.md") -and $dit -match "CALQUE\.md, does not exist yet") "`n$dit"
foreach ($essai in @(, @('Git Bash', (En-Bash (Exemple 'SKILL.md' 'bash')))) + @('powershell', 'pwsh' | ForEach-Object { , @($_, (En-PowerShell (Exemple 'SKILL.md' 'powershell') $_)) })) {
    Verifier "$($essai[0]) : les commandes de la skill marchent" ($essai[1] -eq 'No note is waiting for a follow-up.') "« $($essai[1]) »"
}
$calque_sh = (Exemple 'SKILL.md' 'bash').Split("`n")[0]

# --- Il exporte le jeu, puis l'essaie sans fenêtre, comme jeu.md le dit
Copy-Item -Force "$projet\.claude\skills\calque\calque.gd" $projet
$livraison = "$env:TEMP\delivery"
$godot_sh = "godot() { '$Godot/Godot_v4.8-stable_win64_console.exe' `"`$@`" 2>&1; }`n".Replace('\', '/')
$debut = Get-Date
$dit = En-Bash ($godot_sh + (Exemple 'jeu.md' 'bash').Replace('Windows Desktop', 'Windows').Replace('MyGame', 'MonJeu'))
$exporte = (Test-Path "$livraison\jeu\MonJeu.exe") -and (Test-Path "$livraison\jeu\MonJeu.pck")
Verifier "l'export de la skill marche" $exporte ("en {0:0} s{1}" -f ((Get-Date) - $debut).TotalSeconds, $(if (-not $exporte) { "`n$dit" }))
$dit = En-Bash ($godot_sh + (Exemple 'jeu.md' 'bash' 1))
Verifier 'le jeu tourne sans fenêtre' ($dit -match 'Godot Engine' -and $dit -notmatch 'ERROR|WARNING') "`n$dit"

# --- Il écrit la fiche du projet, que la skill garde quand on la remet à jour
Copy-Item "$PSScriptRoot\combat\CALQUE.md" $projet
$dit = En-Bash $commande
Verifier 'remettre la skill à jour garde la fiche du projet' ($dit -match 'CALQUE\.md, is already written' -and (Get-FileHash "$projet\CALQUE.md").Hash -eq (Get-FileHash "$PSScriptRoot\combat\CALQUE.md").Hash) "`n$dit"

# --- Il dépose. Un dossier incomplet est refusé ; corrigé, il arrive dans la fenêtre
Copy-Item "$PSScriptRoot\livraison\*", "$projet\CALQUE.md" $livraison
# Sans carte graphique, cette machine a besoin qu'on lui dise comment dessiner.
$pilote = '"--rendering-driver", "opengl3_angle", "--"'
$json = [IO.File]::ReadAllText("$livraison\depot.json").Replace('["--"', "[$pilote")
$sujet = "Un auto-battler d'essai"
$cle = 'un-auto-battler-d-essai'
$range = "$livrables\$cle"
$deposer = "$calque_sh`n`"`$CALQUE`" --deposer `"`$TEMP/delivery`"; echo `"code `$?`""
Ecrire "$livraison\depot.json" $json.Replace('jeu/MonJeu.exe', 'jeu/Oubli.exe')
$dit = En-Bash $deposer
Verifier 'un dossier incomplet est refusé' ($dit -match 'To fix:' -and $dit -match '“jeu/Oubli\.exe” does not exist' -and $dit -match 'code 1$' -and -not (Test-Path $range)) "`n$dit"
Ecrire "$livraison\depot.json" $json
$dit = En-Bash $deposer
Verifier 'un dossier complet est déposé, et rangé dans la liste' ($dit -match 'Delivered: .*\\un-auto-battler-d-essai\\.*-tools' -and $dit -match 'in the folder “Combat”\.' -and $dit -match 'code 0$') "`n$dit"
Verifier 'le style des documents voyage avec lui' ([bool](Get-ChildItem "$range\*\calque\document.css"))
Verifier 'il arrive dans la liste, dans son dossier' ([bool](Trouver 'Combat, 1 new' 'ListItem' 10))
Verifier 'et tout en haut, avec sa question' ([bool](Trouver "$sujet, Combat · 1 question for you" 'ListItem'))
Verifier "et l'accueil le met en avant" ([bool](Trouver "Open `“$sujet`”" 'Button')); Start-Sleep 2; Photo 'l-accueil'; Noms 'noms-accueil-livre.txt'
# Un « Done » de trop se reprend.
Cliquer 'Done' 'Button'
Verifier 'fini, il quitte l''accueil' ([bool](Trouver 'Combat' 'ListItem') -and [bool](Trouver 'Undo' 'Button')); Photo 'fini'
Cliquer 'Undo' 'Button'
Verifier 'et il y revient' ([bool](Trouver 'Combat, 1 new' 'ListItem') -and [bool](Trouver "Open `“$sujet`”" 'Button'))

# --- L'agent amène Calque sur la page. Devant elle, il le propose seulement ; la fenêtre réduite, il y va
$montrer = "$calque_sh`n`"`$CALQUE`" --montrer `"$sujet`" --vue page"
$dit = En-Bash $montrer
Verifier 'il propose la vue, sans rien changer sous ses yeux' ([bool](Trouver 'Go there' '' 10) -and -not (Page)) "`n$dit"; Photo 'proposition'
Cliquer 'Go there'
Verifier "elle y va d'un clic" ([bool](Attendre { Page } 30))
Cliquer 'Text' 'RadioButton'; Start-Sleep 1
[Win]::ShowWindow($fenetre, 6) | Out-Null; Start-Sleep 1
En-Bash $montrer | Out-Null; Start-Sleep 4
Verifier 'réduit, il ne se rouvre pas tout seul' ([Win]::Place($fenetre).G -lt -1000)
[Win]::ShowWindow($fenetre, 9) | Out-Null
$page = Attendre { Page } 20
Verifier 'et il est sur la bonne vue quand elle revient' ([bool]$page)

# --- La personne regarde les nombres, la fiche, puis joue
Start-Sleep 3; Photo 'equilibrage'
# La part du fond de la page à l'écran : blanc en clair, presque noir en sombre. Le reste est l'image et les cartes.
function Fond-Clair { if ($p = Page) { [int](Part $p 0xff 0xff 0xff) } else { 0 } }
function Fond-Sombre { if ($p = Page) { [int](Part $p 0x13 0x13 0x16) } else { 0 } }
Verifier "la page d'équilibrage se montre, en clair" ($page -and (Fond-Clair) -gt 10) "$(Fond-Clair) % de blanc"
# Le même bouton passe de Windows au clair, puis au sombre, et revient.
Cliquer 'Colours: same as Windows'; Cliquer 'Colours: light'; Start-Sleep 1; Photo 'equilibrage-sombre'
Verifier 'elle passe en sombre avec Calque' ((Fond-Sombre) -gt 10 -and (Fond-Clair) -lt 10) "$(Fond-Sombre) % de noir, $(Fond-Clair) % de blanc"
Cliquer 'Colours: dark'; Start-Sleep 1
Verifier 'et revient en clair avec lui' ((Fond-Clair) -gt 10) "$(Fond-Clair) % de blanc"

# --- Elle touche une réponse dans la page : Calque l'écrit dans la note, et la page le dit
$question = 'Que fait-on de la nouvelle règle ?'
$reponse = "La garder, avec un coup d'archer plus faible"
Cliquer-Dans-La-Page $reponse; Start-Sleep 1; Photo 'reponse'; Noms 'noms-page.txt' (Page)
Verifier 'la page dit que sa réponse est notée' ([bool](Dans-La-Page "C’est enregistré dans ta note" 'Text' 10))
Verifier "la réponse s'écrit dans la note" ([bool](Trouver "Remove your answer: $question"))
# Elle se ravise dans la note : la page l'apprend aussi. Puis elle y revient.
Cliquer "Remove your answer: $question"
Verifier "retirée de la note, elle s'efface de la page" ([bool](Dans-La-Page 'En attendant' 'Text' 10))
Cliquer-Dans-La-Page $reponse
Verifier 'touchée de nouveau, elle revient' ([bool](Trouver "Remove your answer: $question"))
# Elle écrit sur un bloc de la page : sous la souris, il propose « Note », et le clavier passe dans la colonne.
$e = Dans-La-Page 'Add a note here' 'Button' 10
Verifier 'un bloc propose une note' ([bool]$e)
if ($e) {
    Cliquer-A $e.X $e.Y; Start-Sleep 1
    Taper 'Encore trop fort.'; Start-Sleep 1; Photo 'note-sur-un-bloc'
    $blocs = (La-Note $cle 'page').blocs
    Verifier 'ce qu''on y écrit va dans la note' ($blocs.Count -eq 1 -and $blocs[0].texte -eq 'Encore trop fort.' -and $blocs[0].extrait) "« $($blocs[0].extrait) »"
    Verifier 'le bloc porte son numéro' ([bool](Dans-La-Page 'Note 1:' 'Button' 10))
    Verifier 'et sa carte est dans la colonne' ([bool](Trouver 'Go to note 1'))
}
Cliquer 'Text' 'RadioButton'; Start-Sleep 1; Photo 'fiche'
Cliquer 'Play' 'RadioButton'; Start-Sleep 1; Cliquer 'Play' 'Button'
$jeu = Le-Jeu 'MonJeu.exe'
Verifier "le premier combat s'ouvre" ($jeu -and $jeu.CommandLine -match '--combat 1 .*--regle avant')
$vue = if ($jeu) { LaisserLaPlace $jeu; Sa-Fenetre $jeu }
Start-Sleep 5; Photo 'combat-1'
Verifier 'il se joue dans la fenêtre' ($vue -and [Win]::GetWindow($vue, 4) -eq $fenetre -and (DansLaFenetre $vue))

# --- Elle passe à un autre combat, et répond
Cliquer 'Quatre lames'
$autre = Le-Jeu 'MonJeu.exe' 20 $jeu.ProcessId
Verifier "un clic sur un autre combat l'ouvre à sa place" ($autre -and $autre.CommandLine -match '--combat 3 ')
$vue = if ($autre) { LaisserLaPlace $autre; Sa-Fenetre $autre }
Start-Sleep 6; Photo 'combat-3'
Cliquer 'Your note' 'Edit'
Taper 'Les lames tombent trop vite.'; Start-Sleep 1; Photo 'note'
$note = La-Note $cle 'jouer'
Verifier 'la note dit où en était le combat' ($note.texte -eq 'Les lames tombent trop vite.' -and $note.ou.ici -match '^combat 3, graine 7, à \d+ s') "« $($note.ou.ici) »"
$dites = (La-Note $cle 'page').reponses
Verifier 'celle de la page porte la réponse, mot pour mot' ($dites.Count -eq 1 -and $dites[0].question -eq $question -and $dites[0].reponse -eq $reponse) "« $($dites[0].reponse) »"

# --- Elle dit à son agent de lire ses notes. Il les lit, puis y répond par un nouveau dépôt
$dit = En-PowerShell (Exemple 'SKILL.md' 'powershell')
Verifier "l'agent lit la réponse" ($dit -match '^2 notes are waiting for a follow-up\.' -and $dit -match "$([regex]::Escape($question))\s+→ $([regex]::Escape($reponse))")
Verifier "l'agent lit la note" ($dit -match 'Les lames tombent trop vite\.' -and $dit -match 'The game said “combat 3, graine 7') "`n$dit"
# Pendant ce temps, elle a réduit la fenêtre. Quand elle la rouvre, elle est sur l'accueil, et la suite l'y attend.
[Win]::ShowWindow($fenetre, 6) | Out-Null; Start-Sleep 1
$dit = En-Bash "$deposer && `"`$CALQUE`" --notes"
Verifier "une suite déposée, plus aucune note n'attend" ($dit -match 'No note is waiting for a follow-up') "`n$dit"
$exe = Get-ChildItem "$range\*\jeu\MonJeu.exe" | Select-Object -First 1
$noms = if ($exe) { @(fsutil hardlink list $exe.FullName).Count }
Verifier "le même programme livré deux fois n'est gardé qu'une fois" ($noms -eq 2) "$noms noms pour un fichier"

Start-Sleep 4
Verifier 'une livraison ne rouvre pas la fenêtre réduite' ([Win]::Place($fenetre).G -lt -1000)
[Win]::ShowWindow($fenetre, 9) | Out-Null; Start-Sleep 2; Photo 'retour-a-l-accueil'; Noms 'noms-retour.txt'
Verifier "elle la rouvre sur l'accueil, avec la suite" ([bool](Trouver "Open `“$sujet`”" 'Button'))
Verifier "et peut revenir d'où elle vient" ([bool](Trouver "Back to `“$sujet`”"))
Verifier 'le jeu se cache pendant ce temps' ($vue -and -not [Win]::IsWindowVisible($vue))

# --- Le jeu sans l'exporter, avec un éditeur de Godot : le plus ancien dont Calque ouvre les jeux
$ancien = 'Godot_v4.4-stable_win64.exe'
$chantier = New-Item -ItemType Directory -Force "$env:TEMP\chantier"
Ecrire "$chantier\depot.json" ('{ "sujet": "Le chantier", "chantier": "Jouer sans export", "fil": "Tools", "vues": [ { "vue": "jouer", "programme": "EDITEUR", "projet": "PROJET", "arguments": [PILOTE, "--combat", "2"] } ] }'.
    Replace('EDITEUR', "$Godot\$ancien".Replace('\', '/')).Replace('PROJET', $projet.Replace('\', '/')).Replace('PILOTE', $pilote))
$dit = En-Bash "$calque_sh`n`"`$CALQUE`" --deposer `"`$TEMP/chantier`""
Verifier 'un projet se dépose sans export' ($dit -match 'Delivered: ' -and $dit -match 'the list has folders, and this subject is in none of them') "`n$dit"
# L'agent a oublié de dire où le ranger. Il se rattrape, et la liste le suit.
$dit = En-Bash "$calque_sh`n`"`$CALQUE`" --ranger `"Le chantier`" --dossier Combat && `"`$CALQUE`" --rangement"
Verifier "l'agent range la liste" ($dit -match "(?s)`“Combat`”\s+- Le chantier .*- Un auto-battler d'essai " -and $dit -notmatch 'No folder') "`n$dit"
if (Trouver 'Le chantier' 'ListItem' 10) {
    Cliquer 'Le chantier' 'ListItem'; Start-Sleep 1; Cliquer 'Play' 'Button'
    $jeu = Le-Jeu $ancien
    $vue = if ($jeu) { LaisserLaPlace $jeu; Sa-Fenetre $jeu }
    Start-Sleep 5; Photo 'sans-export'
    Verifier 'et se joue dans la fenêtre, avec Godot 4.4' ($vue -and [Win]::GetWindow($vue, 4) -eq $fenetre -and (DansLaFenetre $vue)) $(if ($jeu) { $jeu.CommandLine })
}

# --- La photo d'une page, comme depot.md le dit : en clair puis en sombre, à deux largeurs
Copy-Item -Recurse "$projet\.claude\skills\calque\document" "$livraison\calque"
$dit = En-Bash (Exemple 'depot.md' 'bash').Replace('index.html', 'equilibrage.html') $livraison
$fonds = @{ clair = 'ffffffff'; sombre = 'ff131316' }
$nom = @{ clair = 'light'; sombre = 'dark' }
foreach ($ton in 'clair', 'sombre') {
    foreach ($large in 852, 1280) {
        $photo = "$livraison\.view-$($nom[$ton])-$large.png"
        $image = if (Test-Path $photo) { [System.Drawing.Bitmap]::FromFile($photo) }
        # Le bord gauche de la page, à côté de tout le reste, ne montre que son fond.
        $bord = if ($image) { $image.GetPixel(4, 700).Name }
        Verifier "Edge photographie la page sans fenêtre, en $ton, à $large" ($image -and $image.Width -eq $large -and $bord -eq $fonds[$ton]) $(if ($image) { "$($image.Width) x $($image.Height), fond $bord" } else { "`n$dit" })
        if ($image) { $image.Dispose(); Copy-Item $photo (Join-Path $Sortie "page-par-edge-$ton-$large.png") }
    }
}

# --- La suite de l'agent repart sans réponse. Puis le style change : la page déjà livrée le prend à la réouverture
Cliquer $sujet 'ListItem'; Start-Sleep 1; Cliquer 'Page' 'RadioButton'
Verifier 'un nouveau dépôt repose la question' ([bool](Dans-La-Page 'En attendant' 'Text')); Photo 'suite'
$place = [Win]::Place($fenetre)
$calque.CloseMainWindow() | Out-Null
Verifier 'Calque se ferme' ($calque.WaitForExit(8000))
if (-not $calque.HasExited) { $calque.Kill() }

# --- Calque fermé, l'agent l'appelle : il s'ouvre réduit, sans rien prendre à personne
$devant = [Win]::GetForegroundWindow(); $debut = Get-Date
$dit = En-Bash "$calque_sh`n`"`$CALQUE`" --accueil; echo `"code `$?`""
$duree = ((Get-Date) - $debut).TotalSeconds
Verifier "la commande rend la main tout de suite" ($dit -match 'Calque was closed' -and $dit -match 'code 0$' -and $duree -lt 8) ("en {0:0.0} s : {1}" -f $duree, $dit)
$calque = Attendre { Get-Process Calque -ErrorAction SilentlyContinue | Where-Object Path -eq $programme | Select-Object -First 1 } 10
$fenetre = if ($calque) { Attendre { [Win]::Fenetres($calque.Id) | Where-Object { [Win]::IsWindowVisible($_) -and [Win]::Place($_).G -lt -1000 } | Select-Object -First 1 } 30 }
Start-Sleep 3; Photo 'ouvert-reduit'
Verifier "il s'ouvre réduit" ($fenetre -and [Win]::Place($fenetre).G -lt -1000)
Verifier 'sans passer devant' ($fenetre -and [Win]::GetForegroundWindow() -ne $fenetre) "devant : $devant, puis $([Win]::GetForegroundWindow())"
if ($fenetre) {
    [Win]::ShowWindow($fenetre, 9) | Out-Null; Start-Sleep 3; Photo 'rouvert'
    $la = [Win]::Place($fenetre)
    Verifier 'elle le rouvre à sa place, à sa taille' (($la.G, $la.H, $la.D, $la.B -join ' ') -eq ($place.G, $place.H, $place.D, $place.B -join ' ')) "$($la.G),$($la.H) $($la.D),$($la.B), avant $($place.G),$($place.H) $($place.D),$($place.B)"
    # Un titre n'a pas de nom pour Windows. Mais seul l'accueil redit un livrable à droite de la liste.
    $redit = Attendre {
        $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $sujet
        [System.Windows.Automation.AutomationElement]::FromHandle($fenetre).FindAll([System.Windows.Automation.TreeScope]::Descendants, $c) |
            Where-Object { $_.Current.BoundingRectangle.X -gt $la.G + 340 } | Select-Object -First 1
    } 10
    Noms 'noms-rouvert.txt'
    Verifier "sur l'accueil" ([bool]$redit)
    Verifier 'ce qu''on a ouvert y reste en grand' ([bool](Trouver "Open `“$sujet`”" 'Button') -and [bool](Trouver "Open `“Le chantier`”" 'Button') -and [bool](Trouver 'Combat' 'ListItem'))
}
if ($calque) { $calque.CloseMainWindow() | Out-Null; $calque.WaitForExit(8000) | Out-Null; if (-not $calque.HasExited) { $calque.Kill() } }
$feuille = (Get-ChildItem "$range\*\calque\document.css" | Select-Object -Last 1).FullName
# Un style plus récent que celui de ce Calque : il le laisse en place, comme il le doit.
Ecrire $feuille (([IO.File]::ReadAllText($feuille) -replace 'numéro \d+', 'numéro 9999') + "`nbody { background: #1e6b3a !important }`n")
$calque = Start-Process $programme -ArgumentList '--sujet', $cle, '--vue', 'page' -PassThru
$fenetre = Attendre { LaFenetre $calque.Id } 30
[Win]::SetForegroundWindow($fenetre) | Out-Null
$vert = Attendre { if ($p = Page) { $part = [int](Part $p 0x1e 0x6b 0x3a); if ($part -gt 10) { $part } } } 30
Verifier 'le nouveau style se voit, pas celui que le moteur de pages aurait gardé' ([bool]$vert) "$vert % de vert"; Photo 'style-change'

# --- La fin
$calque.CloseMainWindow() | Out-Null
$calque.WaitForExit(8000) | Out-Null
if (-not $calque.HasExited) { $calque.Kill() }
Copy-Item "$env:LOCALAPPDATA\Calque\journal.txt" $Sortie -ErrorAction SilentlyContinue
Copy-Item -Recurse "$range\retours", "$livrables\dossiers.json" $Sortie -ErrorAction SilentlyContinue
Dire "$rates essai(s) raté(s)"
exit $rates
