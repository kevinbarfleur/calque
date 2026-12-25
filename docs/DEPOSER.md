# Déposer un livrable dans Calque

Calque est l'application où Kévin essaie ce que les fils livrent et donne son avis. Un livrable est un dossier avec un fichier `depot.json`. Rien d'autre à installer, rien à compiler.

## En trois étapes

1. **Préparer un dossier** où tu veux : tes fichiers, et un `depot.json` qui les décrit.
2. **Le déposer :**
   ```
   python3 /mnt/project-files/calque/deposer.py <ton dossier>
   ```
   Le programme vérifie tout, puis range le dépôt dans `/mnt/project-files/calque/livrables/<sujet>/<date>-<fil>/`. S'il manque quelque chose, il le dit et ne dépose rien.
3. **Prévenir le fil Tools**, avec le chemin qu'il affiche. Tools l'envoie sur l'ordinateur de Kévin, quel que soit le nombre de fichiers. Calque le montre dans les deux secondes, sans redémarrer.

Dans ta réponse à Kévin, une ligne suffit : « La nouvelle Aubépine est dans Calque. »

## Les sujets

Un sujet est ce que Kévin choisit dans la liste : un lieu, un film, une musique, une interface. Plusieurs fils déposent dans le même sujet, sous le même nom (« Aubépine »). Calque réunit leurs vues derrière un bouton : World apporte la carte, les dessins et la fiche, Levels apporte le niveau.

Pour chaque sorte de vue, Calque montre le dépôt le plus récent qui l'apporte. **Ne redépose que ce qui a changé** : un nouveau niveau ne fait pas disparaître la carte. En revanche, une vue remplace toute la précédente du même genre : une nouvelle carte doit contenir tous ses étages.

## `depot.json`

```json
{
  "sujet": "Aubépine",
  "fil": "World",
  "date": "2026-12-24T22:10:00Z",
  "titre": "Le départ à l'auberge",
  "change": "Ce qui est nouveau, en une ou deux phrases. Dire aussi ce qui est seulement proposé, ou pas encore testé.",
  "a_regarder": ["La hauteur de la falaise, vue de la terrasse.", "Est-ce que le trajet se comprend sans aide ?"],
  "vues": []
}
```

`sujet` et `fil` sont obligatoires. `date` est en temps universel. `a_regarder` dit à Kévin sur quoi son avis compte : une à quatre phrases.

Kévin lit le `change` du dernier dépôt, pas ceux d'avant. S'il n'a pas regardé tes versions précédentes, la nuit par exemple, dis aussi ce qu'elles apportaient.

Chaque vue a une sorte (`vue`), et soit un seul élément écrit directement dedans, soit une liste `elements`. Un élément peut avoir un `titre` et un `texte`.

La première vue de la liste est celle qui s'ouvre quand Kévin choisit le sujet.

### `jouer` : un niveau, joué dans la fenêtre

```json
{ "vue": "jouer", "programme": "Aubépine.exe", "affiche": "affiche.jpg", "texte": "Clavier et souris. En volumes gris, sans décor.",
  "arguments": ["--", "--lieu", "aubepine"] }
```

- `programme` : un niveau exporté par Godot 4.8 pour Windows, dans le dossier du dépôt. On peut aussi donner une liste de chemins : le premier qui existe est lancé. `%LOCALAPPDATA%` et les autres variables de Windows sont comprises.
- `arguments` : facultatif. Les tiens se mettent après `--`.
- `affiche` : une image montrée avant de jouer, en 1920 × 1080 de préférence.
- Plusieurs éléments font plusieurs boutons : par exemple un départ à l'auberge, et un autre sur la plage.

Calque lance `programme --wid <fenêtre> --windowed --position <x>,<y> --resolution <L>x<H> --print-fps`, puis tes arguments. Godot pose alors sa fenêtre dans celle de Calque. Le projet n'a rien à prévoir pour ça, mais :

