# The folder to deliver

A delivery is a folder: your files, and a `depot.json` that describes them. Anything starting with a dot is not copied.

```json
{
  "sujet": "Fights",
  "chantier": "Fights you can follow",
  "dossier": "Combat",
  "fil": "Rules",
  "titre": "Archers aim at the weakest",
  "change": "Archers switch targets when theirs steps back. Tried over 1,000 fights, not yet with three healers.",
  "a_regarder": ["Can you tell why the archer switches targets?", "Does the second fight drag?"],
  "image": "archers.png",
  "vues": [ { "vue": "fiche", "fichier": "rule.md" } ]
}
```

The field names never change. What you write in them is in the person's language.

| Field | What it says |
|---|---|
| `sujet` | The subject: what the person picks in the list on the left. Required. Always written the same way: another name opens another subject. |
| `chantier` | The goal this subject serves, alone or with others, 40 letters at most: “Fights you can follow”. Required for a new subject. A new try for the same goal goes in the same one: reuse its name, which `--verifier` proposes. It only counts as long as nobody has grouped this subject in the list. |
| `dossier` | The folder of the list where this subject goes, 40 letters at most. Reuse a name that already exists: `--rangement` gives them. It only counts if nobody has put this subject somewhere yet: what is arranged by hand does not move. |
| `remplace` | The subjects this delivery makes out of date, by name: `["The old test"]`. They go to the archives, and nothing is erased. No need for a newer version of the same subject: it already replaces the views it brings. |
| `fil` | The thread, that is, who delivers: your role, or the name of your conversation. Required. It is who the person leaves their note to, and `--notes "Rules"` gives it back. |
| `titre` | This delivery in a few words. |
| `change` | What is new, in one or two sentences. What is only proposed, or not tried, is said here. |
| `a_regarder` | The questions you want an answer to. One or two; four at most. |
| `image` | The image that stands for this delivery on Calque's home screen: a file of the folder, in PNG, JPG or WebP, wider than it is tall, 1280 pixels wide if possible. It is seen large, with no text to read in it. Without it, Calque takes an image from your views, or from your page. |
| `vues` | The views: what there is to see. The first one is the one that opens. |
| `date` | In universal time, `2026-12-24T22:10:00Z`. Calque writes it for you if it is missing. |

The person reads the `change` of the last delivery, not the ones before. If they have not looked at the previous ones, say again what those brought.

## Versions

For each kind of view, Calque shows the most recent delivery that brings it. A new version of the game does not make the balancing page disappear: deliver again only what changed. On the other hand, a view entirely replaces the previous one of the same kind: if the `dessins` view had six images and you change one, give all six again.

## The views

Each view has a kind (`vue`), and either a single element written directly in it, or a list, `elements`. An element can have a title (`titre`) and a text (`texte`). Paths start from the folder, with forward slashes `/`.

### `jouer`: a game, in the window

```json
{ "vue": "jouer", "programme": "jeu/MyGame.exe", "arguments": ["--", "--combat", "2"], "affiche": "poster.jpg" }
```

Everything is in [jeu.md](jeu.md).

### `dessins`: images

```json
{ "vue": "dessins", "elements": [
  { "titre": "The shop, empty", "fichier": "shop-empty.png" },
  { "titre": "The shop, one item hovered", "fichier": "shop-hover.png", "texte": "The price turns red when there is not enough gold." } ] }
```

PNG, JPG or WebP. The wheel zooms in.

### `carte`: a map, with places

```json
{ "vue": "carte", "elements": [
  { "titre": "Act one", "fichier": "act-1.png",
    "repere": { "pixel": [0, 0], "metres": [0, 0], "pas": [1, 1] },
    "sortes": [ { "nom": "Fights", "couleur": "#a3261a" }, { "nom": "Shops", "couleur": "#b07a17" } ],
    "lieux": [ { "nom": "The ford", "sorte": "Fights", "x": 420, "y": 310, "texte": "First fight with two archers.\nThe player has already seen a shield." } ] } ] }
```

