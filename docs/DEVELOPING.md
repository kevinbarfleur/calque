# Working on Calque

What Calque is and how it is used is in the [README](../README.md). This page is for whoever changes it.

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
| `docs/` | The pictures of the README, and this page. |
| `branding/` | The icon, and what led to it. |
| `essais/` | What runs on GitHub's machine. `windows.ps1` tries every view, with a small library of deliverables and a tiny level (`niveau/`). `auto-battler.ps1` follows another person, from the installation to the first note, with a 2D game (`combat/`) and its delivery (`livraison/`). `installeur.ps1` installs, updates and removes. `wine/` opens Calque on Linux. |
| `docs/README.txt` | Put next to `Calque.exe` by the installer. |
| `livrables/` | The deliverables, on the only computer where they are tried. Never in Git. |

## Building

Merging a change of Calque into `main` starts [“Windows”](https://github.com/kevinbarfleur/calque/actions/workflows/windows.yml) by itself; pushing a branch starts nothing, and “Run workflow” starts it by hand. This run builds `Calque.exe` and its installer, and tries them on a real Windows, with an image of each step in its files. On `main`, if everything passes, it then puts the installer on the [releases page](https://github.com/kevinbarfleur/calque/releases), under the number written in `native/Cargo.toml`. Changing the skill rebuilds the program, since the program contains it.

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

One window at a time: launching Calque again brings back the one that is open.

## Moving to a new version

- **With the installer**, over the old one: it closes Calque if it is open, and touches neither the deliverables, nor the notes, nor the settings.
- **On the computer where this repository is**, put `Calque.exe` next to `livrables`. The installed Calque sees it within seconds and shows a “New version” button, at the bottom of the list. One click puts it in place and opens it again. If Windows refuses to start it, the old one takes its place back; `Calque-avant.exe`, next to it, is the old one as long as the new one has not opened.

Then, in each project, tell your agent: “Update the Calque skill.”

## The old Calque

The workshop that came before (plans in layers, remote control, Python server) is in the history: `git show a121f9a`. Nothing here depends on it any more.
