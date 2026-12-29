# Le dossier à déposer

Un dépôt est un dossier : tes fichiers, et un `depot.json` qui les décrit. Ce qui commence par un point n'est pas copié.

```json
{
  "sujet": "Les combats",
  "dossier": "Combat",
  "fil": "Règles",
  "titre": "Les archers visent le plus faible",
  "change": "Les archers changent de cible quand la leur recule. Essayé sur 1 000 combats, pas encore avec trois soigneurs.",
  "a_regarder": ["Est-ce qu'on comprend pourquoi l'archer change de cible ?", "Le deuxième combat traîne-t-il ?"],
  "image": "archers.png",
  "vues": [ { "vue": "fiche", "fichier": "regle.md" } ]
}
```

| Champ | Ce qu'il dit |
|---|---|
| `sujet` | Ce que la personne choisit dans la liste de gauche. Obligatoire. Toujours écrit pareil : un autre nom ouvre un autre sujet. |
| `dossier` | Le dossier de la liste où ranger ce sujet, 40 lettres au plus. Reprends un nom qui existe déjà : `--rangement` les donne. Il ne sert que si personne n'a encore rangé ce sujet : ce qui est rangé à la main ne bouge pas. |
| `remplace` | Les sujets que cette livraison rend périmés, par leur nom : `["Le vieil essai"]`. Ils partent dans les archives, sans rien effacer. Pas besoin pour une version plus récente du même sujet : elle remplace déjà les vues qu'elle apporte. |
| `fil` | Qui livre : ton rôle, ou le nom de ta conversation. Obligatoire. C'est à lui que la personne laisse sa note, et `--notes "Règles"` la donne. |
| `titre` | Cette livraison en quelques mots. |
| `change` | Ce qui est nouveau, en une ou deux phrases. Ce qui est seulement proposé, ou pas essayé, se dit ici. |
| `a_regarder` | Les questions auxquelles tu veux une réponse. Une ou deux ; quatre au plus. |
| `image` | L'image qui représente cette livraison sur l'accueil de Calque : un fichier du dossier, en PNG, JPG ou WebP, plus large que haut, 1280 pixels de large si possible. Elle se voit en grand, sans texte à lire dedans. Sans elle, Calque prend une image de tes vues, ou de ta page. |
| `vues` | Ce qu'il y a à voir. La première est celle qui s'ouvre. |
| `date` | En temps universel, `2026-12-24T22:10:00Z`. Calque l'écrit pour toi si elle manque. |

La personne lit le `change` de la dernière livraison, pas ceux d'avant. Si elle n'a pas regardé les précédentes, reprends ce qu'elles apportaient.

## Les versions

Pour chaque sorte de vue, Calque montre le dépôt le plus récent qui l'apporte. Une nouvelle version du jeu ne fait pas disparaître la page d'équilibrage : redépose seulement ce qui a changé. En revanche, une vue remplace en entier la précédente de la même sorte : si la vue `dessins` avait six images et que tu en changes une, redonne les six.

## Les vues

Chaque vue a une sorte (`vue`), et un seul élément écrit directement dedans, ou une liste `elements`. Un élément peut avoir un `titre` et un `texte`. Les chemins partent du dossier, avec des barres `/`.

### `jouer` : un jeu, dans la fenêtre

```json
{ "vue": "jouer", "programme": "jeu/MonJeu.exe", "arguments": ["--", "--combat", "2"], "affiche": "affiche.jpg" }
```

Tout est dans [jeu.md](jeu.md).

### `dessins` : des images

```json
{ "vue": "dessins", "elements": [
  { "titre": "La boutique, vide", "fichier": "boutique-vide.png" },
  { "titre": "La boutique, un objet survolé", "fichier": "boutique-survol.png", "texte": "Le prix passe en rouge s'il manque de l'or." } ] }
```

PNG, JPG ou WebP. On s'y rapproche à la molette.

### `carte` : un plan, avec des lieux

```json
{ "vue": "carte", "elements": [
  { "titre": "Le premier acte", "fichier": "acte-1.png",
    "repere": { "pixel": [0, 0], "metres": [0, 0], "pas": [1, 1] },
    "sortes": [ { "nom": "Combats", "couleur": "#a3261a" }, { "nom": "Boutiques", "couleur": "#b07a17" } ],
    "lieux": [ { "nom": "Le gué", "sorte": "Combats", "x": 420, "y": 310, "texte": "Premier combat à deux archers.\nLe joueur a déjà vu un bouclier." } ] } ] }
```

- Un élément par étage ou par acte, dans l'ordre. `"en_premier": true` choisit celui qui s'ouvre ; sinon, c'est le premier.
- `lieux` : placés dans les unités du jeu, `x` et `y` en 2D, `x`, `y` (la hauteur du sol) et `z` en 3D. Ou directement sur l'image : `"pixel": [40, 50]`. Mets le point sur la chose elle-même : si elle prend la place, le joueur arrive à deux pas.
- `repere` fait le lien entre les deux : un pixel connu, sa position dans le jeu (`metres` : x et y en 2D, x et z en 3D), et ce que vaut un pixel vers la droite, puis vers le bas (`pas`). Avec lui, Calque montre où est le joueur et l'emmène au lieu choisi. Il n'est pas utile si tous les lieux sont en pixels et que personne ne se promène.
- `hauteurs`, en 3D : `[24.3, 33.0]`, entre quelles hauteurs se trouve l'étage. La carte s'ouvre à celui du joueur.
- `sortes` : la légende, dans l'ordre voulu. Un clic cache ou montre une sorte. Sans couleur, Calque en choisit une.
- La première ligne du texte d'un lieu se lit en premier, les suivantes en plus petit. N'écris pas les noms sur l'image : Calque le fait.

