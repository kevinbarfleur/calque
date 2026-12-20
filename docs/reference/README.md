# Calque reference

Calque is a framework for making the places of a Godot game, used by people and above all by agents.
An agent calls its tools instead of writing one more probe script: it builds a zone from its plan, walks it with the game's own walker, measures it against the frame budget, compares two versions image by image, and hands the result over to the person, who judges it in the application.

This page is the way in: what the parts are, how an agent works with them, and how to tell what is proved.
The pages beside it are written from the sources by `scripts/reference.py`, so they say what the code does today:

<!-- reference:pages -->
| Page | What it lists | Entries |
| --- | --- | --- |
| [cli.md](cli.md) | the agents' command line, `calque.py`, with its whole help | 83 commands |
| [remote.md](remote.md) | the game's remote, the HTTP API a running game serves | 39 routes |
| [http.md](http.md) | the core's HTTP API, which the application reads | 33 routes |
| [app.md](app.md) | the application's commands, the same for a click, a chord and `appctl` | 74 commands |
| [appctl.md](appctl.md) | `appctl`, which drives a running application | 35 commands |
| [tools.md](tools.md) | the build chain of a zone, the helpers and the proofs, as each describes itself | 74 tools |
| [coverage.md](coverage.md) | the entries no automated proof exercises | 0 today |
<!-- /reference:pages -->

`native/check.ps1` fails when a page is no longer what the sources give, or when a verb, a route or a command is missing from its page.

## The parts

```text
 the person                                   an agent
     |                                           |
     v                                           v
 Calque application  ---- appctl ---->  (drives it like a person, under its own name)
 (this repository, Rust)                         |
     |  HTTP, its own core on a free port        |  calque.py <command>  (JSON out)
     v                                           v
 the core: experiences/calque  (game repository, Python)
     |  scenes, styles, deliverables, verdicts, costs, plans, activity feed
     |
     |  game start, then HTTP on 127.0.0.1           build chain of a zone
     v                                               (experiences/methode-dedale/outils)
 the running game: godot/calque/remote/remote.gd     zone.json -> preview -> stone -> place
```

- **The application** (`native/`): the editor the person uses, with Hideout's shell and design system.
  It reads the core over HTTP, plays the game inside its viewport (Live), draws a zone's plan (Map), shows the measured costs (Cost), and takes the person's verdicts on deliverables and renders.
  Every action is a command of one table ([app.md](app.md)).
- **The core** (`experiences/calque/` in the game repository): the data and the operations.
  Its command line is the agents' way in ([cli.md](cli.md)); its HTTP server is the application's ([http.md](http.md)).
  Both write to the same files: the activity feed, the scenes and their named changes, the renders, the deliverables, the costs.
- **The game's remote** (`godot/calque/remote/remote.gd`): an autoload of the game, inert unless the game is launched with `-- --calque-remote=<port>` ([remote.md](remote.md)).
  It answers what an agent used to script: where the walker stands, a station, a walk with the game's steps, a ray, the frame cost per pass, a census of what draws, the lights and what each shadow costs, a capture, a passage crossed both ways, a library model put down to try a layout.
- **The build chain of a zone** (`experiences/methode-dedale/outils/`, [tools.md](tools.md)): from a zone's `zone.json` (a graph of places and links), a walkable preview in minutes (`calque.py apercu`), then the full chain with the stone (`chaine_dedale.ps1`), then a re-dress of the touched tiles only (`retoucher_tuiles.py`).

## Rules every call follows

- **JSON out.** Every command prints JSON; a refusal prints `{"error", "code", "message", "repair"}` and exits 3, the same envelope as the HTTP API's refusals.
  An agent reads the repair, never a traceback.
  `calque.py explain <code>` says what a code means and how to repair it.
- **Who acts.** `CALQUE_ACTEUR` names the agent in the activity feed; it also owns the agent's running game (one game per actor, recorded under `%LOCALAPPDATA%\calque\remote\<actor>.json`).
  Only the person writes as `joueur`, through the page or the application that holds the token; an agent never does, even through the application's window.
