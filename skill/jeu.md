# A game in Calque's window

The `jouer` view runs a Godot game inside Calque. The game has nothing to prepare in order to open. A few lines are then enough for it to be judged properly: a start for each situation, and words to say how far it is.

## Preparing it

It takes Godot 4.4 or later: earlier versions cannot open inside another window.

**Export it for Windows**, without opening the editor:

```bash
DELIVERY="$TEMP/delivery"
mkdir -p "$DELIVERY/jeu"
godot --headless --path . --export-release "Windows Desktop" "$DELIVERY/jeu/MyGame.exe"
```

The folder is outside the project: Godot would import whatever is put there. The name in quotation marks is the one of the preset, in `export_presets.cfg`. If there is none for Windows, add one, with `embed_pck=false`: the program and its data then stay in two files, and from one delivery to the next Calque keeps what has not changed only once. The export needs the export templates of this version of Godot, in `%APPDATA%\Godot\export_templates`.

```json
{ "vue": "jouer", "elements": [
  { "titre": "The wall and the archers", "texte": "Archers now aim at the weakest.",
    "programme": "jeu/MyGame.exe", "arguments": ["--", "--combat", "1", "--seed", "7"], "affiche": "wall.jpg" },
  { "titre": "Two healers", "programme": "jeu/MyGame.exe", "arguments": ["--", "--combat", "2", "--seed", "7"] } ] }
```

**Without an export**, for a quick try, with the Godot editor and the project folder:

```json
{ "vue": "jouer", "programme": "D:/Godot/Godot_v4.8-stable_win64.exe", "projet": "D:/games/my-game", "arguments": ["--", "--combat", "1"] }
```

Calque then shows the project as it is at the moment it is played, building site included. For work to be judged, export: the delivery stays as you made it.

- `programme`: a path in the delivery folder, or a full path. A list is allowed: the first one that exists is run. `%LOCALAPPDATA%` and the other Windows variables are understood.
- `arguments`: Godot's own first, then `--`, then the game's.
- `affiche`: an image shown before playing, preferably 1920 × 1080.

## A start for each situation

Each element of the view is a button. That is the difference between “start a game and find your way to wave 8” and “press here, look at wave 8”. The game reads its arguments when it starts:

```gdscript
func _ready() -> void:
	var words := OS.get_cmdline_user_args()
	var rank := words.find("--combat")
	if rank >= 0 and rank + 1 < words.size():
		start_the_fight(int(words[rank + 1]))
```

- **A situation replays identically.** Give randomness a seed (`RandomNumberGenerator.seed`), and write it in the arguments. Without it, the person does not judge what you saw.
- **Three to five buttons**, each named by what is seen there, not by its number.
- **Before and after**: when a rule changes, one button for each, on the same situation.
- **These starts are part of the game.** When it changes program, starting scene or way of opening, they change with it, the same day. Otherwise, nothing can be played in Calque any more, and nobody notices.
- Buttons in the game to go faster, pause or start over help a lot to judge a fight that plays by itself.

## Saying how far it is

Copy [calque.gd](calque.gd) into the project, and add it to the autoloads under the name `Calque`:

```ini
[autoload]

Calque="*res://calque.gd"
```

The script does nothing when the game is run without Calque: it can stay in the project.

**A game with no character to follow** (auto-battler, cards, strategy, menus) says how far it is, in its own words, each time it changes:

```gdscript
Calque.dire("round 5, fight 2, seed 7, at 14 s")
```

The note then says where the person was when writing it, “The game said “round 5, fight 2, seed 7, at 14 s””, and each photo carries the words of the moment it was taken. Put in what you need to find the same image again: the situation, the seed, the time, the team. In the person's language, since they read it too.

**A game where you walk around**, in 2D or 3D, has nothing to write. Calque finds the character (the `CharacterBody2D` or `CharacterBody3D` that carries the camera; otherwise, `Calque.suivre(node)`), shows it on the `carte` view, and takes it there when a place is chosen. The map and the game must count the same way: see `repere` in [depot.md](depot.md). Towards a place that does not exist in the game yet, the character stays where it is, and the game writes so on the screen.

While the person looks at another view, or Calque's window is minimised, the game no longer draws and goes quiet, but it carries on. If it plays by itself, pause it, so that they miss nothing:

```gdscript
Calque.montre.connect(func(yes: bool) -> void: get_tree().paused = not yes)
```

In C#, the same script is called this way: `GetNode("/root/Calque").Call("dire", "round 5");`.

## In the window

- Calque runs `<program> --wid <window> --windowed --position <x>,<y> --resolution <W>x<H> --print-fps`, then your arguments.
- The area is almost square when Calque opens, about 850 × 835, and wider in full screen, about 1280 × 990 on a 1920 screen. The game must accept a change of size: in 2D, the `canvas_items` stretch with the `expand` or `keep` aspect is enough. Check that nothing important leaves the image in the smallest one.
- The game does not ask for full screen itself.
- Ctrl + Tab, Ctrl + P and Shift + Esc belong to Calque: change view, take a photo, give the keyboard back.
- If the game captures the mouse, Esc releases it instead of quitting, and a click takes it back. It does not release it by itself when the window loses the keyboard: Ctrl + Tab comes back to the game, which must find it again without a click.
- An opening of more than two seconds shows that it is moving forward.
- Calque displays the frames per second next to the game, and attaches them to the note.

## Trying it without opening a window

```bash
godot --headless --path . --fixed-fps 60 --quit-after 1200 -- --combat 1 --seed 7
```

Twenty seconds of play go by in an instant. Do it for each button, and look for `ERROR` and `WARNING` in what it writes. A game whose rules run without an image can also play itself a thousand times: that is where the numbers of a balancing page come from.

Without a window, Godot draws nothing: what you checked this way is the rule, not the image. Say so.
