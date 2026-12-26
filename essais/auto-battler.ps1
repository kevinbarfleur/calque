<#
Suit la personne qui reçoit Calque, et l'agent qui travaille sur son jeu, du dossier reçu à la réponse à un
avis. Le jeu est un auto-battler en 2D (essais/combat). L'agent ne connaît que la skill : ses commandes sont
prises dans le texte, mot pour mot.

Fait pour la machine de GitHub (.github/workflows/windows.yml) : il prend la souris et le clavier.
#>
param(
    [Parameter(Mandatory)] [string] $Programme,
    [string] $Sortie = 'sortie',
    [string] $Godot = 'godot'
)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw "Cet essai prend la souris et le clavier : il ne tourne que sur la machine de GitHub." }

New-Item -ItemType Directory -Force $Sortie | Out-Null
$Sortie = (Resolve-Path $Sortie).Path
$Godot = (Resolve-Path $Godot).Path
# Un nom avec un accent et des espaces, comme il y en a partout.
$chez = Join-Path $env:TEMP 'Chez Zoé'
$projet = Join-Path $chez 'mon jeu'
Copy-Item -Recurse (Split-Path (Resolve-Path $Programme).Path) (New-Item -ItemType Directory $chez).FullName
Rename-Item (Join-Path $chez (Split-Path -Leaf (Split-Path (Resolve-Path $Programme).Path))) 'Calque'
Copy-Item -Recurse "$PSScriptRoot\combat" $projet
# L'agent n'a pas encore écrit la fiche du projet.
Remove-Item "$projet\CALQUE.md"
# Les modèles d'export de Godot, là où il les cherche.
$modeles = New-Item -ItemType Directory -Force "$env:APPDATA\Godot\export_templates\4.8.stable"
Copy-Item "$Godot\modele.exe" "$modeles\windows_release_x86_64.exe"

. "$PSScriptRoot\gestes.ps1"
[Console]::OutputEncoding = [Text.Encoding]::UTF8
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