- **Revisions.** A write to a data scene gives the revision it read (`--expect rev_...`); a stale one is refused (`REVISION_PERIMEE`), so two agents never overwrite each other.
  Every named change can be reverted, and the scene has Undo and Redo.
- **Nothing in front of the person.** A game started by a tool runs on the private desktop, silent (`--audio-driver Dummy`), under a time limit, never with `--jouer`.
  The application started by an agent runs with `CALQUE_BACKGROUND=1` on a scratch profile (`CALQUE_PROFILE_DIR`).
  Blender only in the background (`-b`).
- **Nothing written into the person's data by a test.** Proofs work under a temporary `CALQUE_DATA_DIR` (and `CALQUE_DELIVERABLES_DIR`), or on a throwaway copy they remove.
- **The frame budget.** 144 frames per second as the goal, 60 as the floor (6.9 and 16.7 ms), judged on the reference PC Kevin chose on 18 December 2026: an RTX 3060 class card at 1920 x 1080 (`calque.py target`).
  Measures are taken on Kevin's machine, much faster; `game cadence` and `game costs` estimate them on the reference, with a low and a high factor, and the verdict takes the high one.
  The estimate says it is not a measure.

## How an agent works with it

Before anything on a place: `calque stage <place>`. Its stage says what the work computes and what it does not: at volumes, dressing or life there is no walk surface, no collision, no walk proof and no cadence; a command above the stage is refused (`ABOVE_STAGE`) with the way up.

Each recipe is a sequence of real calls; the arguments are those of [cli.md](cli.md).
Run them from the game repository with `python -X utf8 -B experiences/calque/calque.py`, written `calque` below.

### Shape a zone and walk it within minutes

1. `calque plan <zone> --out plan.png`: the zone seen from above, from its `zone.json`, without Godot.
   Each link says its walked length, its rise and its lock; a link the walker may cut straight says `shortcut_m`; the stations the place has not built yet are counted.
   Read the image: the route's length against the target, the climbs, the gestures.