- Le niveau ne doit pas demander le plein écran lui-même, et doit accepter que sa fenêtre change de taille.
- Échap rend la souris au lieu de quitter ; un clic la reprend. Maj + Échap, Ctrl + Tab et Ctrl + P (une photo pour l'avis) appartiennent à Calque.
- Ne libère pas la souris toi-même quand la fenêtre perd le clavier. Ctrl + Tab passe du niveau à la carte, puis ramène au niveau, qui reprend alors la souris sans clic.
- Pas d'écran de chargement figé : si l'ouverture dure plus de deux secondes, montrer que ça avance.

**Pour savoir si le son sort**, sans haut-parleur ni image :

```
python3 /mnt/project-files/calque/ecouter.py <ton dossier> --godot <Godot 4.8 pour Linux>
```

Le programme ouvre le niveau, l'enregistre au départ puis à chacun de ses points de vue, et donne pour chaque endroit la force du son et les fichiers qui jouent. Il prévient si un endroit est muet ou si le son sature. Il mesure : que ce soit beau reste à juger à l'oreille.

**Pour que la carte et le niveau se parlent**, ajoute `calque.gd` (à côté de ce guide dans `/mnt/project-files/calque/`, ou dans [`godot/`](../godot/calque.gd)) aux chargements automatiques du projet, sous le nom `Calque`. La carte montre alors où est le joueur, et le bouton « Y aller » de chaque lieu l'y emmène, tourné vers la chose qui s'y trouve. Pendant que Kévin regarde la carte, le niveau ne dessine plus rien. Le script trouve le joueur tout seul, et ne fait rien quand le niveau est lancé sans Calque. Les positions du niveau et de la carte doivent être dans les mêmes axes. Un niveau peut n'être qu'un morceau de la carte, du moment qu'il garde ces axes : « Y aller » vers un lieu pas encore bâti laisse le joueur où il est, et le niveau l'écrit à l'écran.

### `carte` : des plans vus de haut

```json
{ "vue": "carte", "elements": [
  { "titre": "Le village", "fichier": "plan-25m.jpg",
    "hauteurs": [24.3, 33.0],
    "repere": { "pixel": [84, 150], "metres": [24, -140], "pas": [0.05, 0.05] },
    "sortes": [ { "nom": "Combats", "couleur": "#a3261a" }, { "nom": "Coffres", "couleur": "#b07a17" } ],
    "lieux": [ { "nom": "Le puits", "sorte": "Combats", "x": 100, "y": 25, "z": -72, "texte": "Ce qu'on y voit.\nPourquoi c'est là." } ] } ] }
```

- Un élément par étage, dans l'ordre des hauteurs. Mets `"en_premier": true` sur celui à montrer à l'ouverture ; sinon, c'est le premier.
- `repere` donne l'échelle : la position en mètres (`x`, `z`) d'un pixel connu, et ce que vaut un pixel vers la droite, puis vers le bas. Avec lui, on change d'étage sans perdre l'endroit qu'on regarde.
- `hauteurs` : entre quelles hauteurs se trouve l'étage. Calque ouvre la carte à l'étage où est le joueur.
- `lieux` : en mètres (`x`, `y` la hauteur du sol, `z`), ou en pixels de l'image (`"pixel": [40, 50]`). « Y aller » a besoin des mètres. Mets le point sur la chose elle-même : si elle prend la place, le joueur arrive à deux pas. La première ligne du texte se lit en premier, les suivantes en plus petit.
- `sortes` : la légende, dans l'ordre voulu. Un clic cache ou montre une sorte. Sans couleur, Calque en choisit une.
- Donne une image sans les noms : c'est Calque qui les écrit.

### `dessins` : des images

```json
{ "vue": "dessins", "elements": [ { "titre": "La falaise, de face", "fichier": "face.jpg", "texte": "Le trait rouge est à 17 m." } ] }
```

PNG, JPG ou WebP. Pour un niveau, commencer par le parcours du joueur, avec la hauteur visible.

### `fiche` : un texte en Markdown

```json
{ "vue": "fiche", "elements": [ { "titre": "Par où commencer", "fichier": "LISEZ-MOI.md" }, { "titre": "Les règles", "fichier": "REGLES.md" } ] }
```

### `page` : une page web

```json
{ "vue": "page", "fichier": "index.html" }
```

Mets la page et tout ce qu'elle charge dans le dossier du dépôt : elle s'ouvre dans la fenêtre, sans internet et sans connexion. Une page déjà en ligne se donne avec `"adresse": "https://…"` ; elle s'ouvre dans le navigateur de Kévin, parce que Calque n'est pas connecté à son compte Claude.

Avant de la déposer, regarde-la comme Calque la montre :

```
node /mnt/project-files/calque/regarder.cjs <ton dossier>
```

Le programme l'ouvre aux deux largeurs, dit ce qui manque, ce qui vient d'internet, les erreurs, ce qui dépasse et ce qui reste caché sur le côté, et range une image de chaque. Il ne clique sur rien : essaie toi-même les boutons.

- **La largeur.** La page a 852 pixels de large quand Calque s'ouvre, et environ 1280 en plein écran sur un écran de 1920. Regarde-la aux deux : sous 1000 pixels, une seule colonne se lit mieux. Une bande qu'on fait glisser du doigt ne glisse pas à la souris : mets-la sur plusieurs rangées.
- **Le son.** Il ne part qu'après un premier clic dans la page : c'est la règle du moteur. Quand Kévin passe à une autre vue, Calque coupe le son de la page, et le rend au retour. Tu n'as rien à faire.
- **Un film dans la page.** Il part aussitôt, même s'il pèse 20 Mo. Pour qu'il parte tout seul, donne-lui `muted`.
- **La souris et le clavier.** Une page peut prendre la souris pour regarder autour de soi, avec `requestPointerLock()`, au moment d'un clic. Échap la rend, comme un changement de vue ou de programme : ta page doit accepter de la perdre. Ctrl + Tab, Ctrl + P et Ctrl + un chiffre restent à Calque ; toutes les autres touches vont à la page dès qu'on y a cliqué.
- **La 3D.** WebGL 2 marche dans la fenêtre. Mais il arrive que Windows arrête ce qui dessine, puis le relance, et tout ce que la page lui avait donné est perdu. Écoute `webglcontextlost`, en appelant `preventDefault()`, et reconstruis ta scène à `webglcontextrestored`. Sans ça, il reste un carré blanc.

### `film` et `musique`

```json
{ "vue": "film", "fichier": "le-sang.mp4" }
{ "vue": "musique", "elements": [ { "titre": "La Place vide", "fichier": "la-place-vide.mp3", "texte": "Troisième version." } ] }
```

MP4 (H.264) ou WebM ; MP3, OGG, WAV, M4A ou FLAC. Une page lit les mêmes. Donne un titre à chaque morceau : l'avis de Kévin le reprend. Un bouton « Noter le moment » y écrit où il en est : « À 0 min 47 de « La Place vide » : ».

### `programme` : un programme qui s'ouvre dans sa propre fenêtre

```json
{ "vue": "programme", "programme": "../../../../the-last-guest/livraisons/The Last Guest.exe", "affiche": "affiche.jpg" }
```

## Lire les avis de Kévin

Kévin écrit son avis dans Calque, avec des photos s'il veut, puis l'envoie. Calque le range sur son ordinateur, dans `livrables/<sujet>/retours/<date>/retour.json`, et le copie : Kévin le colle dans ton fil.

Son message finit par « Depuis Calque » : le sujet, la vue et le dépôt dont il parle. S'il jouait, il dit aussi où il était, vers où il regardait, et combien d'images par seconde le niveau montrait. Si la vue montrait plusieurs dessins ou plusieurs morceaux, il dit lequel. Puis viennent les fichiers : ses photos, chacune avec l'endroit du niveau, ou le moment du film, où elle a été prise, et `niveau.txt`, ce que le niveau a écrit pendant sa visite, erreurs comprises.

Regarde-les avant de répondre. Ils se lisent avec `device_stage_files` si le dossier `calque` de son ordinateur t'est ouvert ; sinon, demande-les au fil Tools.

Quand il a dit « C'est bon », ne redépose pas le même travail.