- One element per floor or per act, in order. `"en_premier": true` picks the one that opens; otherwise, the first.
- `lieux`: the places, in the units of the game, `x` and `y` in 2D, `x`, `y` (the height of the ground) and `z` in 3D. Or directly on the image: `"pixel": [40, 50]`. Put the point on the thing itself: if it takes up the space, the player arrives two steps away.
- `repere` links the two: a known pixel, its position in the game (`metres`: x and y in 2D, x and z in 3D), and what one pixel is worth to the right, then downwards (`pas`). With it, Calque shows where the player is and takes them to the chosen place. It is not needed if every place is in pixels and nobody walks around.
- `hauteurs`, in 3D: `[24.3, 33.0]`, between which heights the floor lies. The map opens on the player's floor.
- `sortes`: the legend, in the order you want. A click hides or shows a kind. Without a colour, Calque picks one.
- The first line of a place's text is read first, the next ones smaller. Don't write the names on the image: Calque does it.

### `fiche`: a text in Markdown

```json
{ "vue": "fiche", "elements": [ { "titre": "The rule", "fichier": "rule.md" }, { "titre": "An example", "fichier": "example.md" } ] }
```

### `page`: a web page

```json
{ "vue": "page", "fichier": "index.html" }
```

Put everything it loads in the folder: scripts, fonts, images, data. It opens in the window, without the internet. An online page is given with `"adresse": "https://…"`, and then opens in the person's browser.

- **The width.** 852 pixels when Calque opens, about 1280 in full screen on a 1920 screen. Look at it at both: under 1000 pixels, a single column reads better. What slides with a finger does not slide with a mouse: put it on several rows.
- **The style** of a page that is read (results, an audit, a proposal, choices to make) comes with Calque, with its letters, its tables and its questions: [document.md](document.md). A page that is a scene of the game keeps the look of the game.
- **Light and dark.** The person chooses in Calque, and the page knows it through `prefers-color-scheme`. A document in Calque's style follows on its own.
- **Sound** only starts after a first click: it is the engine's rule. Calque cuts it when switching to another view, and gives it back on return.
- **A film in the page** starts by itself if it has `muted`.
- **Mouse and keyboard.** `requestPointerLock()` works at the moment of a click; Esc releases it, and the page must accept losing it. Ctrl + Tab, Ctrl + P and Ctrl + a digit belong to Calque.
- **3D.** WebGL 2 works. Windows sometimes restarts what draws: listen to `webglcontextlost`, call `preventDefault()`, and rebuild the scene on `webglcontextrestored`. Otherwise, a white square remains.

To see it as it will open, without installing anything, Edge photographs it without a window, at both widths, in light and in dark. With Git Bash:

```bash
EDGE="/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"
PAGE="file:///$(cygpath -m "$PWD/index.html")"
for tone in light:1 dark:0; do for width in 852 1280; do
  "$EDGE" --headless --user-data-dir="$(cygpath -w "$TEMP/look")" --allow-file-access-from-files --virtual-time-budget=4000 \
    --blink-settings=preferredColorScheme=${tone#*:} --window-size=$width,1600 \
    --screenshot="$(cygpath -w "$PWD/.view-${tone%:*}-$width.png")" "$PAGE"
done; done
```

Open the four images, `.view-light-852.png` and the three others. For a longer page, increase `1600`, and cut the image up to read it. Then try the buttons, if you have a way to drive a browser.

### `film` and `musique`

```json
{ "vue": "film", "fichier": "the-critical-hit.mp4" }
```

```json
{ "vue": "musique", "elements": [ { "titre": "Victory", "fichier": "victory.ogg" }, { "titre": "Defeat", "fichier": "defeat.ogg" } ] }
```

MP4 (H.264) or WebM; MP3, OGG, WAV, M4A or FLAC. A page plays the same ones. A “Note the moment” button writes in the note how far one is: “At 0 min 47 of “Victory”:”.

### `programme`: a program in its own window

```json
{ "vue": "programme", "programme": "tool/Editor.exe", "affiche": "poster.jpg" }
```

For what does not open inside Calque: a tool, or a game made with another engine than Godot.

## Where it is stored

`--deposer` stores the copy in `livrables/<subject>/<date>-<thread>/`. The notes are next to it, in `livrables/<subject>/retours/<date>/`:

- `retour.json`: the view and the delivery the note is about (`vue`, `depot`), what the person wrote (`texte`), what they answered in your page (`reponses`), what they wrote on its blocks (`blocs`, each with the first words of the block and its place), and whether they said it is good (`avis`);
- their photos;
- `niveau.txt`: what the game wrote while it was being played, errors included.

`--notes` gives you all of this in plain words: you don't have to look for it.

`livrables/dossiers.json` remembers the folders and the workstreams of the list, and what the person arranged themselves. It is only changed by `--ranger`, or with the mouse in Calque.