2. Edit `zone.json`, then `calque apercu <zone>`: the walkable preview, without the stone, into `<zone>-apercu` (the dressed place is never touched), with the time of each step and the walk measured on the preview.
3. `calque game start res://ateliers/dedale/<zone>-apercu/Visiter.tscn` (or a place's name; a name two families share is refused, `AMBIGUOUS_PLACE`, and started as `family/name`), then `calque game stations`, `calque game station index=N`, `calque game screenshot path=... hud=false`, and `calque game stop`.
4. `calque plan <zone>` again: after the build, each link says `walked_m`, what the game's route really walked there, and the plan carries the route itself (`walked.path`).
5. Only once the layout is right, the stone: `pwsh -NoProfile -File experiences/methode-dedale/outils/chaine_dedale.ps1 <zone>`, then `retoucher_tuiles.py` for the tiles a correction touched.

### Measure a place against the budget

1. `calque game cadence <place>`: the place at 1920 x 1080 and at 640 x 360, every station with vsync off, the worst station measured again over 600 frames, what the cost follows (pixels or geometry), and `target_pc`, the estimate on the reference PC.
   The reception checklist's cadence case fails when `target_pc.passes_floor` is false.
2. To find what costs, on a running game: `calque game census seen=1 by=family` (what the camera draws from where it stands, by mesh family; a MultiMesh in view draws whole), `calque game gpu_steps` (the GPU time of each step of the renderer, the game started with `--gpu-profile`), `calque game lights`, `calque game shadow_costs`, `calque game perf uncapped=1` (draw calls per pass, and `spikes`: whether the hitches come from the GPU, the CPU or outside the frame's work; `trace=1` gives every frame).
3. To try a fix without touching the sources: `calque game trial ops=[...] label=n1 save=<dir>` sweeps the place as it is, applies the ops in one batch, sweeps again, measures the worst station over 600 frames, estimates both on the reference PC and undoes everything; `calque game trials <dir>` tabulates the trials kept.
   An op is `{"path": "@view/Monde/...", "property": "visible", "value": false}` or a selector `{"under": "@view", "match": "flore_*", "class": "MultiMeshInstance3D", "property": "multimesh:visible_instance_count", "value": 0}`; properties reach into resources (`environment:ssao_enabled`).
   An op may give `scale` or `add` instead of `value`, relative to each node's own value, and a selector may add a `regex` of names (`"regex": "_0_-?\\d+_-?\\d+$"`, the level 0 of the flora's blocks); an op may compute its change, `"action": "generate_lods"` or `"action": "occluder_from"`.
   Each sweep of a trial measures again over 600 frames Kevin's worst station and the reference PC's (`target_pc.worst.confirmed`), before and after alike.
   By hand: `calque game set ...` answers a token, `calque game undo token=...` gives it back.
4. `calque game costs <place>`: every recorded sweep, each with its estimate (`method: parts` scales the GPU's part apart from the rest of the frame); the application's Cost tab shows the same.
5. Measure on a quiet machine: the measures refuse (`GPU_BUSY`) while another program holds more than 10 % of the GPU, never measure over the person's game, and hold the weather (`calque game weather` reads it, `condition=Sec hold=true` sets and holds it), since in auto it turns from dry to rain every 270 s.
   A measure is also watched over its whole length: a Godot that starts during it (another agent's vignette) or a program on the GPU at its end refuses it (`GPU_CONTENDED`); measure again once it is done.
   An unlimited measure runs in rests of 0.5 s at 60 fps every 120 frames: on Kevin's machine a view drawn unlimited for about 1.5 s on end is then held at 120 Hz until the game ends; a measure the display held anyway says `paced` and is never recorded.

### Check that a change changes nothing it should not

1. Before: `calque game captures dir=C:/.../before` (every station out and back, the living lights held still, the weather's clock pinned so that the clouds and the sway are the same in every run, a live twin of each to tell what still moves by itself).
2. Make the change, start the game again, and `calque game captures dir=C:/.../after`.
3. `calque compare C:/.../before C:/.../after --out board.png`: which views changed, how much and where, most changed first, and a board for the person.
   To read one spot closely: `calque zoom <capture> --at x,y --with <the other capture>`: the same box of each, enlarged pixel for pixel, so a slit one pixel wide stays sharp.
4. To replay a walk on the version before without copying anything over the sources: `calque keep <place> --label "before ..."` before the change, then `calque game start <place> --scene <its id>` (`game state` says `scene_file`); a folder kept by hand works too.
   `calque kept <place>` lists the versions and which one the place is now, `calque kept <place> <id>` the files that differ, and `calque restore <place> <id>` puts the place back byte for byte, the place as it was kept first so that another restore undoes it.
   Files are stored once by digest: a version that only changed `lieu.scn` costs `lieu.scn`.
5. When the image may depend on the way in (the shadow atlas keeps a history): `calque game arrive dir=... stations=[5] from=[0,3]`, then compare the `from-NN` folders.

### Try a layout before writing it

1. `calque game models` lists the library's models; `calque game place model=<family>/<model> at=[x,y,z] on_floor=true` puts one down in the running place, with its collision; `calque game remove path=...` takes a node out.
2. `calque game cross middle=[x,y,z] toward=[dx,dz] width=3 fan=0.5 path=true`: is the passage closed, or open both ways, to the game's walker.
3. Nothing of this survives `game stop`: write the layout into the sources once it holds.

### Hand the work over to the person

1. `calque deliver <place> --title "..." --summary "..." --after DIR [--before DIR] [--cadence] [--pass "label | detail"] [--open ...]`: copies the captures of every station, compares before and after, attaches the latest cadence, the checks and the place's trail.
2. The person judges it in the application's Deliverables (Keep, Rework, Reject, a note), and can Play the place from there.
3. `calque deliverables [place]` and `calque deliverable <id>` read the verdict back.

### Work on a data scene (a study)

1. `calque scene <name>` (the Outliner, with `rev`, `undo` and `redo`), `calque entity <name> <id>`, `calque explain <kind>`.
2. `calque change <name> "<label>" ops.json --expect <rev>` applies a named change and renders it; `calque revert`, `calque undo`, `calque redo`, `calque style <name> <style> --expect <rev>`.
   Over HTTP, `POST /api/scenes/<name>/change` with `{"label", "ops", "expect", "render"}` does the same; `"render": false` changes without queueing a render.
   In the application, the Inspector's Details tab sets a measure or one axis of a position on Enter (`entity.set`, with `key` and a JSON `value`), under the writer's name.
3. `calque show <name>` gives the latest render's images; `calque taste <name>` the person's verdicts and preferences, to read before reworking a study.

### Drive the application

1. Use the installed application (`scripts/install.ps1`; `%LOCALAPPDATA%\Programs\Calque`, whose `appctl.exe` starts the `Calque.exe` beside it), or a build of `cd native; .\build.ps1 build -p desktop -p control` (`target\release\calque.exe`).
   Start it on a scratch profile, in the background, through the private-desktop launcher: `appctl launch --profile <dir> --background` run by that launcher.
   `CALQUE_SERVICE_URL` points it at a fake core (`fake-service --port <n>`) for a test; without it, it starts its own core.
2. `appctl --json commands` lists the commands with whether each can run now and why not; `appctl run <id> --arg k=v` runs one with the same rules as a click.
3. `appctl --json state <path>` reads the state (the Map's picked place, Live's measure, the walker...), `appctl click <id>` or `@x,y`, `appctl screenshot --out file.png`, `appctl quit`.

### Call the commands from PowerShell

PowerShell does not expand a variable inside an unquoted `[...]`: `feet=[$x,14,-7]` reaches the command as the text `[$x,14,-7]`.
Quote the pair, `"feet=[$x,14,-7]"`; the command line refuses an array or an object that is not JSON (`BAD_ARGUMENT`) instead of sending it.
Never discard the answer of a command that moves the walker (`| Out-Null`): read `ok`, or the exit code, 3 on a refusal, or the next capture is taken where the walker still stands (the scenes thread, 19 December 2026).

### Follow the other agent

`python -X utf8 -B experiences/calque/outils/lire_session.py lire --derniers 1` reads the latest exchange of the other conversation (the conversations are named in `experiences/calque/fils.json`), so one agent knows what the other did without being told.

### Walk a place in motion and find what jumps

1. `calque game start <place>`, then `calque game path from=0 to=4`: the walk between two stations as the game's walker can take it (its step rule, kept 0.5 m off the walls), its length, or `NO_PATH` and how close it came (a drop, a ladder, a closed passage).
2. `calque game film dir=<new folder> stations=[0,2,3,4]`: the walk filmed frame by frame along those paths, the clock frozen so that only the drawing can change.
   Read `off_floor` (frames with no floor under the eye) and `spots`, strongest first: each has a sheet (frame before, frame, frame after) in `jumps/`; a `pop` is a change that stays (a level of detail, a shadow, a culling), a `flicker` comes back at once.
3. Look at every strong sheet, then replay it with the game's walker (`calque game teleport`, `calque game walk direction=[x,z] distance=...`, `calque game screenshot`) before calling it a defect of the place: the film's path follows the walk's rule, not the walker's every step.
4. Compare two versions (the LOD copy of a rock and the rock) by filming the same stations in each: the same spots, frame for frame, mean the change adds no jump.
   `film.mp4` is the clip to show; `vertical=true` adds a 9:16 crop for a short, never enlarged.
   A walk over 3 000 frames (a round trip of the mine at 5 cm) is filmed leg by leg and joined; the answer says `legs`; a leg too long by itself is split at points of its own path.
   A leg the walk cannot take (a drop, a ladder) is left out as a cut, the parts on both sides filmed: the whole place in one call, `cuts` says where.
   With `clearance=true`, every frame's eye is measured against the drawn geometry: a frame under 5 cm sees through the faces.
   A film with a leg left out says `complete: false`; `film.json` keeps every frame's distance (`clearance_rows`).

### Size a door so that the walker cannot go round it

1. `calque game cross middle=<door's middle> toward=<crossing direction> width=<well past its ends> step=0.1 without=<the door's glob>`: the door's collision lifted for the measure, every crossing the walker finds and where it crosses the line; `door_closes_m` is a stretch a door must cover to bar them all (enough, not the least).
2. `calque game opening middle=... toward=... exclude=<the door's glob>`: along the door's line, the floor the walk reaches each side and what stops it, and the free distance to the drawn surface and the collision at the body's heights.
3. Change the door in the running game (`calque game set path=<door> property=scale|position`) and run `calque game cross` again without `without`: `closed` true, `crossed_across_m` null.

### Check that every station still reaches the others, and find the traps

1. On the version before a change: `calque game reach out=<before.json>` (start it with `calque game start <place> --scene <kept folder>` when the change is already made).
   One exploration on foot over the whole place, from every station: the matrix of walked lengths, the one-way links, the stuck places (no walk back to the home station).
   The answer names first the stations no other reaches (`unreachable_from_all`), those that reach none (`reaches_none`), and apart the stations set in the air on purpose, an overview camera (`stations_off_floor`); over 20 stations the matrix is left out of the printed answer and kept whole in `out` (`matrix=true` prints it).
2. Every stuck place is tried by the game's walker before it is reported: `walked_out` are the grid's mistakes; a `trap` is a place the walker walks into and cannot leave, with no gesture of the place near it (`gestures_near` names a drop, a ladder or a door within 3 m).
3. On the version after: `calque game reach against=<before.json>`: the links lost, gained and much longer, and for each link lost the first step the walk refuses now along the old path, why (`rise`, `drop`, `no_floor`, `water`, `thick_volume`, `blocked`) and what it belongs to.
4. With a lock open: `calque game gestures` lists the place's drops, ladders, barriers and doors; `calque game gesture id=<id>` plays one as the player's E, from where the player stands to play it (a barrier from the side it opens from; `side=closed` tries the other), and says whether the game aims it from there; then `calque game reach against=<before.json>` gives what the open lock gained (the mine's barrier of the roots' stair: 78 links, then 132).
5. `calque game holes`: the holes of the walk's floor inside the floor it reaches, each with `drawn_floor` (ground the eye sees and the foot does not find) and the nearest station; replay one with `calque game teleport` and `calque game walk`, and aim as the foot with `calque game raycast ... mask=walker`.

### Version a project, local first

A project needs no GitHub repository: an exploration is versioned on the machine, and goes to GitHub the day its owner decides.
Every other command works the same in a folder with no repository, a local one or a published one; where there is none, a render's provenance records no commit.

1. `calque version status [root=<folder>]`: whether the folder is versioned, and its mode: `none`, `local`, `remote` or `github` (with `ahead` and `behind` once published).
2. `calque version init`: a local repository, everything in a first commit, a `.gitignore` for Godot's caches when there is none; nothing leaves the machine.
3. `calque version save message="..." paths=["experiences/calque"]`: a commit of the paths named only, since other agents may be working in the same folder; `all=true` for everything. `dry_run=true` lists what it would record first: a folder sweeps in every change made in it, another agent's work in progress too, so name the files themselves when one works there. `calque version log` reads them back.
4. Only when the owner asks: `calque version publish [name=<repo>]` creates a private GitHub repository through `gh` and pushes to it (`dry_run=true` says what it would do); it refuses a file over 100 MB, which GitHub refuses.
5. Then `calque version sync`: pushes the local commits, or brings the remote ones; when both sides moved it refuses (`DIVERGED`) and says how to bring them together.

## How it is proved

| Proof | What it exercises | Needs |
| --- | --- | --- |
| `native/check.ps1` | format, lint, every test of the application (units, contracts on recorded answers of the core, views, the coverage rule that every control declares its node and every command has a case on the control surface), then this reference | nothing running |
| `epreuves/remote_proof.py` | every route of the game's remote through `calque.py game`, on a real game (the mine), with what each changed, the weather, trials, selectors and their undo, and the display's hold; a route added to the game without a case fails it | a free machine: it refuses while another Godot runs or another program holds the GPU; `--shared` runs it beside another agent's Godot, every route checked and the measures kept as functional proofs only (never beside the player's game); about 2 to 4 minutes |
| `epreuves/socle.py` | the scene core (revisions, conflicts, Undo and Redo, styles), the command line's verbs, the server's token and refusals, a render with its provenance | Godot for two renders |
| `epreuves/plan_proof.py` | the plan of a study and of a zone: lengths, rises, locks, shortcuts, walked lengths, stations built, the image | nothing running |
| `epreuves/apercu_proof.py` | the preview's command, its answer and its refusals | nothing running |
| `epreuves/livrables_proof.py`, `compare_proof.py`, `style_proof.py`, `paires_proof.py` | deliverables, image comparison, styles, blind pairs | nothing running |
| `epreuves/target_proof.py` | the reference PC's estimate, the stations a sweep measures again, the watch over a measure | nothing running |
| `epreuves/film_proof.py` | `game film`'s client (a long walk in legs, its jumps across the joints) and the command line's arguments | nothing running |
| `epreuves/stages_proof.py` | the stages: a new place at volumes, the walk proofs, a walked film and the measures refused before any call, looking let through, up to play only with the player's words, down freely, a sketch never playable, the feed | nothing running |
| `epreuves/keep_proof.py` | the versions of a made-up place: keep, keep unchanged, what a second version stores, the list and the differences, a restore byte for byte and its undo, the refusals | nothing running |
| `epreuves/zoom_proof.py` | `zoom` on made-up captures: the same box in each, a one-pixel slit kept sharp, the box kept inside the image, its refusals | nothing running |
| `epreuves/version_proof.py` | `version` in throwaway folders: init, saves of some paths, the log, publish as a dry run, sync against a bare repository standing for GitHub (push, pull, diverged), and the same with git off the PATH | git, nothing running |

The game repository's `.agents/workflow.json` declares the core's proofs, so the harness runs them when their files change.
[coverage.md](coverage.md) finds, for each entry of each surface, the proofs that name it; it is a search, so a hit is a pointer to read, not a guarantee.

## What is not done

This is the honest state on 18 December 2026; the [roadmap](../roadmap.md) has the details and the dates.

- **The Composer** (slice 11): asking an agent to change the open place from the viewport, with `@entity` mentions.
  Not started.
- **Editing from the application, in part.** The Inspector sets a number (a measure, one axis of a position or a lean) as a named change, since 18 December 2026; colours, words, a path's points and adding or removing an entity are still read only there, and the Map cannot drag an entity.
  The core's HTTP API takes any named change (`/change`), so these wait only for their controls.
- **Building from the application.** The preview, the full chain and the cadence measure are commands of the command line only; the application shows their results (Cost, Map, Deliverables) but cannot start them.
- **Live by hand.** The person's Play with sound, a click into the game and Shift+Escape back have not been tried by a person since they were built; agents prove Live through `appctl` only.
- **The reference PC is estimated, not measured.** No proof has run on an RTX 3060; the factors come from published benchmarks (`target_pc.json`), and a measure on such a card would replace them.
- **Cost tools still asked by the scenes thread.** The ops `generate_lods` and `occluder_from` change the running game only; making them part of a place's build is the assembler's job; `census seen=1 by=family` counts what the frustum and the ranges let through, by mesh family, but not what occlusion and each mesh's LOD remove; `gpu_steps` gives the GPU time of each step of the renderer, not of each object.
- **Why the display holds a long unlimited run is not known.** The remote avoids it by resting; the cause (the AMD driver, or Windows' compositor for a window on the private desktop) was not found, and another machine may behave otherwise; `paced` stays the guard.
- **Mixed languages in the core.** Some answers still use French keys (`apercu` answers `zone`, `lieu`, `etapes`, `erreurs`), and many messages are French sentences; the refusal envelope is English since 18 December 2026.
