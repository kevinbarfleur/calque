# Levelsmith desktop: road to the editor

Written on 17 December 2026, after Kevin validated the editor's direction (`docs/screens.md`, the review document `design/levelsmith-editeur.design` in the game repository) and the Live spike (`spikes/live-embed/README.md`).
It replaces the slice table of `brief.md` from slice 5 on; slices 1, 2 and 4 of the brief are done.
The goal is the application the mockups show (`docs/mockups/views/*.png`), built from real data at every step.

## Slices

| Slice | Content | Depends on |
| --- | --- | --- |
| 5 | **Editor frame.** The window becomes the editor of `screens.md`: toolbar in the title bar, project tree in the sidebar (Project overview, Studies, then Zones, Places and Library when the service serves them), viewport with Board / Live / Map, Outliner over Inspector on the right, dock with Activity, Changes, Runs, Jobs and Verdicts, status bar of facts. Read-only, from what the service serves today. | slice 4 |
| 6 | **Service API v2, read-only.** Zones, assembled places with their playable scene (`Visiter.tscn`), styles, the game's Godot engine, and each place's scene revision against its last render. In the core (`experiences/levelsmith/atelier/serveur.py`), the `service` crate, the fake service and the contract tests. | none |
| 7 | **Live.** Godot inside the viewport, as the spike proved: a `live` crate owns the process and the window (launch with `--wid`, placement, hide, close, keyboard handover, frame rate); the viewport's Live mode places it and surrounds it with its strip. Agents' launches stay silent on the private desktop. | 5, 6 |
| 8 | **Deliverables.** A manifest an agent writes when it hands work over (place, summary, scene, captures, walks, checks), served by the core; the Deliverables view with Play in Live and the owner's verdict. | 6, 7 |
| 9 | **Changes from the application.** Revert, style switch, verdicts and blind pairs, render and walk, with the application's own token; Diff and Revert in Activity and Changes. | 5 |
| 10 | **Cost and Map.** The GPU and frame-time measure of a place against the game's frame budget (144 frames per second as the goal, 60 as the floor, Kevin's rule of 17 December 2026); the plan of the place from its scene. | 6 |
| 11 | **Composer.** Asking an agent to change the open place from the viewport, with `@entity` mentions, through Hideout's agent client. | 9 |

## State, 17 December 2026

- Slice 5: in progress (a sub-agent restructures the desktop crate).
- Slice 6: done. `GET /api/places`, `/api/engine`, `/api/styles` and `render_state` on data scenes' vignettes, in the core (`atelier/catalogue.py`, `serveur.py`); `Client::places`, `engine`, `styles`; recordings by `scripts/record_routes.py`; three new contract tests.
- Slice 7: the `live` crate is done and proved (`crates/live`, its `probe` example run on the private desktop with the Creux des Verriers: window in 0.28 s, owned by the host, follows it after a move, hides and shows, closes in 0.6 s).

## State, 18 December 2026

- Slice 6 grew `GET /api/project` (name, branch, commit, modified), `short_title` on vignettes, and `Client::entity` (an entity's parameters, from the existing `/api/scenes/<name>/entity/<id>`).
- Slice 7 is in the application: Live in the viewport (`desktop/src/shell/live.rs`), commands `live.play` and `live.stop`, captures that paste the game's window (`remote/capture.rs`).
  Proved on the private desktop with the application itself, driven by `appctl` (`captures/slice-7/`): the Creux des Verriers runs in the viewport, first picture in 0.5 s, 60 fps (16.7 ms), silent; Board hides it, Live shows it again; after a move and a resize of the window it follows to the pixel; Stop closes Godot by itself in 0.55 s (code 0); killing the application ends Godot too (job object).
  Not tried by hand yet: the owner's Play with sound, a click in the game, Shift+Escape back.
  Open: Pause, speed and Eject (the game has no remote control yet); the command palette would open under the game (hide the game while an overlay is open).
- Slice 5b (sub-agent): grouped tree, Outliner by category, entity parameters in the Inspector, one-line dock rows, project name and commit; done (`captures/slice-5b/`, deviations in `screens.md`, "As built in slice 5b"). `check.ps1` green with Live: 1184 tests passed, 0 failed, 4 ignored. Release build for the owner's hand test of Live.

### The game's remote (slice 7b), 18 December 2026

Talos serves a query API on its running engine (`/entities`, `/perf`, `POST /raycast`); agents ask the game instead of scripting it.
Levelsmith now has the same for Godot, in three parts:

- **In the game**: `godot/levelsmith/remote/remote.gd`, an autoload of the game project, inert unless the game is launched with `-- --levelsmith-remote=<port>`.
  It serves JSON on 127.0.0.1: `GET /`, `/state`, `/perf`, `/stations`, `/nodes`, `/census`, `/lights`, `/get`, `/models`; `POST /pause`, `/speed`, `/station`, `/teleport`, `/walk`, `/look`, `/raycast`, `/sweep`, `/shadow_costs`, `/set`, `/freeze`, `/captures`, `/cross`, `/place`, `/remove`, `/screenshot`, `/quit`.
  `/perf` measures median, p95, p99 and max of the frame time, GPU and CPU time, draw calls and primitives of the 3D view, with vsync off on request, and gives a verdict against the 144 and 60 frames per second budget (`goal`, `between`, `under_floor`, or `held_by_vsync`).
- **For agents**: `levelsmith.py game start|state|perf|station|teleport|walk|look|raycast|nodes|screenshot|pause|speed|stop` in the game repository (`experiences/levelsmith/remote.py`), which runs the place on the private desktop, silent, under the common launcher's time limit, one game per actor.
- **In the application**: Live launches the game with a free port for its remote (`live::remote`, `Launch::remote`); the strip gains Pause and the clock's speed (¼×, ½×, 1×, 2×), the footer a second row with the frame's cost and Measure. Commands `live.pause`, `live.speed`, `live.measure`, with their rules and coverage cases (a stand-in game and a stand-in remote: `attach_stand_in`, `live::remote::fake`); `state.get` gains `live`.
  The process behind Live is now a trait (`Game`), so tests run a game without Godot.

Proved on the private desktop: the remote answered every route on the Creux des Verriers, headless and windowed; `levelsmith.py game` ran start, station, perf, walk, screenshot, stop, with no Godot left behind; the application, driven by `appctl` (`click` and `run`), paused and resumed the game, set ½× and ¼×, refused `scale=3` and a second measure while one runs, and measured the Creux from Live: frame 5.1 to 5.4 ms median, 8.0 to 12.1 ms p99 at 911×478, between the two budgets, 1300 to 1400 draw calls and 7.3 to 7.4 million primitives (RX 7900 XTX, vsync off).
`check.ps1`: 1195 passed, 0 failed, 4 ignored.

Next for the remote: entity bounds on screen for the Inspector; the walk's own probes (`sonde_pas_dans_la_roche.gd`) as remote routes when they are asked again.

#### What the Creux's cadence lot asked of the remote, 18 December 2026

The game's render agent measured the Creux des Verriers by hand and listed what it had to script itself.
Each is now a route, a `levelsmith.py game` verb and a row of the agents' README:

- `/perf` answers `passes`: draw calls and primitives of the 3D view, its shadows and the 2D canvas, so a shadow budget is read, not guessed.
- `/sweep` waits `settle_ms` (600 by default) at each station besides its warmup frames: the shadow atlas rearranges after about 500 ms, and a measure taken before it counts the rearrangement.
- `GET /census` counts what draws under the game's 3D view without the 2000-node limit of `/nodes`, grouped by its parts (`Monde/c-mine/Decor`, `Flore`...): meshes, multimesh instances, triangles, shadow casters, lights, particles.
- `GET /lights` lists every light with its energy, range, shadow, distance to the eye and the gap between its lit sphere and the eye.
- `POST /shadow_costs` turns one light's shadow off at a time and measures the frame: on the mine, the sun's shadow cost 1.0 to 1.3 ms of GPU and 355 draw calls, and the lamps' none (Godot keeps a positional shadow until something moves within its range).
- `GET /get` and `POST /set` read and change one property of a node, for a trial that does not touch the sources (types checked: `BAD_VALUE`, `NO_PROPERTY`).
- `POST /freeze` holds the living lights still by the game's own conventions (the map's `scintille` meta, a living light's `scintille` amplitude, a lamp's `_process`), and gives them back.
- `/screenshot` takes `hud: false` for the 3D view alone.
- A path without a leading `/` starts at the game's 3D view, and answers give paths in that short form.
- `levelsmith.py game start` writes Godot's own log (`--log-file`) and fails in seconds with `REMOTE_BROKEN` and Godot's error when the remote does not load, where it used to wait 240 s in silence (found when a syntax error of this lot did exactly that).

