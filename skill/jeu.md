# Un jeu dans la fenêtre de Calque

La vue `jouer` lance un jeu Godot à l'intérieur de Calque. Le jeu n'a rien à prévoir pour s'ouvrir. Quelques lignes suffisent ensuite pour qu'il se juge bien : un départ par situation, et des mots pour dire où on en est.

## Le préparer

Il faut Godot 4.4 ou plus récent : les versions d'avant ne savent pas s'ouvrir dans une autre fenêtre.

**L'exporter pour Windows**, sans ouvrir l'éditeur :

```bash
LIVRAISON="$TEMP/livraison"
mkdir -p "$LIVRAISON/jeu"
godot --headless --path . --export-release "Windows Desktop" "$LIVRAISON/jeu/MonJeu.exe"
```

Le dossier est hors du projet : Godot importerait ce qu'on y met. Le nom entre guillemets est celui du préréglage, dans `export_presets.cfg`. S'il n'y en a pas pour Windows, ajoutes-en un, avec `embed_pck=false` : le programme et ses données restent alors dans deux fichiers, et d'une livraison à l'autre Calque ne garde qu'une fois ce qui n'a pas changé. L'export demande les modèles d'export de cette version de Godot, dans `%APPDATA%\Godot\export_templates`.

```json
{ "vue": "jouer", "elements": [
  { "titre": "Le mur et les archers", "texte": "Les archers visent maintenant le plus faible.",
    "programme": "jeu/MonJeu.exe", "arguments": ["--", "--combat", "1", "--graine", "7"], "affiche": "mur.jpg" },
  { "titre": "Deux soigneurs", "programme": "jeu/MonJeu.exe", "arguments": ["--", "--combat", "2", "--graine", "7"] } ] }
```

**Sans export**, pour un essai rapide, avec l'éditeur Godot et le dossier du projet :

```json
{ "vue": "jouer", "programme": "D:/Godot/Godot_v4.8-stable_win64.exe", "projet": "D:/jeux/mon-jeu", "arguments": ["--", "--combat", "1"] }
```

Calque montre alors le projet tel qu'il est au moment où l'on joue, chantier compris. Pour un travail à juger, exporte : le dépôt reste tel que tu l'as livré.

- `programme` : un chemin dans le dossier du dépôt, ou un chemin complet. Une liste est permise : le premier qui existe est lancé. `%LOCALAPPDATA%` et les autres variables de Windows sont comprises.
- `arguments` : ceux de Godot d'abord, puis `--`, puis ceux du jeu.
- `affiche` : une image montrée avant de jouer, en 1920 × 1080 de préférence.

## Un départ par situation

Chaque élément de la vue est un bouton. C'est ce qui fait la différence entre « lance une partie et débrouille-toi pour arriver à la vague 8 » et « appuie ici, regarde la vague 8 ». Le jeu lit ses arguments au départ :

```gdscript
func _ready() -> void:
	var mots := OS.get_cmdline_user_args()
	var rang := mots.find("--combat")
	if rang >= 0 and rang + 1 < mots.size():
		commencer_le_combat(int(mots[rang + 1]))
```

- **Une situation se rejoue à l'identique.** Donne une graine au hasard (`RandomNumberGenerator.seed`), et écris-la dans les arguments. Sans ça, la personne ne juge pas ce que tu as vu.
- **Trois à cinq boutons**, chacun nommé par ce qu'on y voit, pas par son numéro.
- **Avant et après** : quand une règle change, un bouton pour chacune, sur la même situation.
- **Ces départs font partie du jeu.** Quand il change de programme, de scène de départ ou de façon de s'ouvrir, ils changent avec lui, le jour même. Sinon, plus rien ne se joue dans Calque, et personne ne s'en aperçoit.
- Des boutons dans le jeu pour aller plus vite, mettre en pause ou recommencer aident beaucoup à juger un combat qui se joue tout seul.

## Dire où on en est

Copie [calque.gd](calque.gd) dans le projet, et ajoute-le aux chargements automatiques sous le nom `Calque` :

```ini
[autoload]

Calque="*res://calque.gd"
```

Le script ne fait rien quand le jeu est lancé sans Calque : il peut rester dans le projet.

**Un jeu sans personnage à suivre** (auto-battler, cartes, stratégie, menus) dit où il en est, dans ses mots, chaque fois que ça change :

```gdscript
Calque.dire("manche 5, combat 2, graine 7, à 14 s")
```

Sa note dit alors où la personne en était en l'écrivant, « Le jeu disait « manche 5, combat 2, graine 7, à 14 s » », et chaque photo porte les mots du moment où elle a été prise. Mets-y ce qu'il te faut pour retrouver la même image : la situation, la graine, le temps, l'équipe.

**Un jeu où l'on se promène**, en 2D ou en 3D, n'a rien à écrire. Calque trouve le personnage (le `CharacterBody2D` ou `CharacterBody3D` qui porte la caméra ; sinon, `Calque.suivre(noeud)`), le montre sur la vue `carte`, et l'y emmène quand on choisit un lieu. Il faut que la carte et le jeu comptent pareil : voir `repere` dans [depot.md](depot.md). Vers un lieu qui n'existe pas encore dans le jeu, le personnage reste où il est, et le jeu l'écrit à l'écran.

Pendant que la personne regarde une autre vue, ou que la fenêtre de Calque est réduite, le jeu ne dessine plus et se tait, mais il continue. S'il se joue tout seul, mets-le en pause, pour qu'elle ne rate rien :

```gdscript
Calque.montre.connect(func(oui: bool) -> void: get_tree().paused = not oui)
```

En C#, le même script s'appelle ainsi : `GetNode("/root/Calque").Call("dire", "manche 5");`.

## Dans la fenêtre

- Calque lance `<programme> --wid <fenêtre> --windowed --position <x>,<y> --resolution <L>x<H> --print-fps`, puis tes arguments.
- La zone est presque carrée quand Calque s'ouvre, environ 850 × 835, et plus large en plein écran, environ 1280 × 990 sur un écran de 1920. Le jeu doit accepter de changer de taille : en 2D, l'étirement `canvas_items` avec l'aspect `expand` ou `keep` suffit. Vérifie que rien d'important ne sort de l'image dans la plus petite.
- Le jeu ne demande pas le plein écran lui-même.
- Ctrl + Tab, Ctrl + P et Maj + Échap appartiennent à Calque : changer de vue, prendre une photo, rendre le clavier.
- Si le jeu prend la souris, Échap la rend au lieu de quitter, et un clic la reprend. Il ne la rend pas de lui-même quand la fenêtre perd le clavier : Ctrl + Tab ramène au jeu, qui doit la retrouver sans clic.
- Une ouverture de plus de deux secondes montre qu'elle avance.
- Calque affiche les images par seconde à côté du jeu, et les joint à la note.

## L'essayer sans ouvrir de fenêtre

```bash
godot --headless --path . --fixed-fps 60 --quit-after 1200 -- --combat 1 --graine 7
```

Vingt secondes de jeu y passent en un instant. Fais-le pour chaque bouton, et cherche `ERROR` et `WARNING` dans ce qu'il écrit. Un jeu dont les règles tournent sans image sait aussi se jouer mille fois tout seul : c'est de là que viennent les nombres d'une page d'équilibrage.

Sans fenêtre, Godot ne dessine rien : ce que tu as vérifié ainsi est la règle, pas l'image. Dis-le.
