# Calque

A Windows application where you try what your AI agents deliver, and where you leave them your notes.

An agent puts its work in a folder, and Calque shows it in its window: a level is played there, a document is read and decided there, a drawing is looked at up close, a film or a piece of music is played. The home screen puts forward what is new, and Calque goes back to it on its own at each delivery. On the left, the subjects, tidied in folders. At the top, one button per view of the same subject: from the game to its map, from the map to the numbers. On the right, your notes, saved while you write them and attached to what you are looking at. When you are done, you tell your agent to read it.

![The home screen. On the left, the subjects tidied in folders, each with a small sign for its kind. In the centre, what is new: a game to play, a question, drawings.](docs/calque.png)

It is a real application, in Rust with GPUI, in a single file. It has no account and no server, and does not need the internet. It is the same for every game, and for every agent.

## Using it

**1. Install Calque.** Download `Calque-Setup-<version>.exe` from the [latest release](https://github.com/kevinbarfleur/calque/releases/latest) and put it in the folder you like. It needs 64-bit Windows 10 or 11, and no administrator rights. Windows does not know this file and warns you: “More info”, then “Run anyway”, if you trust it.

**2. Paste this message to your agent**, where you talk to it about your project. Claude Code, Codex, Cursor, Copilot, Gemini or another: it only has to work on the same computer. Once per project.

```text
From now on, we use Calque in this project. It is a Windows application, installed on this computer:
you deliver your work to it, I try it, and I leave my notes there.

1. Find it. Its path is written in %LOCALAPPDATA%\Calque\programme.txt. If it is not there, look for
   Calque.exe on the computer.
2. From the root of the project, run it with “--skill .”. It opens no window: it puts its guide in
   .agents\skills\calque, and in .claude\skills\calque too.
3. Read the SKILL.md it has just put there, and do what it asks for a new project. Keep talking to me,
   and write what you deliver, in the language I use with you.
```

**3. Open Calque.** The agent reads your game and delivers you a page, `CALQUE.md`: what there is to judge in this particular game, and how to show it to you. Correct it if it is wrong. Everything else is in the application: the “?” at the bottom of the list.

Calque itself is in English. What your agents write in it, down to the buttons of their documents, is in the language you use with them.

## How it adapts to a game

The application knows nothing about any game: it shows folders. What changes from one game to the next is in `CALQUE.md`, at the root of the project. The agent writes it once and reads it again before each delivery; you correct it by hand. An example, in French: [essais/combat/CALQUE.md](essais/combat/CALQUE.md).

The agent finds the rest in [the skill](skill/SKILL.md), which is inside `Calque.exe`: `--skill` puts it in a project, where agents look for their guides. It says how to deliver, which view to choose, how to read the notes and how to keep the list tidy. It also gives the agent a link for each delivery: an ordinary web address, that any chat, editor or terminal can click, and that opens Calque in the right place. Each agent says there what its delivery replaces, and the one that coordinates the others reviews the list with `--revue`. [Every command](skill/SKILL.md#the-commands) is there; none of them goes in front of your windows, and `--aide` gives them too.

## What is where

The code, its comments and its names are in French. What the application says is in English.

| Folder | What it contains |
|---|---|
| `native/crates/calque/` | The application. Start with `src/main.rs`, then `src/fenetre.rs`. |
| `native/crates/live/` | A Godot program running inside the window. |
| `native/crates/ui/` | The buttons, lists, colours and fonts, taken from Hideout. In English, as there. |
| `native/shaders/` | The graphics programs, already compiled, to build Calque without Windows. |
| `native/webview2/` | What it takes to reach the Windows page engine, to show a page, a film or music in the window. |
| `skill/` | The guide for agents, the same for every game: `SKILL.md`, the format of deliveries (`depot.md`), a game in the window (`jeu.md`), a document to read and decide (`document.md`), and how to write a project sheet (`fiche.md`). |
| `skill/document/` | [The document style](#the-document-style): the sheet, the gestures, the fonts, and a page to copy. |
| `godot/calque.gd` | To add to a game, in 2D or 3D: the map shows where the player is, can take them elsewhere, and a note says where the game was. |
| `installeur/` | The installer, and the program that draws its images. |
| `outils/regarder.cjs` | Opens the pages of a delivery as Calque shows them, and says what would go wrong. |
| `outils/ecouter.py` | Listens to a level without image or speaker, and says what is heard. |
| `outils/licences.py` | Writes `LICENSES.txt`, the licences of what `Calque.exe` contains. |
| `outils/deposer.py`, `docs/DEPOSER.md` | For one project only, The Last Guest, whose agents do not have Calque at hand. |
| `docs/index.html` | [The web page](https://kevinbarfleur.github.io/calque/) the links go through: it opens Calque, or says how to get it. What a link shows stays in the browser. GitHub Pages serves it from `docs/`. |
| `branding/` | The icon, and what led to it. |
| `essais/` | What runs on GitHub's machine. `windows.ps1` tries every view, with a small library of deliverables and a tiny level (`niveau/`). `auto-battler.ps1` follows another person, from the installation to the first note, with a 2D game (`combat/`) and its delivery (`livraison/`). `installeur.ps1` installs, updates and removes. `wine/` opens Calque on Linux. |
| `docs/README.txt` | Put next to `Calque.exe` by the installer. |
| `livrables/` | The deliverables, on the only computer where they are tried. Never in Git. |

## Building

Pushing starts nothing. For a version to install, open [“Windows”](https://github.com/kevinbarfleur/calque/actions/workflows/windows.yml), then “Run workflow”. This run builds `Calque.exe` and its installer, and tries them on a real Windows, with an image of each step in its files. On `main`, if everything passes, it then puts the installer on the [releases page](https://github.com/kevinbarfleur/calque/releases), under the number written in `native/crates/calque/Cargo.toml`. Changing the skill rebuilds the program, since the program contains it.

From Linux, with `gcc-mingw-w64-x86-64` and the `x86_64-pc-windows-gnu` target:

```
cd native
GPUI_SHADERS_DIR=$PWD/shaders cargo build --release -p calque --target x86_64-pc-windows-gnu
```

On a computer where several agents work at once, go through `native/build.ps1`: it limits the space the build takes.

The tests of the code: `cargo test -p calque -p live`, on Linux or Windows.

The installer is made with Inno Setup, free for non-commercial use and already there on GitHub's machine: `ISCC.exe /DProgramme=<folder of Calque.exe> /O<output> installeur\calque.iss`.

## The document style

An audit, a study, a proposal or a form all read the same way, whichever agent writes them: the large image and the result, where things stand, the question to decide, the work, the detail folded away. The scenes of the game keep their own look. `skill/document.md` says what to put where; `skill/document/` contains what it takes.

- **It travels with each delivery**, in a `calque/` folder next to the page. `Calque.exe --deposer` adds it, so the page also opens in a browser.
- **It is corrected in one place.** Before showing a page, Calque puts its own version back (`document.rs`): every document already delivered follows. A page made with a more recent style than Calque's keeps its own: the number on the first line of `document.css` says so, and it goes up as soon as a file of the folder changes. A test checks it.
- **It speaks the language of the page**, the one in `<html lang>`: English and French are ready, and a page can bring the words of another one.
- **The page follows Calque's light or dark.** What you answer in it is saved in the note, on the right, word for word: it is `reponses`, in `retour.json`. In a browser, a button copies the answers.
- **Any page can be annotated, block by block**, whatever its style: a paragraph, a picture, a row of a table. Calque adds this to every page it shows (`web/annoter.js`); the page has nothing to do. The notes are `blocs`, in `retour.json`.

## What can be asked at launch

`Calque.exe --livrables <folder> --sujet <name of the folder> --vue <kind> --jouer --muet`

With nothing, Calque opens the `livrables` folder next to it, otherwise `Calque\livrables` in the person's folder, and the last subject looked at. Its settings and its log are in `%LOCALAPPDATA%\Calque`, with `programme.txt`, which tells agents where it is.

`Calque.exe --ouvrir calque://<subject>/<view>/<number>` is what Windows runs when a link is followed. It only ever shows a view.

One window at a time: launching Calque again brings back the one that is open.

## Moving to a new version

- **With the installer**, over the old one: it closes Calque if it is open, and touches neither the deliverables, nor the notes, nor the settings.
- **On the computer where this repository is**, put `Calque.exe` next to `livrables`. The installed Calque sees it within seconds and shows a “New version” button, at the bottom of the list. One click puts it in place and opens it again. If Windows refuses to start it, the old one takes its place back; `Calque-avant.exe`, next to it, is the old one as long as the new one has not opened.

Then, in each project, tell your agent: “Update the Calque skill.”

## The old Calque

The workshop that came before (plans in layers, remote control, Python server) is in the history: `git show a121f9a`. Nothing here depends on it any more.