In the application, Live's measure reads `passes`: its line gives the shadows' share ("980 draw calls, 537 for shadows"), its automation value the three passes, and `state.get live.measure` gains `shadow_draw_calls`.
The Cost tab's rows give the shadows' share too, for sweeps recorded since (`CostRow::shadow_draw_calls`, optional).
Proved on the private desktop with `appctl`: Live on the mine measured 980 draw calls (443 view, 537 shadows, 25 canvas); a sweep recorded meanwhile by `levelsmith.py game cost` showed in the Cost tab without a restart ("944 draw calls, 507 for shadows").
At 1600 pixels wide with the Inspector open, the measure's line still cuts its last fact (the resolution), which the automation value keeps.
`check.ps1`: 1209 passed, 0 failed, 4 ignored.

#### The probes the agents wrote by hand, as calls, 18 December 2026

Fourteen probe scripts were written for the Creux's cadence alone, and a 238-line one for a barrier of the Pas de l'Arche.
What they repeated is now called:

- **Comparable captures.** `POST /captures` (`levelsmith.py game captures dir=...`) takes the 3D view at every station, out and back, after a wait by the clock, the living lights held in one same state from one run to the next (`/freeze` now resets a lamp script's clock, takes one step and stops it, the probes' method: on the Creux, 69 lights at the same energy and place across two runs), and a second capture of each view two seconds later in `live/`.
- **Comparison.** `levelsmith.py compare <before> <after> --out board.png` (`experiences/levelsmith/compare.py`) pairs two folders by name and says which views changed, how much and where (the largest patches and their boxes), with a board before | after | change for the player. Two runs never match pixel for pixel (the painted pass's grain, wind, water and clouds run on the shader clock, which Godot 4.8 cannot hold), so it compares reduced four times and sets aside what moved between a capture and its `live/` twin, then the isolated specks. On the mine: two runs of the same version, 0 views changed out of 8 while the wind moved a quarter of the camp's pixels; a lamp turned blue, 45 to 51 % at its station and 0.8 % at the camp 24 m away, the largest patch on the doorway it lights.
- **Is a passage closed?** `POST /cross` (`game cross middle= toward= width= fan= path=`) crosses a passage with the game's own walk: straight lines over its width both ways, slanting lines, a detour from where a crossing stopped, a path each way. On the vire du jas: the delivered layout closed (0, 0, 0), its moving block taken out open both ways, the probe's verdict, in about 3 s.
- **Trying a layout without a bake.** `GET /models`, `POST /place` and `POST /remove` put a library model down in the running place, collision included, or take a node out; lost when the game stops. The block of the vire du jas taken out and put back by `place`: open, then closed again.

- **Does the image depend on the way in?** `POST /arrive` (`game arrive dir= stations= from=`) reaches each target station from each `from` station and captures it into `from-NN/`, lights held, so that `compare` answers between two ways in. The shadow atlas hands its slots out in the order lights come into view and keeps them; the Creux's `sonde_histoire.gd` and `sonde_pres.gd` did this by hand.
- **The reception checklist's cadence case.** The sweeps recorded so far ran at the launch size (1280 x 720), while the checklist asks 1920 x 1080 and 640 x 360. `levelsmith.py game cadence <place>` starts the place at each size, sweeps it, stops it, and says what the cost follows (the ratio of the medians: the geometry up to 1.15, the pixels from 1.5, both between). A sweep's worst p99 over 120 frames rests on one or two hitches (the mine at 1920 x 1080: 21.1, 15.7 and 16.0 ms over three sweeps, its median steady near 9 ms), so the verdict comes from the worst station measured again over 600 frames. The two sweeps share a `cadence` id in `couts.jsonl`, and the Cost tab names the other size and what the cost follows under the shown sweep.

The remote now serves 27 routes. What remains to the probes: merging a lamp's pieces at run time.

### A place's cost, station by station (slice 10, first half), 18 December 2026

The game's rule asks every place to be measured while walking before it is handed over.
That measure is now one call.

- **In the game**: `POST /sweep` on the remote visits every station of the place, lets it settle, measures it with vsync off and answers one row per station (median and p99 of the frame, GPU and CPU time, draw calls, primitives, verdict), the place's verdict being its worst station's p99.
- **For agents**: `levelsmith.py game cost` runs the sweep on the game the actor started and records it in `experiences/levelsmith/donnees/couts.jsonl` with the commit, the adapter, the resolution and the actor, and in the activity feed (kind `cost`); `game costs [place]` lists the records.
- **In the service**: `GET /api/costs[?place=]`.
- **In the application**: the dock's Cost tab, no longer disabled. For an open zone or place, its last measure: a summary line (worst p99 and where, verdict, median of the stations, resolution, adapter, commit, actor) and one row per station with its verdict's dot. For any other item, each measured place's last verdict, worst first; a click opens the place. The activity feed reads a cost as a sentence ("Fil de l'outil measured Le Moutier de la reculée: under 60 fps, worst p99 32.7 ms") and a click on it opens the place; `activity.open` now accepts any entry whose study or place the tree lists. The disabled command `dock.cost` is gone: `dock.tab tab=cost` replaces it.

Proved: `check.ps1` 1197 passed, 0 failed, 4 ignored (a contract test on the recorded `/api/costs`, a view test of the tab from the recording, a feed test of a cost entry); in the application on the private desktop, driven by `appctl`, the list, a click opening the Creux, its 17 stations, the Moutier and the mine, a click on a cost in the feed opening the mine.

First measures (1280×720, vsync off, RX 7900 XTX, other agents' chains running at the same time):

| Place | Stations | Verdict | Worst p99 | Median of the stations | Note |
|---|---|---|---|---|---|
| Le Creux des Verriers | 17 | under 60 fps at 9 stations | 49.9 ms, Vers la ville basse | 12.4 ms | 4000 to 5800 draw calls and 19 to 24 M primitives at the bad stations, CPU 7 ms or more |
| Le Moutier de la reculée | 22 | under 60 fps | 32.7 ms, Galerie haute | 11.0 ms | |
| La mine du camp | 13 | between 144 and 60 fps | 14.5 ms, Vers Hautecombe | 7.8 ms | GPU bound: GPU 6.5 to 8 ms, CPU about 1 ms, 18 to 28 M primitives |

Next for slice 10: a sweep from the application (Live, on the open place) and the history of a place's measures (is it getting better).

### The Map (slice 10, second half), 18 December 2026

The plan of a study's scene seen from above, for the owner and for the agents.

- **In the core**: `plan.py` reads a data scene and answers its plan: the extent, the ground as a grid of colours from the scene's palette shaded by its relief (2 m cells, 120 at most a side), each entity's footprint by id (disc, polygon, line or dots, with its layer, colour and whether it is hidden), the views' cones (eye, target, reach, half angle) and the lamps, with warnings for what it could not place.
  `GET /api/scenes/<name>/plan`; `levelsmith.py plan <name> [--out plan.png]` writes the same plan as an image, which an agent can read without the application.
- **In the `service` crate**: `Client::plan` (none for a recipe study) and the types `Plan`, `PlanGround`, `PlanShape`, `ShapeForm`, `PlanView`, `PlanLamp`.
  The fake serves the recorded plan of V06.
- **In the application**: the viewport's Map mode draws the open study's plan, north up, fitted to the viewport, with a scale bar of a round length.
  The ground is muted toward a dark grey so the entities read over the fields; the plan is clipped to its extent (a mountain's foot or a long cone stops there, never over the overlays); the names of the buildings and of the views sit on dark plates, a name that would cover another moving down past it.
  A click on an entity selects it in the Outliner and the Inspector (`outliner.select`); the selected entity is outlined and named in the theme's link blue, which reads over the fields in either theme.
  Three layers show or hide (`map.layer layer=entities|views|grid`, the chips at the top right).
  The plan is read again when the scene's revision changes, the older one drawn meanwhile with the header saying so.
  `state.get` reports under `map` the layers, the plan's revision, where it lies in the window and each entity's centre there in logical pixels, so an agent clicks an entity by its id (`appctl click @x,y`).
  A zone or a place has no scene to draw yet: the Map says so and points to Live.

Proved: `check.ps1` 1239 passed, 0 failed, 4 ignored (the picking of the topmost entity, never a mountain; the names making room; the coverage case of `map.layer` on the recorded plan; the Map drawn in the view tests); the core's trial `epreuves/plan_proof.py` 0 failures in 16 cases; in the application against the fake, at 1320 by 860 and 1600 by 1000: the plan of V06 drawn, a click on the mill and on the barn selecting them in the Outliner and the Inspector, the grid shown and the views hidden by their chips (`captures/slice-10/map-overview-1600.png`, `map-selected-1600.png`, `map-layers-1600.png`).
Seen and fixed while playing it: the hills' feet ran over the title bar and the mode switch, two names covered each other by the mill, and the selection was drawn in the theme's primary colour, white in the dark theme like every other name and near black in the light one over a map that stays dark.
Then a click on bare ground clears the selection (`outliner.clear`, also in the palette, refused when nothing is selected); `check.ps1` 1240 passed, 0 failed; in the application, the mill selected by a click, then nothing after a click on the ground, and `outliner.clear` refused again with its reason.
Then the zones of the dedale have their plan too, from their author source: `plan.place_plan(name)` reads `experiences/methode-dedale/<name>/zone.json` (the ground coloured by the height of its masses, each place of the graph a disc or its room's rectangle, each link a line through its waypoints, the main route warm and the secondary pale, the walls, towers, exits and landmarks) and the game's stations from `godot/ateliers/dedale/<name>/carte.json` (eye at the feet, cone along the camera's yaw, named by the ids the Cost tab and the remote use; a station is not named over its place of the same id).
`GET /api/places/<name>/plan` (404 `PAS_DE_PLAN` with its repair for a place without a zone.json); `levelsmith.py plan <zone> [--out plan.png]` when no data scene bears the name; every shape now says whether it is named (`label`), a link its `route`, a place its `height`.
In the application the Map draws an open zone the same way; a zone has no Outliner, so a click picks a place or a link on the Map itself and the header names it ("Recette, room, 14 m"); `state.get` reports it under `map.selected`; an assembled place says it has no plan.
Proved: `plan_proof.py` 31 cases, 0 failures (15 new, the buildings named and on the mine: one shape by id for each place, link, wall, tower, exit and landmark, links through their waypoints north up, the routes told apart, discs and rooms at their size, each station at its feet looking where the game's camera looks, the same revision for the same sources, the refusal, the command line and the route); `check.ps1` 1242 passed (a contract test of both plans, a view test of the zone's Map); in the application against the fake, the mine drawn and the Recette picked (`captures/slice-10/map-zone-picked-1600.png`), a place without a plan saying so.
Then the walker: while a zone's game runs in Live and the Map shows that zone, the application reads where the walker stands and looks from the game's remote (`GET /state`, five times a second, off the window's thread, only while the Map shows the running place) and draws it, an amber disc at its feet with a dart where it looks; `state.get` reports it under `map.walker` (feet, heading, where in the window) and under `live.walker`.
Proved: `check.ps1` 1245 passed (the walker read from an answer, its heading turned onto the plan); in the application against its own core, on the private desktop, the mine started in Live, the Map shown, the walker drawn at the camp looking north, then walked 8 m north and turned east through the remote (`POST /walk`, `POST /look`) and drawn there, 34 px higher, its dart east (`captures/slice-10/walker-start-1600.png`, `walker-moved-1600.png`, `walker-moved-detail.png`).
Then Go there: on the Map of a zone whose game runs, a place picked with a click shows a Go there button beside the header, and `map.go [place=<id>]` puts the walker at that place's centre, half a metre above its height so the game finds the floor (`POST /teleport`, off the window's thread, keeping the heading); the place given is picked, so the header names it, and a place with no floor under it is said under the game.
The command is refused while the Map is hidden, no game runs, the game has no remote, the Map shows another zone than the one running, or nothing is picked.
Proved: `check.ps1` 1246 passed (a case on the control surface: the mine running with a stand-in remote, the Recette picked by a click, then `map.go place=chantier-haut`).
Proved against the game, 18 December 2026 at 14 h 50, on the private desktop with the application's own core: the mine running in Live, its Map shown; `map.go` without a pick refused ("Pick a place on the Map first."), `map.go place=recette` put the walker on the Recette's station (-26, 14, -8, heading 170.5, as the game's station), then the Chantier haut picked by a click and Go there clicked put it on its station (4, 13, -12, heading 97.6, the game's remote saying the same), the Live view framing what the station frames (`captures/slice-10/go-there-map-1600.png`, `go-there-live-1600.png`).
Two faults were seen there and fixed.
The press on Go there went through to the Map under it, which took it for bare ground and cleared the pick before the button's release, so nothing happened; a layer's chip cleared a zone's pick the same way.
The header and the chips now occlude the Map (a coverage test clicks the chip, then Go there, and checks the pick and the walker from a stand-in remote; it failed before the fix).
And the walker kept its heading, facing a wall: Go there now takes the game's station of the same id when the zone has one, its eye and the way it looks, and the place's centre otherwise.
A `map.go` asked before the game has loaded the place is answered by the game ("the place is still loading") and said under it.

Then the plan measures what a tracing is judged on, asked by the agent who builds the zones after its first use (the Cluse du Riau was too short, and the plan did not say by how much).
Each link of a zone carries its walked length through its waypoints, the height drawn evenly from one end to the other (`length_m`), its rise from a to b (`rise_m`), its lock and its gesture, in the game's English prompt when it has one ("Open the hurdle") or said from its lock ("Opened from a", "Closed for now"); a gesture with a pose is a shape of its own where the game puts its model, at its height; `routes` sums the main route, the secondary ones and the other links (length, climb, drop, links, gestures).
The PNG writes each place's height beside its name, each route link's length and rise at its middle, and the routes' totals in a band under the plan; names move down past those they would cover.
In the application the Map's header says the main route's length and climb ("main route 292.7 m, climbs 16 m"), and what is picked on a zone shows in a plate of its own under it, with Go there beside it ("escalier-des-racines, stair, main route, 58.5 m, +16 m, Opened from a"); the first try put it in the header, which then ran under the Board, Live and Map switch, and was moved.
Then the stations follow the zone, a flaw the same agent found as soon as it lengthened the Cluse: the plan drew the built place's stations, which no longer stood where the changed zone.json puts its places.
The dedale's rule for stations is now a function (`jeu_dedale.stations(zone)`, its output byte for byte the same on the mine, the Cluse and the Pas de l'Arche), and the plan draws the stations the zone gives now, each `built` when the place in the game has it at the same feet (5 cm) and heading (half a degree); a warning counts those not built, and the Map's header says "7 stations not built", their cones drawn empty in amber, until the place is built again.
Proved: `plan_proof.py` 42 cases, 0 failures (the mine built as its zone says; the lengthened Cluse's 16 stations by the dedale's rule, the 7 that moved or are new not built, the warning); `check.ps1` 1248 passed (the header's count).

Then the drawn length against the walked one, asked by the same agent after its first round on the Cluse: 53 m of switchbacks drawn up a 36 degree scree were walked as 20 m, since the walker climbs straight up to 50 degrees, and the plan could not tell before building.
Before building, a link whose waypoints lengthen it by more than 30 % over the straight line between its places, when that line is no steeper than the walker climbs (`dedale.RISE_PER_M`, read from the dedale), says `shortcut_m`, what the walker walks if nothing blocks the line; ladders, drops, bridges and tunnels are walked as built.
After building, the plan reads the route of the built place (the zone's own or its `-apercu`, the one built from the zone as it is, else the newest) and shares it among the links and places: each step of the route goes to the place it lies in or to the nearest link (`walked_m` on each link and route, `walked` on the plan: the place, whether it is current, the game's route length, the part in the places).
A station is now built when the dressed place or its apercu has it where the zone puts it, and a warning says, place by place, how many differ.
The PNG writes "47.6 m +7.63, walked 36.2" (or "may cut to 26.4" before building) and the walked route under the totals; the application's header adds "walked 204.3 m" and a picked link says "walked 36.2 m" or "may be cut to 26.4 m".
On the Cluse after its second round, the shepherds' ramp is drawn 47.6 m and walked 36.2 m: the cliff the agent made holds the walker on it, where a straight line would give 26.4 m.
Proved: `plan_proof.py` 46 cases, 0 failures (each link's cut against a count of its own, on the mine and the Cluse; the built route shared among links and places to the length the game stores, 122.1 m and 199.7 m; the stations built in either place); `check.ps1` 1250 passed (a picked link before and after building).

Then the walk's measured path on the plan, the last item left on the Map: `walked.path` is the built place's route, leg by leg, a point every metre and a half, drawn as footsteps (light dots ringed dark, so they read over the routes' warm and pale lines; the first try drew an amber line, lost on the main route) on the PNG and on the Map's new Route layer (`map.layer layer=route`, shown by default).
The Map's header now says the plan's revision alone; the zone's route measures (main route, climb, walked route, stations not built) sit in a plate of their own under it (`viewport.map.measures`), the picked shape under that: the measures had pushed the header under the Board, Live and Map switch.
On the mine the footsteps show what the measures said: the game's route goes from the camp up to the Recette, the Chantier haut and the Carrefour, then back down to the Brèche, and leaves the stair of the roots to the second pass.
Proved: `plan_proof.py` 48 cases, 0 failures (the path leg by leg against the game's route); `check.ps1` 1250 passed (the Route layer shown and hidden, the measures' plate); in the application against the fake (`captures/slice-10/map-zone-route-1600.png`).

Proved for the measures: `plan_proof.py` 39 cases, 0 failures (on the mine and on the Cluse: each link's length, rise and lock against a count of its own, the routes' sums, each place's height, the hurdle where the game puts it with its prompt, the locks said); `check.ps1` 1247 passed (the picked link's sentence); in the application against the fake, the mine's Map with its route and a picked stair (`captures/slice-10/map-zone-measures-1600.png`, the Cluse's PNG `plan-cluse-measures.png`).
Still to do: the walk's measured path drawn on the plan, and dragging an entity, which waits for the scene's writes by entity.

### Writes from the application: Revert and Diff (slice 9, first part), 18 December 2026

Talos's rule: every change that landed carries Diff and Revert.
The core could already revert a named change (`POST /api/scenes/<name>/revert`); the application now does it too.

- **Who writes.** The application always starts its own service and gives it a fresh token (`LEVELSMITH_JOUEUR_TOKEN`); its writes are the person's (`joueur`) with that token. An application an agent starts writes under `LEVELSMITH_ACTEUR`, or as `unnamed agent` in background mode: an agent never writes as the person, even through the window. A service named by `LEVELSMITH_SERVICE_URL` takes no write as the person. The service crate: `Writer`, `Client::writing_as`, `Client::revert`, `ServiceError::Refused` (code, the core's sentence, its repair).
- **Revert.** On an unfolded change in Changes (`change.revert change=<id>`), on a change of the feed (`scene=<name> change=<id or revision>`), and on the selected entity's last change in the Inspector (`entity.revert`). One write at a time; a toast says how it ended: the new change and the render queued, or the refusal in the core's words with its repair (`REVERT_CONFLIT` when a later change touched the same field).
- **Diff.** On a change of the feed (`change.diff`): opens its study if needed, then Changes with the change unfolded, its operations before and after, its entities marked in the Outliner.
- **In the core.** The service takes the person's token from its launcher, serves a refusal's sentence apart (`message`), and the feed names a change by its id (`change`), since a revision repeats after a revert. The revert of a revert reads « rétablit « … » » instead of nesting « annule « annule « … » » ».
- **Fixed on the way.** An entity's last change is now found by the operations that touched it, not by revision (a revert brings an older revision back: the Outliner named c2 for a mill whose last change was c4). A run read while it rendered, without its images, is read again when the feed says its render ended (the board said "no image" after every render watched live).

Proved: `check.ps1` 1203 passed, 0 failed, 4 ignored (contract tests against the fake service, which now reverts as the core does, the owned fake believing only its token, rule and coverage cases for the three commands); the core's trial `epreuves/socle.py` 0 failures, with two new cases for the application's token; in the application on the private desktop, driven by `appctl`, on a throwaway copy of the mill (`zz_epreuve_appli`, removed afterwards with its history, renders and feed lines): a conflict refused with its sentence and repair, a revert from Changes (render queued and shown when done), a revert from the Inspector, Diff from the feed.

### Undo and Redo of the scene (slice 9, second part), 18 December 2026

An editor's Undo over a history that several actors write and that is never rewritten.
The rule lives in the core, once, so that the application, the CLI and the agents find the same steps (`scene.steps`):

- Every revert records the change it reverts (`reverts`). A change is live unless a live change reverts it.
- **Undo** reverts the scene's latest live edit (a change that reverts nothing), by anyone: two Undo walk back through the history instead of redoing the first.
- **Redo** reverts the latest live revert of an edit, unless an edit came after it: a new edit, by anyone, clears the Redo, as in an editor. A revert from the Changes list counts as an undo, so Redo brings it back.
- The core serves the two targets in the Outliner (`undo`, `redo`: id, label, actor), takes `POST /api/scenes/<name>/undo|redo` (refusals `RIEN_A_ANNULER`, `RIEN_A_REFAIRE`), and the CLI has `levelsmith.py undo|redo <name>`.

In the application, the toolbar's Undo and Redo and the commands `scene.undo` and `scene.redo` act on the open study's scene, with Ctrl+Z and Ctrl+Shift+Z.
Their tooltip names the change each would revert; disabled, it says why (no scene, nothing to undo or redo, no writer, a write under way).
The chords are bound outside text fields only (`Scope::OutsideText`, key context `TextEntry`): a field keeps its own Ctrl+Z. The first proof in the application found Ctrl+Z in the Outliner's search undoing the scene; a source rule (`tests/text_context.rs`) now keeps every text field in that context.

Also found by playing it and fixed:

- A render under way was taken for the latest render: the board emptied ("no image for this light and view") and the status bar said "Render of an unknown revision" for the seconds of each render. The core marks a run without its record as `rendering` and names the latest finished run as the vignette's latest; the board shows the latest finished run unless the person chose one, and the run lists say "Rendering" (or "Unfinished" for an older one cut short).
- After a revert, "scene is 3 changes ahead" when one change was: the core's render state looked for the render's revision from the start of the history, where the revert's revision first appeared. It now looks from the end.

Proved: `check.ps1` 1208 passed, 0 failed, 4 ignored (the core's rule ported to the fake service and tested on the trial's sequence, a contract test of the Outliner's targets and the routes, rule and coverage cases for both commands, the chords, the board's default run); the core's trial `epreuves/socle.py` 0 failures with ten new Undo and Redo cases (two Undo walk back, two Redo come back, an edit clears Redo, the CLI, a refusal over HTTP); in the application on the private desktop on a throwaway copy of the mill: Undo by the button and by Ctrl+Z, Redo by Ctrl+Shift+Z and by the button, the labels « annule » and « rétablit », Ctrl+Z inside the search field leaving the scene alone, the board keeping its image while a render runs.

Next for slice 9: the style switch, render from the application, verdicts and blind pairs.

### Verdicts on a render and blind pairs (slice 9, third part), 18 December 2026

The owner judges renders from the application instead of the web Atelier.

- **In the core**: `GET /api/pairs[?name=]` lists the answers on blind pairs (`noyau.pairs(name)`, `levelsmith.py pairs [name]`); a pair's activity entry names its view and both sides' light and run (`left_light`, `left_run`, `right_light`, `right_run`) beside the older `detail`.
- **In the `service` crate**: `Client::verdict`, `pair_next`, `pair` and `pairs`; `BlindPair`, `PairSide`, `PairAnswer` and `Winner`; the activity entry's `variant`, `view`, `winner` and sides.
  The fake service takes a verdict on a run and lists it, draws pairs from the recorded runs' images in a fixed order skipping those answered, takes an answer and lists the answers.
- **In the application**: the verdict band over the dock's Verdicts tab (`verdict.scope`, `verdict.give`) and blind pairs on the board (`pair.start`, `pair.left`, `pair.right`, `pair.equal`, `pair.stop`, the last four on Left, Right, Down and Escape in the new key context `Pair`); `docs/screens.md`, "Viewport" and "Dock", as built.
  The feed reads a verdict ("Main sent V06 back for rework, run 13, on arrivee under matin-de-brume") and an answer ("Fil de l'outil preferred matin-de-brume of run 12 over matin-de-brume of run 13 on V06, champs").

Proved: `check.ps1` 1231 passed, 0 failed, 4 ignored (contract tests of the verdict on a run, on a deliverable and of a blind pair; rule and coverage cases for the seven commands; the feed's sentences; the last pair's line); the core's new trial `epreuves/paires_proof.py` 0 failures in 20 cases (pairs drawn from V06's renders, answers by an agent and by the player with the token, refusals that write nothing, the lists, the feed's fields, verdicts on a whole run and on one light and view), and `livrables_proof.py` still 0; in the application, the verdict band: This view and light, a note typed, Rework clicked, written to the copy's `verdicts.jsonl` under the agent's name with its toast, the field emptied, the list showing it with Rework's glyph (it showed a check for every choice; fixed); and on the private desktop, driven by `appctl`, against its own core over a throwaway copy of the data (`LEVELSMITH_DATA_DIR`), on V06's 13 real runs: the pair drawn by a click on Blind pairs, answered by the Left key, by a click on Right is better and by the Down key, each answer written to the copy's `paires.jsonl` under the agent's name with its toast, the next pair a different view, the feed's sentence, Escape back to the board, the view at 1600 by 1000 and 1320 by 860.
Found by playing it and fixed: the Blind pairs button first sat in the pickers' row and slid under the mode switch; the sides' words floated on the grey above letterboxed images; the feed showed the core's raw line ("Pair: V06, matin-de-brume/… contre …"); the last pair's line did not say which view it judged while the next pair showed another.

Then the dock's Verdicts tab lists the answers too (`verdicts.show`, chips Verdicts and Blind pairs with their counts, `docs/screens.md`, "Dock"), read again when the feed brings a verdict or an answer; `check.ps1` 1232 passed, 0 failed; in the application, five answers listed newest first and a sixth appearing as soon as it was given.

For the agents, the core now sums up the person's taste (`levelsmith.py taste [name]`, `GET /api/taste[?name=]`): study by study, the person's verdicts and latest notes, and from the blind pairs how often each light and each run was preferred (a pair counts for a light when its sides differ by light, for a run when they differ by run), the agents' answers counted apart.
It is the first step of the calibrated judge of the plan: an agent reads it before reworking a study instead of guessing.
`paires_proof.py` checks it (0 failures).

Render from the application is built (`render.start`, the title bar's Render and the board's Render now): `POST /api/render` queues the open study under the writer's name, one write at a time, and the rule refuses a second render of a study whose render waits or runs (`RENDER_UNDER_WAY`) or anything but a study.
The fake serves `POST /api/render` and `GET /api/jobs` with the renders queued since, waiting.
Proved: `check.ps1` 1234 passed, 0 failed, 4 ignored (contract test of a render queued under its writer and refused under the person's name without the token, the rule's unit test, the coverage case); in the application against the fake service (no Godot started): Render clicked, the toast, the job in the fake's queue under the agent's name, Jobs 1 and "1 job waiting or running", Render and Render now disabled, `render.start` refused again with its reason (`captures/slice-9/render-queued-1600.png`).
Still to prove against the core: the render ending and the board showing run 14, which starts Godot.

The style switch is built: the core serves `POST /api/scenes/<name>/style` (`{"style", "expect", "render"}`, answers `{change, written, job}`, refuses `EXPECT_REQUIS`, `REVISION_PERIMEE`, `STYLE_INCONNU`), proved without Godot by `epreuves/style_proof.py` on a throwaway scene (0 failures in 17 cases); the client's `style`, the fake's route with the same refusals, and the title bar's picker (`style.choose`, required `style`), refused on anything but a read scene, during another write, for an unknown style or the current one.
Proved: `check.ps1` 1236 passed, 0 failed, 4 ignored (contract test of the refusals and of a style given, the rule's unit test, the coverage case); in the application against the fake: the menu of styles, doux picked, the toast "Style doux, c12: le style « doux », The scene renders again.", the render counted in the queue and Render disabled meanwhile, the current style, an unknown one and a zone refused with their reasons (`captures/slice-9/style-picker-1600.png`, `style-given-1600.png`).
Two defects seen and fixed: the toast's caption cut off, and the fake not counting the render a write on a scene queues.

Proved against the core, 18 December 2026 at noon, in a window when no agent timed a chain: the application on the private desktop with its own core over a throwaway copy of V06 (`zz_epreuve_rendu`, removed afterwards with its renders, its board and its history; the feed in a throwaway `LEVELSMITH_DATA_DIR`), driven by `appctl`.
Render clicked, the render ended in about 5 s and the board showed run 1 with the render's revision equal to the scene's; then doux picked in the title bar's picker, the named change, the render queued by the write and ended, the board on run 2 of 2, "Render up to date" (`captures/slice-9/render-ended-1600.png`, `style-rendered-1600.png`).
Seen and fixed while playing it: the feed said "Style doux written into aucun lieu", the core's French inside the application's sentence; the core's style line now carries `style` and `places` as fields, and the application says "Style doux written into no place" (a view test, `check.ps1` 1243 passed, 0 failed; `style_proof.py` still 0 failures).
The core's foundation trial `epreuves/socle.py` (0 failures, a render with its provenance) and the remote's `game arrive` on the mine (station 3 reached from stations 0, 3 and 12, three captures in 10 s) ran in the same window.
Then Play in Live from a deliverable (`deliverable.play`): a deliverable of the mine handed over by `levelsmith.py deliver` into a throwaway store (`LEVELSMITH_DELIVERABLES_DIR`, `LEVELSMITH_DATA_DIR`), opened and selected in Deliverables, Play in Live clicked, the mine running in Live in the window (first picture in 0.2 s, 120 fps), Stop closing it, no Godot left.

### Deliverables (slice 8), 18 December 2026

An agent's hand-over becomes one object the owner judges, instead of a chat message with paths.

- **In the core**: `livrables.py`, `levelsmith.py deliver <place> --title --summary --before <dir> --after <dir> [--cadence] [--pass/--fail/--open "label | detail"] [--ticket] [--featured]`.
  The core copies the captures, compares before and after station by station (`compare.py`), counts the stations captured against the place's stations, attaches the place's latest `game cadence`, and keeps the place's activity since its previous deliverable as its trail.
  Manifests in `donnees/livrables.jsonl`, verdicts in `donnees/verdicts-livrables.jsonl`, images under `~/Documents/etudes-jeux/notre-jeu/levelsmith/livrables/<id>/`; `LEVELSMITH_DATA_DIR` and `LEVELSMITH_DELIVERABLES_DIR` move them for trials.
  Only the person's verdict (actor `joueur`, with the token) sets the state; an agent's goes to `other_verdicts`.
- **In the `service` crate**: `Deliverable` and its parts, `Client::deliverables`, `deliverable_image`, `judge`; the activity kinds `deliver`, `deliverable-verdict`, `captures`, `cross`, `place` and `remove`.
  The fake service serves a recording made from real captures of the Creux des Verriers and the mine (`recordings/deliverables.json`) and takes verdicts as the core does.
- **In the application**: the Deliverables page (`docs/screens.md`, "Deliverables", as built) and five commands, `deliverables.filter`, `deliverables.select`, `deliverable.station`, `deliverable.judge` and `deliverable.play`; `deliverables.open` is built.

Proved: `check.ps1` 1219 passed, 0 failed, 4 ignored (rule and coverage cases for the six commands, a view test of the page on the recording); the core's trial `epreuves/livrables_proof.py` 0 failures; in the application on the private desktop, driven by `appctl`, over a throwaway copy of the data (`LEVELSMITH_DATA_DIR`): the page at 1320 by 860 and 1920 by 1080, a station chosen, a note typed, Keep and Rework written under the agent's name and kept apart (state still waiting, toast saying so), a hand-over in the Activity feed opening its deliverable.
Found by playing it and fixed: at 1320 by 860 the detail was 240 points wide and the verdict under the fold; the list now narrows, the right column folds into the detail, and the verdict follows the pictures. The first toast said "Kept" in the success hue for an agent's verdict that changes nothing.

### The reference, the remote's proof and the reference PC, 18 December 2026

Kevin asked whether the tool is complete, and for a reference of every command and tool, written down for good, that would let him judge it.
`docs/reference/` is that reference, and its pages are written from the sources by `scripts/reference.py`, so that they cannot drift: the command line's help as it prints it, the core's routes from the server's docstring, the remote's from its `ROUTES` table, the application's commands from the table itself (a desktop test, `the_reference_lists_every_command_as_it_is`, exports it into `docs/reference/data/app-commands.json` and fails when it changes without its reference), `appctl`'s help, and the tools of the build chain as each describes itself.
The generator checks each page against what the code dispatches (a verb the command line answers but its help does not name, a route the remote serves but its table does not list) and, for each entry, searches the proofs that name it.
`check.ps1` gained a step, `reference`, which fails when a page is stale or an entry undocumented.
`docs/reference/README.md`, written by hand, is the agents' guide: the parts, the rules every call follows, the recipes as sequences of real calls, the proofs, and what is not done.

Its first count was the useful part: 56 entries no automated proof exercised, among them 14 routes of the game's remote, proved by hand when they were built and never since.
`epreuves/remote_proof.py` (game repository) now starts the mine on the private desktop and calls every route through `levelsmith.py game`, checking what each answers and what it changed in the game (the walker at the station's feet, the property set and read back, the model put down then gone, the captures on disk); a route the game lists without a case fails it, and it refuses to start while another Godot runs.
37 cases, 0 failures, 72 s, no Godot left behind.
`socle.py` gained the command line's remaining verbs (render, list, runs, show, diff, entity, history, redo, appliquer, verdicts, activity, target, deliverable, game places): 49 cases, 0 failures.
Both are declared in the game's `.agents/workflow.json`.
Coverage now: 0 entries without a proof.
The reference also showed the command line refusing with French keys (`erreur`, `réparation`) where the HTTP API says `error`, `code`, `message`, `repair`; the command line now answers the same envelope, and `explain` answers `kind`, `meaning`, `repair`, `required`, `optional` (the core's seven proofs updated: 197 cases, 0 failures).

The reference PC, Kevin's decision of the same evening: the modest cards most Steam players use, the game comfortable on them.
From the Steam Hardware Survey of November 2026 (read 18 December): an RTX 3060 12 GB (second card of the survey, 3.57 %), 6 to 8 cores (8 cores 29.00 %, 6 cores 27.13 %), 16 GB (41.39 %), 1920 x 1080 (49.92 %).
The measures stay on Kevin's machine (RX 7900 XTX, Ryzen 9 7950X); the core estimates each sweep at 1920 x 1080 on the reference (`target_pc.py`, `target_pc.json`): a station's frame scaled by whichever of its GPU or CPU time bounds it, the GPU time by 2.6 to 3.5 (game averages and a GPU-bound benchmark, sources in the file), the CPU time by 1.31 (PassMark single thread); the verdict takes the high factor.
`levelsmith.py target`, `game costs` and `game cadence` give it (`target_pc`); the Cost tab gains a line ("On the reference PC (RTX 3060 class at 1920 x 1080), estimated: under 60 fps, worst p99 40.9 to 55.0 ms at carrefour-bas, bound by its GPU, 13 of 13 stations under 60 fps"), or says why a sweep at another size is not estimated.
The first estimates are severe: the mine and the Cluse fall under 60 fps at every station on the reference, 28 to 74 ms at the 99th percentile, bound by the card (the mine draws 448,896 multimesh instances and 59.8 million triangles).
The game's AGENTS.md and the reception checklist judge the floor on the estimate now.
The Cost tab follows: when a sweep is estimated on the reference, each station's row opens with its reference p99 ("Reference p99 39 to 52 ms · here 9.5 ms median ..."), its dot and its verdict are the reference's ("under 60 fps on the reference"), and so is the place's row in the list of every place; a sweep at another size keeps the measured verdict and says why it is not estimated.
Seen in the application on the mine at 1600 x 1000 through `appctl`: the reference figure was cut off at the end of the line when it came last, so it comes first.
`check.ps1`: 1252 passed, 0 failed, the reference current.

### Setting a number from the Inspector, 18 December 2026

The reference's first honest gap was that the application could not change what it showed: the core's HTTP API reverted, undid, redid and restyled, but took no named change, which only the command line applied.
`POST /api/scenes/<name>/change {"label", "ops", "expect", "render"}` now does (`serveur.py`): `scene.change` behind it, so the same refusals (`EXPECT_REQUIS` for an agent, `REVISION_PERIMEE`, `PARAMETRE_INCONNU`, `ENTITE_INCONNUE`, and `CHANGEMENT_VIDE` for a body without a label or an operation), and a render unless `render` is false; the answer carries the critics' warnings.
The client's `change`, the fake core's (which checks the entities against the recorded Outliner, and says it does not know each kind's parameters), and a contract test follow it.
In the application, a command, `entity.set` (`key`, and `value` in JSON), checks a selected entity of a read scene, a writer, a JSON value and, once the entity's parameters are read, a value it does not have already (12 and 12.0 are one); the core checks the key against the kind.
The Details tab's measures and each axis of a position or a lean are fields: Enter sets the number with the parameter's other numbers as they are, whole numbers without decimals; a text that is not a number, or a refusal of the rule, says why under the box, and the row keeps its label on the first line.
While it writes, the field is busy; then a toast names the change and what the critics found ("Height set · c12: noyer h = 12 · The scene renders again."), and the scene, its entities at the new revision, the queue and the feed are read again.
Seen in the application against the fake core through `appctl` (focus, type, Enter): the change posted with the revision read, the render queued under the agent's name, "abc" refused under its box, and the palette refusing the value the noyer has.
Not yet: colours, words, a path's points, adding and removing an entity, and dragging on the Map.
The reference's table of pages is now written by `scripts/reference.py` between two markers of its hand-written README, so its counts follow the sources too.

### Measures the display held, 18 December 2026

The scenes thread, using the reference as its manual to find what costs on the mine, found its trials useless: from a game's second sweep on, every station's median sat at exactly 8.35 ms, the baseline included.
Reproduced on the mine through `remote_proof.py`, with two new cases: after two sweeps and a shadow comparison in the same game, an unlimited `perf` gave 8.351 ms, and the game ran with vsync.
The cause: each station of a sweep turned vsync off and on (`_perf` gave the mode back on leaving), so the swap chain was rebuilt twice a station; after that, on the private desktop, Windows held the window at 120 Hz although its screen reported 240 Hz.
The game a tool starts now runs without vsync from its start (`--disable-vsync`, documented for Godot 4.8) and held at 60 frames a second (`--max-fps 60`); a measure lifts only `Engine.max_fps`, by depth, so a sweep and a shadow comparison lift it once and two measures at once give it back once; `/state` says `max_fps`.
A measure now says when the display held it anyway: `paced`, when its median sits on a common screen's period (the reported one is not enough), its frames barely vary and it lasts well beyond its GPU time; its verdict is `held_by_display`.
`game cost` and `game cadence` refuse to record such a measure (`PACED_BY_DISPLAY`), and `game costs` flags the old ones (`paced`, the stations) without estimating them on the reference PC: of the twenty recorded sweeps, one, the scenes thread's Cluse at 12 h 22 (8 of 12 stations held), the mine's and the Cluse's 1920 x 1080 sweeps clean.
The Cost tab says it first ("Not a measure: the display held 8 of 12 stations at the screen's rate..."), and Live words the verdict.
Each response of the remote leaves in one write (the scenes thread suspected the two writes for its slow calls; they measured 14 ms a call by direct request, 20 ms after).
After: the same proof gives 4.44 ms after two sweeps, 40 cases, 0 failures, 44 s.

### The hold found, the weather held, trials, 18 December 2026

The first fix (no vsync from the start) did not hold: the scenes thread's next series was held at 8.35 ms from its second sweep again, in a game run with `--disable-vsync`, and `perf` said `during: {vsync_mode: 0, max_fps: 0}`.
Not reproduced by time alone (a perf every 4.7 s over 260 s), nor by idle gaps (2 to 45 s), nor by two default sweeps, at 1280 x 720 or 1920 x 1080.
Reproduced by the cadence's 600-frame confirmation, then isolated: a view drawn unlimited for about 1.5 s on end is held at 120 Hz, its GPU slowed with it, until the game ends; 240 frames pass, 360 tip over in their second second, four 120-frame perfs back to back too, while twenty of them each followed by 0.5 s at 60 fps stay free.
The cause is not known (no Chill entry in the driver's global settings; a per-application profile or the compositor of a window composed on the private desktop remain); the remote now keeps every measure under it: unlimited runs of 120 frames with a rest of 0.5 s at 60 fps between them (`runs` in `/perf`), a rest first when a measure follows another within 0.5 s, and sweep stations settling at 60 fps.
After: a 1500-frame perf, twenty perfs back to back and the scenes thread's whole trial sequence stay free; `remote_proof` gained the 600-frame case.
The 200 ms a call were `remote.call` finding the actor's game with `tasklist`; `_alive` now asks Windows directly: 20 ms a call.
The weather: in a tool's game the library's climate runs its auto episode (dry 120 s, then mist, drizzle, shower, torrent, lull, every 270 s) under the measures; `GET`/`POST /weather` reads and sets it as the game's weather desk does and holds it (`held_by_tool` in `climat.gd`, two lines), and sweeps, shadow comparisons, captures with freeze and arrivals hold it for their length; each measure carries its `weather`, `game cost` records it, the Cost tab says it.
On the mine's first station the rain costs about 0.1 ms.
The scenes thread's wishes from its blind trial of the reference: `game trial` (before, ops, after, the worst station over 600 frames, both on the reference PC, captures, undone, nothing recorded), `target_pc` on `game cost record=false`, `/set` by selector and in batches checked before any change with an undo token (`/undo`), indexed properties into resources, the aliases `@view`, `@scene`, `@camera`, and the help's real defaults.
Still open from that list: a census of what is drawn rather than what exists, grouped by family; GPU time per pass; and the estimate's method (the gap between the p99 frame and the median GPU time is scaled by the GPU factor).

### Where the hitches come from, the estimate in parts, the trials' table, 18 December 2026

The scenes thread's second series, by `game trial`, found the mine's floor failing on hitches, not on medians (10.9 to 12.4 ms on the reference), and asked two questions: scale only the GPU's part of the p99, and say where the hitches come from.
`/perf` now answers `spikes`: the frames beyond 1.25 times the median, each the GPU's or the CPU's when either's time rises within two frames of it (the GPU's time is read back a frame or two late), else `outside` (driver, compositor, a wait); `by_source` counts them, `share_of_p99` splits the p99's excess between them; `trace=1` adds every frame; each sweep station carries the summary, and `couts.jsonl` rows record it with the GPU's and CPU's p99.
`target_pc.estimate_row` scales in parts: the bound (GPU or CPU time, each by its factor) plus the rest of the frame beyond both by the CPU factor, for the median and the p99; a row recorded before keeps the whole-frame scale, and `method` says which (`parts`, `whole_frame`, `mixed`). On a row like the mine's worst station (4.26 ms of frame for 3.34 of GPU) the high p99 goes from 21.0 to 16.2 ms.
`game trial` rows say `paced` and their spikes; `trial save=<dir> label=` keeps an answer, `game trials <dir>` tabulates them; the help gives an op's shape.
`remote_proof`: 55 cases, none failing (the last run's figures were taken while Kevin played another game, 50 % of the GPU, so only its functional cases count).
Measures now refuse while another program holds more than 10 % of the GPU's 3D engine (`GPU_BUSY`, `remote.gpu_others`, Windows' GPU counters, about 2 s), and `remote_proof` refuses to start: Kevin's other game had made the mine read 7.4 ms of GPU instead of 4.35, and nothing said so.
The Cost tab says a station's hitches after its figures ("7 hitches, p99 from outside the frame 60 %, GPU 38 %", `StationSpikes`), and the reference PC's line says when an older sweep scaled its whole frame (`TargetEstimate.method`); `check.ps1` 1256 passed, built at Idle priority while Kevin played, the release build left for later.
`game path` finds the walk between two stations or points inside the running game (A* on a 50 cm grid by the walker's own step rule, kept off the walls by a margin, straightened; 19 ms camp to pit in the mine, the breach's drop refused as `NO_PATH`), and `game film` walks it frame by frame with the clock frozen, then reports the frames with no floor under the eye and the spots where the image jumps: a pop calm around it before and after, or a flicker back at once; motion near the eye and things crossing the frame's edge are not jumps (from 113 false jumps on the first walk to 0 on a calm descent; an inserted pop and flicker both found). With ffmpeg, a clip and a 9:16 crop. On the mine it showed the LOD rock adds no pop along 95 m, and found a view through the rock that the game's walker confirmed.
`game census seen=1 by=family` counts what the camera draws from where it stands (box in the frustum, within the visibility range, on the camera's layers; a MultiMesh culled whole), grouped by mesh family, with the nearest distance: the mine's camp receives 13.1 M of its 59.8 M triangles at full detail, the bare rock first (54 pieces, 2.4 M). Occlusion and each mesh's own LOD are not counted.
`game gpu_steps` gives the GPU time of each step of the renderer from the timestamps Godot captures between its steps (`RenderingDevice.get_captured_timestamp_*`), which it captures only under `--gpu-profile`: `game start <place> --gpu-profile` passes it, and without it the route answers `NO_TIMESTAMPS`. At the mine's camp the depth pre-pass costs nearly as much as the opaque pass (1.8 against 2.4 ms, under another game's load), a lead the census alone did not give.
`/set` ops may compute their value: `{"action": "generate_lods"}` makes each MeshInstance3D's levels of detail in the running game (`ImporterMesh.from_mesh`, `generate_lods`), undoable by the token, so a `game trial` tries LODs without copying the place. Mine: 219 meshes, 6.2 M triangles, 702 levels in 9.4 s; the renderer's steps at the camp from 5.3 to 4.0 ms under another game's load, 5.3 again after the undo.
With the GPU free again (19 December, 3:30), `remote_proof` passed 62 of 62 in 127 s, every route of the night included, and the release build was redone.
`{"action": "occluder_from"}` adds under each mesh an occluder from one of its levels of detail and turns on the 3D view's occlusion culling, which the project setting never reached: it applies to the window's viewport, and the game draws in a SubViewport that keeps it off. Mine: draw calls 4 to 23 % fewer and triangles 3 to 26 % fewer by station, the junction from 25.6 to 19.0 M; 11 of 12 captures unchanged. A trial's two sweeps, and a cadence's, measure again over 600 frames Kevin's worst station and then, while the reference PC's estimate finds its worst at a station measured over 120 frames only, that one (at most 4): a GPU-bound station is the reference's worst without being Kevin's, and the first rock trial took its verdict from 120 frames. The baseline is measured again as well, so before and after rest on the same measure (`target_proof.py`, no Godot).
`/set` ops may give `scale` or `add` instead of `value`, relative to each node's own value (numbers, ints rounded, vectors), and selectors may add a `regex` of names: a trial moves a family whose nodes each hold their own value (the flora blocks' ranges) without flattening it.
A measure is watched over its whole length (`_Watch`): any Godot that starts during a sweep or a confirmation, polled twice a second from Windows' process snapshot, or any program over 10 % of the GPU at its end, refuses it (`GPU_CONTENDED`). The guard at the start had let another agent's vignettes into two mine trials.
Filmed walk of the mine with the rock's levels of detail and occluders against the plain mine, same path (stations 0, 2, 3, 4, 1 896 frames): the same four spots at the same frames, so neither adds a pop; the one strong spot is the known view through the rock east of the junction.
`game film` films a walk the game refuses as too long (TOO_LONG, over 3 000 frames) leg by leg and joins its frames, poses and off-floor frames (`legs` in the answer; `film_proof.py`, no Godot).
`/clearance` measures how far eyes or points are from the drawn geometry (64 rays against each MeshInstance3D's triangles), and `game film clearance=true` measures every frame; `/raycast drawn=true` hits the drawn surface and says `unseen_by_physics` when it comes before any collision. The scenes thread's fix of the mine's wall was proved by this measure, which it computed by hand. The command line refuses an array or object that is not JSON: PowerShell leaves `$x` unexpanded in an unquoted `[...]`, which made a refused teleport look like a stale screenshot.
`game start <place> --scene <folder | lieu.scn>` loads another version of a place for one run (a folder kept before a change, read in the place's stead), `state.scene_file` says which; the scenes thread had swapped `lieu.scn` by hand.
`game film` films a whole place in one call: legs the walk cannot take (drops, ladders) become `cuts`, and a leg too long by itself is split at points of its own path; on the mine, stations 6 to 9 in 3 688 frames, and with `clearance=true` it found the path through a leg of the headframe.
`game reach` explores a place on foot once from all its stations: the links between every pair (the mine's 156 in 2 s), the stuck places tried by the walker itself (two real traps found in the mine), and against another version the links lost with the step refused; the step rule shared with `path` and `film` now holds each 8 cm step of the walker, so a 50 cm cell no longer climbs a 60 cm riser.
`game cross` gives each detour's route and where it crossed the line, and with `without` lifts a door's collision to say how far a door must reach; `game opening` measures a door's line (floor reached, free distance at the body's heights). The Moutier's siphon door, 3.8 m from the graph, must cover z 9.53 to 13.99 to close the passage.
`game holes` finds the holes of the walk's floor inside the floor it reaches (the mine: 26 before the scenes thread's fix of the assembler, 5 after, in 5 s); `game raycast mask=walker` aims as the foot; `game teleport` names the floors of its column when it finds none.
`version` versions a project local first (Kevin, 19 December 2026: an exploration must not need a GitHub repository): `init`, `save` of named paths, `log`, and only when the owner asks `publish` (a private GitHub repository through `gh`) then `sync`; every other command works without a repository or without git (`version_proof.py`).
Tried outside the dédale (19 December 2026): Aubépine's first zone (106 stations), the hamlet of the slope (39) and the willow pond (7) answer every command of an agent's day, from start and captures to reach, holes, film and census; reach on the first zone takes 4 to 5 minutes and its holes search 100 s. What it showed: `game start` started at random one of two places named `pre-d-essai` (now `AMBIGUOUS_PLACE`, `family/name`), `reach` printed 11 236 lengths and counted the overview cameras as unreachable (now `stations_off_floor`, the matrix left out over 20 stations). `remote_proof.py --shared` runs beside another agent's Godot.
`game gestures` and `game gesture id=` play a place's gestures as the player's E does, by the game's own `agir()`, from a point within reach and on the right side: the mine's barrier refuses from the far side and is cleared from its own, its well's ladder refuses from the top, opens from the bottom and is climbed, and `reach against` then counts 132 links instead of 78. The command line sent every new GET route by POST until it was listed; `remote_proof` now checks that list against the game's.
`zoom <capture> --at x,y --with <other>` cuts the same box of several captures and enlarges it pixel for pixel: the scenes thread cropped its V10 renders by hand twice to read a slit at the foot of the arch (`zoom_proof.py`).
`keep`, `kept` and `restore` keep a place's folder aside, compare it and put it back byte for byte, files stored once by digest; `game start <place> --scene <id>` plays a kept version. The scenes thread kept its versions in folders by hand and restored the Arche and the Cluse's preview "byte-identical, hashes checked" by hand (`keep_proof.py`; the willow pond, 92 MB, kept in 1 s).
`game reach against=` walks again only the lost links' old paths, sent in parts under the game's 1 MiB limit (the Arche's 3 MB reference was cut without a word; 174 lost links now each name what blocks them), and a request over the limit is refused as `TOO_LARGE` (413) instead of cut. The full remote proof passes, 80 cases, gestures included (19 December 2026).
Stages of a place (`stages.py`, Kevin's decision of 19 December 2026): plan, volumes, dressing, life (the workshop), play and delivery (the reception). `stage <place>` says what the stage shows, its products (the contract a build reads: draft or fine rock, rained or placed stones, walk surface, collision, levels) and the commands it allows; a game command above the place's stage is refused (`ABOVE_STAGE`), up to play or delivery only with the player's words. The 37 places playable before were recorded at play; a new place starts at volumes, a sketch at dressing (`stages_proof.py`). Next: the builders (the dedale's assembler, the rock sculptors) read `products`, and a product is made again only when its inputs changed.
`game captures` pins the weather's clock (`temps`, `vent_champ`, `vent_derive`, before each frame is drawn): two runs of a place drew other clouds, and `compare` counted the sky of 27 views of 52 as changed on the Pas de l'Arche. On the willow pond, two runs with nothing changed: 3 views of 7 changed and 50 to 77 % of each image set aside as living with the clock free; 0 and 0 % pinned.
`game teleport` says on a floor whether the walker can walk on (`can_step`): a step tried in eight headings by the walk's rule, each refused with why; in a trap of the first zone all eight are refused. The scenes thread learnt it only from the next walk.
`game reach` runs one search a station on every core (WorkerThreadPool), the edges' lengths computed once and the heap written out: the first zone's lengths took 205 s and take 4.2 s, the whole call 265 s and 93 s, the same matrix, paths, stuck places and traps; `ms_by_phase` says where the time goes. The graph's build (68 s there, physics queries cell by cell) is what remains.
A deliverable records its place's stage, first of its checks: a dressing without walk proofs is whole, a delivery without its cadence leaves the cadence open (`livrables_proof.py`).
`game state` also gives the session `game start` recorded (`started`, port, place, the version played): the scenes thread looked there for `started` and found none.
`game reach profile=true` times each kind of the graph's physics queries (`graph_queries`): the water's limit took 30 s of the first zone's 62; kept by cell while the graph is built, the graph takes 36 s and the whole call 60 s, the same links. `game cost`, `trial`, `reach` and `cadence` refuse a key they do not know (`BAD_ARGUMENT` with the keys they take) instead of dropping it. `remote_proof --shared` also runs while another program loads the GPU, its measures then functional proofs only.
Open: making the rock's levels and occluders part of the mine's build, Kevin's decision (the scenes thread used an opt-in of the assembler and a copy of the place), a census of what is drawn, GPU time per pass.

## Rules for every slice

- Real data only; an area without data says so in words, never with invented values.
- Every control runs a command of the table, reachable by `appctl`; `check.ps1` stays green.
- Captures of each slice through `appctl` with the window in the background, compared with the mockup of the same view.
- Builds through `native/build.ps1` and `native/check.ps1`; at least 85 GB free before a full check, and the size of `native/target` reported after each slice.