### `fiche` : un texte en Markdown

```json
{ "vue": "fiche", "elements": [ { "titre": "La règle", "fichier": "regle.md" }, { "titre": "Un exemple", "fichier": "exemple.md" } ] }
```

### `page` : une page web

```json
{ "vue": "page", "fichier": "index.html" }
```

Mets dans le dossier tout ce qu'elle charge : scripts, polices, images, données. Elle s'ouvre dans la fenêtre, sans internet. Une page en ligne se donne avec `"adresse": "https://…"`, et s'ouvre alors dans le navigateur de la personne.

- **La largeur.** 852 pixels quand Calque s'ouvre, environ 1280 en plein écran sur un écran de 1920. Regarde-la aux deux : sous 1000 pixels, une seule colonne se lit mieux. Ce qui glisse du doigt ne glisse pas à la souris : mets-le sur plusieurs rangées.
- **Le style** d'une page qui se lit (des résultats, un audit, une proposition, des choix à faire) est fourni par Calque, avec ses lettres, ses tableaux et ses questions : [document.md](document.md). Une page qui est une scène du jeu garde l'air du jeu.
- **Le clair et le sombre.** La personne choisit dans Calque, et la page le sait par `prefers-color-scheme`. Un document dans le style de Calque suit tout seul.
- **Le son** ne part qu'après un premier clic : c'est la règle du moteur. Calque le coupe quand on passe à une autre vue, et le rend au retour.
- **Un film dans la page** part tout seul s'il a `muted`.
- **La souris et le clavier.** `requestPointerLock()` marche au moment d'un clic ; Échap la rend, et la page doit accepter de la perdre. Ctrl + Tab, Ctrl + P et Ctrl + un chiffre restent à Calque.
- **La 3D.** WebGL 2 marche. Il arrive que Windows relance ce qui dessine : écoute `webglcontextlost`, appelle `preventDefault()`, et reconstruis la scène à `webglcontextrestored`. Sinon, il reste un carré blanc.

Pour la voir comme elle s'ouvrira, sans rien installer, Edge la photographie sans fenêtre, aux deux largeurs, en clair et en sombre. Avec Git Bash :

```bash
EDGE="/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"
PAGE="file:///$(cygpath -m "$PWD/index.html")"
for ton in clair:1 sombre:0; do for largeur in 852 1280; do
  "$EDGE" --headless --user-data-dir="$(cygpath -w "$TEMP/regarder")" --allow-file-access-from-files --virtual-time-budget=4000 \
    --blink-settings=preferredColorScheme=${ton#*:} --window-size=$largeur,1600 \
    --screenshot="$(cygpath -w "$PWD/.vue-${ton%:*}-$largeur.png")" "$PAGE"
done; done
```

Ouvre les quatre images, `.vue-clair-852.png` et les trois autres. Pour une page plus longue, augmente `1600`, et découpe l'image pour la lire. Puis essaie les boutons, si tu as de quoi piloter un navigateur.

### `film` et `musique`

```json
{ "vue": "film", "fichier": "le-coup-critique.mp4" }
```

```json
{ "vue": "musique", "elements": [ { "titre": "La victoire", "fichier": "victoire.ogg" }, { "titre": "La défaite", "fichier": "defaite.ogg" } ] }
```

MP4 (H.264) ou WebM ; MP3, OGG, WAV, M4A ou FLAC. Une page lit les mêmes. Un bouton « Noter le moment » écrit dans la note où on en est : « À 0 min 47 de « La victoire » : ».

### `programme` : un programme dans sa propre fenêtre

```json
{ "vue": "programme", "programme": "outil/Editeur.exe", "affiche": "affiche.jpg" }
```

Pour ce qui ne s'ouvre pas dans Calque : un outil, ou un jeu fait avec un autre moteur que Godot.

## Où c'est rangé

`--deposer` range la copie dans `livrables/<sujet>/<date>-<fil>/`. Les notes sont à côté, dans `livrables/<sujet>/retours/<date>/` :

- `retour.json` : la vue et le dépôt dont la note parle (`vue`, `depot`), ce que la personne a écrit (`texte`), ce qu'elle a répondu dans ta page (`reponses`), et si elle a dit que c'est bon (`avis`) ;
- ses photos ;
- `niveau.txt` : ce que le jeu a écrit pendant qu'on y jouait, erreurs comprises.

`--notes` te donne tout ça en clair : tu n'as pas à le chercher.

`livrables/dossiers.json` retient les dossiers de la liste. Il ne se change que par `--ranger`, ou à la souris dans Calque.

Si les conversations ont une adresse, `livrables/fils.json` peut la donner, `{ "Règles": "https://…" }` : un bouton à côté du nom du fil l'ouvre alors dans le navigateur.