# --- La personne ouvre Calque pour la première fois, et copie la consigne
$calque = Start-Process "$chez\Calque\Calque.exe" -PassThru
$fenetre = Attendre { LaFenetre $calque.Id } 30
Verifier "la fenêtre s'ouvre" ([bool]$fenetre)
if (-not $fenetre) { Photo 'rien'; exit 1 }
[Win]::SetForegroundWindow($fenetre) | Out-Null; Start-Sleep 1; Photo 'accueil'; Noms 'noms-accueil.txt'
Cliquer 'Copier la consigne'; Photo 'consigne'
$consigne = [System.Windows.Forms.Clipboard]::GetText()
$commande = ($consigne -split "`n")[-1].Trim()
Verifier 'la consigne donne la commande' ($commande -eq "`"$chez\Calque\Calque.exe`" --skill .") "`n$consigne"

# --- L'agent pose la skill, puis suit ses commandes
$dit = En-Bash $commande
Verifier 'la skill se pose dans le projet' ((Test-Path "$projet\.claude\skills\calque\SKILL.md") -and $dit -match 'écris la fiche du projet, CALQUE.md') "`n$dit"
foreach ($essai in @(, @('Git Bash', (En-Bash (Exemple 'SKILL.md' 'bash')))) + @('powershell', 'pwsh' | ForEach-Object { , @($_, (En-PowerShell (Exemple 'SKILL.md' 'powershell') $_)) })) {
    Verifier "$($essai[0]) : les commandes de la skill marchent" ($essai[1] -eq "Aucun avis n'attend de suite.") "« $($essai[1]) »"
}
$calque_sh = (Exemple 'SKILL.md' 'bash').Split("`n")[0]

# --- Il exporte le jeu, puis l'essaie sans fenêtre, comme jeu.md le dit
Copy-Item -Force "$projet\.claude\skills\calque\calque.gd" $projet
$livraison = "$env:TEMP\livraison"
$godot_sh = "godot() { '$Godot/Godot_v4.8-stable_win64_console.exe' `"`$@`" 2>&1; }`n".Replace('\', '/')
$debut = Get-Date
$dit = En-Bash ($godot_sh + (Exemple 'jeu.md' 'bash').Replace('Windows Desktop', 'Windows'))
$exporte = (Test-Path "$livraison\jeu\MonJeu.exe") -and (Test-Path "$livraison\jeu\MonJeu.pck")
Verifier "l'export de la skill marche" $exporte ("en {0:0} s{1}" -f ((Get-Date) - $debut).TotalSeconds, $(if (-not $exporte) { "`n$dit" }))
$dit = En-Bash ($godot_sh + (Exemple 'jeu.md' 'bash' 1))
Verifier 'le jeu tourne sans fenêtre' ($dit -match 'Godot Engine' -and $dit -notmatch 'ERROR|WARNING') "`n$dit"

# --- Il écrit la fiche du projet, que la skill garde quand on la remet à jour
Copy-Item "$PSScriptRoot\combat\CALQUE.md" $projet
$dit = En-Bash $commande
Verifier 'remettre la skill à jour garde la fiche du projet' ($dit -match 'CALQUE.md, est déjà écrite' -and (Get-FileHash "$projet\CALQUE.md").Hash -eq (Get-FileHash "$PSScriptRoot\combat\CALQUE.md").Hash) "`n$dit"

# --- Il dépose. Un dossier incomplet est refusé ; corrigé, il arrive dans la fenêtre
Copy-Item "$PSScriptRoot\livraison\*", "$projet\CALQUE.md" $livraison
# Sans carte graphique, cette machine a besoin qu'on lui dise comment dessiner.
$pilote = '"--rendering-driver", "opengl3_angle", "--"'
$json = [IO.File]::ReadAllText("$livraison\depot.json").Replace('["--"', "[$pilote")
$sujet = "Un auto-battler d'essai"
$range = "$chez\Calque\livrables\un-auto-battler-d-essai"
$deposer = "$calque_sh`n`"`$CALQUE`" --deposer `"`$TEMP/livraison`"; echo `"code `$?`""
Ecrire "$livraison\depot.json" $json.Replace('jeu/MonJeu.exe', 'jeu/Oubli.exe')
$dit = En-Bash $deposer
Verifier 'un dossier incomplet est refusé' ($dit -match 'À corriger' -and $dit -match "« jeu/Oubli.exe » n'existe pas" -and $dit -match 'code 1$' -and -not (Test-Path $range)) "`n$dit"
Ecrire "$livraison\depot.json" $json
$dit = En-Bash $deposer
Verifier 'un dossier complet est déposé' ($dit -match 'Déposé : .*\\un-auto-battler-d-essai\\.*-tools' -and $dit -match 'code 0$') "`n$dit"
Verifier 'le style des documents voyage avec lui' ([bool](Get-ChildItem "$range\*\calque\document.css"))
Verifier 'il arrive dans la fenêtre' ([bool](Trouver $sujet '' 10)); Start-Sleep 1; Photo 'le-sujet'; Noms 'noms-sujet.txt'

# --- La personne regarde les nombres, la fiche, puis joue
Cliquer 'Page' 'RadioButton'
$page = Attendre { Page } 30
Start-Sleep 3; Photo 'equilibrage'
# La part du fond de la page à l'écran : blanc en clair, presque noir en sombre. Le reste est l'image et les cartes.
function Fond-Clair { if ($p = Page) { [int](Part $p 0xff 0xff 0xff) } else { 0 } }
function Fond-Sombre { if ($p = Page) { [int](Part $p 0x13 0x13 0x16) } else { 0 } }
Verifier "la page d'équilibrage se montre, en clair" ($page -and (Fond-Clair) -gt 10) "$(Fond-Clair) % de blanc"
Cliquer 'Sombre'; Start-Sleep 1; Photo 'equilibrage-sombre'
Verifier 'elle passe en sombre avec Calque' ((Fond-Sombre) -gt 10 -and (Fond-Clair) -lt 10) "$(Fond-Sombre) % de noir, $(Fond-Clair) % de blanc"
Cliquer 'Comme Windows'; Start-Sleep 1
Verifier 'et revient en clair avec lui' ((Fond-Clair) -gt 10) "$(Fond-Clair) % de blanc"

# --- Elle touche une réponse dans la page : Calque la note dans l'avis, et la page le dit
$question = 'Que fait-on de la nouvelle règle ?'
$reponse = "La garder, avec un coup d'archer plus faible"
Cliquer-Dans-La-Page $reponse; Start-Sleep 1; Photo 'reponse'; Noms 'noms-page.txt' (Page)
Verifier 'la page dit que sa réponse est notée' ([bool](Dans-La-Page "C’est noté dans ton avis" 'Text' 10))
Verifier "la réponse s'écrit dans l'avis" ([bool](Trouver "Retirer ta réponse : $question"))
# Elle se ravise dans l'avis : la page l'apprend aussi. Puis elle y revient.
Cliquer "Retirer ta réponse : $question"
Verifier "retirée de l'avis, elle s'efface de la page" ([bool](Dans-La-Page 'En attendant' 'Text' 10))
Cliquer-Dans-La-Page $reponse
Verifier 'touchée de nouveau, elle revient' ([bool](Trouver "Retirer ta réponse : $question"))
Cliquer 'Fiche' 'RadioButton'; Start-Sleep 1; Photo 'fiche'
Cliquer 'Jouer' 'RadioButton'; Start-Sleep 1; Cliquer 'Jouer' 'Button'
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
Cliquer 'Ton avis' 'Edit'
[System.Windows.Forms.SendKeys]::SendWait('Les lames tombent trop vite.'); Start-Sleep 1
Cliquer 'Envoyer à Tools'; Start-Sleep 1; Photo 'avis'
$retour = Get-ChildItem "$range\retours\*\retour.json" -ErrorAction SilentlyContinue | Select-Object -First 1
$json = if ($retour) { Get-Content $retour.FullName -Raw -Encoding UTF8 | ConvertFrom-Json }
Verifier "l'avis dit où en était le combat" ($json.ou.ici -match '^combat 3, graine 7, à \d+ s') "« $($json.ou.ici) »"
Verifier "l'avis porte la réponse, mot pour mot" ($json.reponses.Count -eq 1 -and $json.reponses[0].question -eq $question -and $json.reponses[0].reponse -eq $reponse) "« $($json.reponses[0].reponse) »"
Cliquer 'Page' 'RadioButton'
Verifier 'la page dit que sa réponse est partie' ([bool](Dans-La-Page 'Ta réponse est partie' 'Text' 10)); Photo 'reponse-partie'

# --- L'agent lit l'avis, puis y répond par un nouveau dépôt
$dit = En-PowerShell (Exemple 'SKILL.md' 'powershell')
Verifier "l'agent lit la réponse" ($dit -match "$([regex]::Escape($question))\s+→ $([regex]::Escape($reponse))")
Verifier "l'agent lit l'avis" ($dit -match 'Les lames tombent trop vite\.' -and $dit -match 'Le jeu disait « combat 3, graine 7') "`n$dit"
$dit = En-Bash "$deposer && `"`$CALQUE`" --avis"
Verifier "une suite déposée, l'avis n'attend plus" ($dit -match "Aucun avis n'attend de suite") "`n$dit"
$exe = Get-ChildItem "$range\*\jeu\MonJeu.exe" | Select-Object -First 1
$noms = if ($exe) { @(fsutil hardlink list $exe.FullName).Count }
Verifier "le même programme livré deux fois n'est gardé qu'une fois" ($noms -eq 2) "$noms noms pour un fichier"

# --- Le jeu sans l'exporter, avec un éditeur de Godot : le plus ancien dont Calque ouvre les jeux
$ancien = 'Godot_v4.4-stable_win64.exe'
$chantier = New-Item -ItemType Directory -Force "$env:TEMP\chantier"
Ecrire "$chantier\depot.json" ('{ "sujet": "Le chantier", "fil": "Tools", "vues": [ { "vue": "jouer", "programme": "EDITEUR", "projet": "PROJET", "arguments": [PILOTE, "--combat", "2"] } ] }'.
    Replace('EDITEUR', "$Godot\$ancien".Replace('\', '/')).Replace('PROJET', $projet.Replace('\', '/')).Replace('PILOTE', $pilote))
$dit = En-Bash "$calque_sh`n`"`$CALQUE`" --deposer `"`$TEMP/chantier`""
Verifier 'un projet se dépose sans export' ($dit -match 'Déposé : ') "`n$dit"
if (Trouver 'Le chantier' '' 10) {
    Cliquer 'Le chantier'; Start-Sleep 1; Cliquer 'Jouer' 'Button'
    $jeu = Le-Jeu $ancien
    $vue = if ($jeu) { LaisserLaPlace $jeu; Sa-Fenetre $jeu }
    Start-Sleep 5; Photo 'sans-export'
    Verifier 'et se joue dans la fenêtre, avec Godot 4.4' ($vue -and [Win]::GetWindow($vue, 4) -eq $fenetre -and (DansLaFenetre $vue)) $(if ($jeu) { $jeu.CommandLine })
}

# --- La photo d'une page, comme depot.md le dit : en clair puis en sombre, à deux largeurs
Copy-Item -Recurse "$projet\.claude\skills\calque\document" "$livraison\calque"
$dit = En-Bash (Exemple 'depot.md' 'bash').Replace('index.html', 'equilibrage.html') $livraison
$fonds = @{ clair = 'ffffffff'; sombre = 'ff131316' }
foreach ($ton in 'clair', 'sombre') {
    foreach ($large in 852, 1280) {
        $photo = "$livraison\.vue-$ton-$large.png"
        $image = if (Test-Path $photo) { [System.Drawing.Bitmap]::FromFile($photo) }
        # Le bord gauche de la page, à côté de tout le reste, ne montre que son fond.
        $bord = if ($image) { $image.GetPixel(4, 700).Name }
        Verifier "Edge photographie la page sans fenêtre, en $ton, à $large" ($image -and $image.Width -eq $large -and $bord -eq $fonds[$ton]) $(if ($image) { "$($image.Width) x $($image.Height), fond $bord" } else { "`n$dit" })
        if ($image) { $image.Dispose(); Copy-Item $photo (Join-Path $Sortie "page-par-edge-$ton-$large.png") }
    }
}

# --- La suite de l'agent repart sans réponse. Puis le style change : la page déjà livrée le prend à la réouverture
Cliquer $sujet; Start-Sleep 1; Cliquer 'Page' 'RadioButton'
Verifier 'un nouveau dépôt repose la question' ([bool](Dans-La-Page 'En attendant' 'Text')); Photo 'suite'
$calque.CloseMainWindow() | Out-Null
Verifier 'Calque se ferme' ($calque.WaitForExit(8000))
if (-not $calque.HasExited) { $calque.Kill() }
$feuille = (Get-ChildItem "$range\*\calque\document.css" | Select-Object -Last 1).FullName
# Un style plus récent que celui de ce Calque : il le laisse en place, comme il le doit.
Ecrire $feuille (([IO.File]::ReadAllText($feuille) -replace 'numéro \d+', 'numéro 9999') + "`nbody { background: #1e6b3a !important }`n")
$calque = Start-Process "$chez\Calque\Calque.exe" -ArgumentList '--sujet', 'un-auto-battler-d-essai', '--vue', 'page' -PassThru
$fenetre = Attendre { LaFenetre $calque.Id } 30
[Win]::SetForegroundWindow($fenetre) | Out-Null
$vert = Attendre { if ($p = Page) { $part = [int](Part $p 0x1e 0x6b 0x3a); if ($part -gt 10) { $part } } } 30
Verifier 'le nouveau style se voit, pas celui que le moteur de pages aurait gardé' ([bool]$vert) "$vert % de vert"; Photo 'style-change'

# --- La fin
$calque.CloseMainWindow() | Out-Null
$calque.WaitForExit(8000) | Out-Null
if (-not $calque.HasExited) { $calque.Kill() }
Copy-Item "$env:LOCALAPPDATA\Calque\journal.txt" $Sortie -ErrorAction SilentlyContinue
Copy-Item -Recurse "$range\retours" $Sortie -ErrorAction SilentlyContinue
Dire "$rates essai(s) raté(s)"
exit $rates
