# Levelsmith desktop: screens

Proposal of 17 December 2026, second version.
The first version (four sections, a list beside a detail) gave a gallery; the owner rejected it the same day ("une galerie basique avec les vignettes à gauche", not organised by project).
This version lays the application out as an engine editor around the place, after the study of Talos's editor in `docs/talos-study.md`.
Mockups: `docs/mockups/views/`, drawn by `docs/mockups/views.py` (kit in `docs/mockups/kit.py`) with real data of the game project.
The owner reviews and annotates them in Hideout, in `advanced-roguelike-prototype/design/levelsmith-editeur.design`, built once by `docs/mockups/presentation.py`; later rounds refresh its images with `views.py --publish`.
Nothing is built in the application before the owner validates the design there.

## Principles

- **One project, one workspace.**
  The application opens a project (today the game repository) and everything on screen belongs to it.
- **The place is the centre.**
  The viewport takes most of the window; tools dock around it and fold away.
- **The application shows the data model, it does not hold it.**
  Every screen reads the Levelsmith core through its local API, and every action is a named change or a job of the core, so the command line, the agents and the application stay at parity.
- **Only facts.**
  "Rendered", "Applied", "Reverted", "render 3 changes behind" appear once the core confirms them.
- **Hideout's design system, unchanged.**
  Tokens, components, title bar, translucent sidebar, composer, palette, control surface.
  Hue marks state only.
- **Interface copy in English.**

## Layout

| Area | Contents |
| --- | --- |
| Title bar | Hide sidebar, project switcher; Undo, Redo; **Render**, **Walk**, **Stop**; the scene's style; the open item's name; window buttons |
| Sidebar (project tree) | Search (Ctrl+K); **Project overview**; **Deliverables** (with the count waiting for the owner); **Zones** (A Carrière ... G Creux des Verriers); **Places** (assembled places, with their style); **Studies** (the vignettes, with run counts and the attention dot); **Library** (Styles, Archetypes, Flowers, Grounds, Covers) |
| Viewport | Modes **Board**, **Live**, **Map**; overlays: view, light and run pickers, Compare, facts about the render, thumbnails of the run, the selection marker, the composer to ask an agent |
| Right panel | **Outliner** (entities grouped by kind, `#id`, author of the last change, visibility; critics count) over the **Inspector** (tabs Details, Style, Place) |
| Dock | Tabs **Activity**, **Changes**, **Runs**, **Jobs**, **Verdicts**, **Cost**, **Log**; Hide |
| Status bar | Service, Godot version, render state against the scene revision, agents, Live updates, Follow agent, game repository commit |

## Viewport

- **Board.**
  The selected render, full bleed.
  Left and Right change the view, Up and Down the light, as in the web Atelier.
  The pickers at the top left name the view, the light and the run; **Compare with** puts an older run beside it (Split View) on the same view and light, both following each other.
  The thumbnails grid (lights by views) sits at the bottom left.
  When the scene has moved on since the render, a fact says so in the waiting hue: "Rendered at rev_2ee5d3d9, scene is 3 changes ahead".
  The entity selected in the Outliner is marked where the render sees it.
- **Blind pairs** (`docs/mockups/views/review.png`).
  The board shows two images of the same view of the study side by side, from two runs or two lights, sides drawn at random by the core, without saying which is which.
  Left is better, Can't tell and Right is better answer, on Left, Down and Right; the two sides are then told and the next pair comes.
  As built in slice 9 (18 December 2026, captures in `captures/slice-9/`):
  - **Blind pairs** at the top right of the board, beside the mode switch, runs `pair.start`; the pair takes the board's place and holds the keyboard (key context `Pair`).
  - Each image keeps its 16:9 with its side's word on a plate over its corner; the heading counts the answers given since the first pair.
  - `pair.left`, `pair.right` and `pair.equal` write the answer (`POST /api/pair`) under the writer's name; an application an agent drives answers under the agent's name, and a toast says so.
  - Under the buttons, the last pair is told with its view: "Last pair, du-moulin: Fil de l'outil chose the right, fin-d-apres-midi of run 13, over matin-de-brume of run 12."
  - Escape, or Back to the board (`pair.stop`), returns to the render.
  - When no pair is left (every view answered, or none with two runs or lights), the board says so in words.
  - Not built: the tinted Keep, Rework and Reject of the right column beside the pair, and the title bar's "blind pair 1 of 4" (the core draws one pair at a time and does not know how many are left).
- **Live.**
  The place running in Godot inside the window, to walk it.
  Levelsmith starts Godot with `--wid <its window>` and keeps Godot's window over the viewport, as the Godot editor does with its running game; the spike of 17 December worked with the game's own scene (`spikes/live-embed/README.md`).
  Godot's window is an owned popup above Levelsmith's, so nothing is drawn over the game: the controls (Live, the scene, Board / Live / Map, Pause, Restart, speed, Eject) sit in a strip above it, the hint in a strip below it, and the player's position on the plan moves to the Inspector.
  Switching to Board or Map hides the game without stopping it.
  The owner's Play is heard (`-- --jouer`); what an agent launches runs on the private desktop with the Dummy audio driver.
  Still to try by hand: keyboard and mouse handover (click in the game, Shift+Escape back).
- **Map.**
  The plan of the open study's scene seen from above, as the core draws it (`GET /api/scenes/<name>/plan`): the ground in the scene's palette shaded by its relief and muted, each entity's footprint, the views' cones with their names, the lamps, north up, a scale bar at the bottom left.
  The plan is clipped to its extent; the names of the buildings and the views sit on dark plates and make room for each other.
  A click on an entity selects it in the Outliner, a click on bare ground clears the selection; the selected entity is outlined and named in the link blue.
  Chips at the top right show or hide the layers Entities, Views, Route (a zone's built route, as footsteps) and Grid (10 m); the header at the top left names the plan's revision, and says when the scene has moved on while the new plan is read; under it, for a zone, a plate with its route measures, then the picked shape.
  A zone of the dedale is drawn from its graph (`GET /api/places/<name>/plan`): its ground by the height of its masses, its places and links, the main route warm and the secondary pale, the game's stations as cones; the header says the main route's length and climb, and the built place's walked route when it is current; a click picks a place or a link on the Map, named in a plate under the header with its kind, its height or its length and rise, and its gesture.
  While the zone's game runs in Live, the Map draws the walker where it stands and looks, as the game's remote says it, and a picked place shows Go there beside its plate under the header, which puts the walker on it (`map.go`): on the game's station of the same id, looking where it looks, or at the place's centre.
  For a recipe study or an assembled place, the Map says why there is no plan.
  Still to come: the walk drawn on the plan, and dragging an entity.
- **Composer.**
  Hideout's composer floats over the bottom of the viewport: "Ask Main to change this place", with `@entity` mentions from the Outliner.

## Deliverables

What the agents handed over, newest first, filtered by default to those waiting for the owner's verdict.
A deliverable names its place, says in two sentences what changed, shows a before and after at one station and every station as thumbnails, and offers **Play in Live** (the delivered scene in Levelsmith's Live view), **Open the place** and **Watch the walk**.
The owner answers with Keep, Rework or Reject and a note for the agent.
The right panel lists what the deliverable holds (scene, captures, walks, boards) and the checks the agent ran; the dock keeps the agent's trail, file by file.

As built in slice 8 (18 December 2026, captures in `captures/slice-8/`):

- An agent hands a lot over with `levelsmith.py deliver` in the game repository; the core serves `/api/deliverables`, the images under `/deliverable-img/<id>/<file>`, and takes the verdict on `POST /api/deliverables/<id>/verdict`.
- The tree's Deliverables row counts what waits for the owner's verdict, with the attention dot; it opens a page, like the overview (`deliverables.open`, or `tree.open item=deliverables`).
- The list filters Waiting, Kept and All (`deliverables.filter`); a row shows the featured capture, the place, the title, the state and the agent (`deliverables.select`).
- The detail shows the title, pills for the place, the agent, the time and the state, **Play in Live** (`deliverable.play`: the place opened and played) and **Open the place** (`tree.open`), the two sentences, one station before and after with the word and the station on a plate over each picture, and the share of the view that changed.
- Under it, the six most changed stations in one row; a click shows that station before and after (`deliverable.station`).
- Then the verdict, right after the pictures as in the mockup: Keep, Rework and Reject with a note field (`deliverable.judge`).
  Only the owner's verdict sets the state; an application an agent drives writes under the agent's name, the core keeps it apart, the page shows it as "Fil de l'outil said rework, which does not count", and the toast says so.
- Then the trail: the place's activity since its previous deliverable.
- The right column holds what the deliverable holds (scene, captures, board, ticket, commit), the checks the agent listed or the core added (captures at N of M stations, the comparison, the cadence), the reception checklist's cadence, and the place's earlier deliverables.
  When the window leaves the detail less than 560 points beside it, the list narrows to 300, then the right column's sections go into the detail: the checks and the cadence after the verdict, what it holds and the earlier deliverables after the trail.
- The Activity feed reads a hand-over ("Main handed Le Creux des Verriers over: …"), a verdict on a deliverable, captures, crossings and tries; a click on a hand-over or a verdict opens the page on that deliverable.

Not built: Watch the walk (no walk is recorded with a deliverable yet), the dock's Trail, Walks and Log tabs under the detail (the trail is a section of the detail), the tinted Keep, Rework and Reject of the mockup (the design system's buttons have no tinted variant; each has its glyph), and the link to the reception checklist.

## Right panel

- **Outliner.**
  The scene file, its entity count and revision; entities grouped by kind (Buildings, Trees, Hedges, Water, Relief, Paths, Effects); each row with its name, `#id`, the last change that touched it (c5 Main) and a visibility eye.
  A **Critics** tab lists what the critics raise (`VUE_OBSTRUEE`, `VUE_ENCOMBREE`).
- **Inspector, Details.**
  Name and `#id`, kind and role chips (Repoussoir of Arrival); the parameters as fields, sliders and swatches; the last change that touched the entity with its author, time and revision; **Frame in board**, **Isolate**, **Revert c5**.
  Editing a value makes a named change when it is committed, never a silent write.
- **Inspector, Style.**
  The style chain (jeu, doux, doux_sols, doux_pre, doux_fleurs), the settings of each step, its reason, and **Apply**.
- **Inspector, Place.**
  The archetype, the stations, the places this study dresses, the render provenance (commit, Godot version, source hashes).

## Dock

- **Activity.**
  Everything the agents and the owner did, newest first; filters with counts (All, Changes, Renders, Styles, Failures) and an author picker; finished changes with **Diff** and **Revert**, steps dimmer, renders with their thumbnails.
- **Changes.**
  The named changes of the open item, each disclosing its operations.
- **Runs.**
  Every run with its time, author, duration, provenance and images; picking one opens it on the Board.
- **Jobs.**
  Renders and measures waiting or running, with progress.
- **Verdicts.**
  The owner's verdicts and blind pairs; giving a verdict on the current render.
  As built in slice 9: a band over the list gives the verdict on the render the board shows, "Verdict on run 13", on the whole run or on its view and light (`verdict.scope`), Keep, Rework or Reject with a note (`verdict.give`), and says under whose name it is written when an agent drives the application.
  Under it, two chips with their counts, Verdicts and Blind pairs (`verdicts.show`): the verdicts with their choice's glyph, or the answers on pairs, newest first, each with its study and view, what was preferred over what ("preferred matin-de-brume of run 13 over fin-d-apres-midi of run 12"), who answered and the note; a click opens the study.
- **Cost.**
  The last GPU measure of the place, opening on one sentence ("grass 60 % of the frame, trees under 5 %"), then by shader family.
- **Log.**
  The core's and Godot's output for the last job.

## Status bar

Service and its address, Godot version, render state against the scene revision, agents at work, Live updates, Follow agent (opens what the agent touches as it happens), the game repository commit.

## As built in slice 5

The editor frame of slice 5 (`docs/roadmap.md`) follows this layout read-only, with these deviations; captures in `captures/slice-5/`.

- **Sidebar width.**
  The sidebar keeps Hideout's bounds (320 by default, 300 to 480) rather than the mockups' 268, since the design system's sidebar, header and resize handle measure it.
- **Places folded.**
  The Places group shows its first four places and the open one, then a row "N more" (`tree.places`), as the mockup does, so the Studies stay in view on a 1000 px window.
  Zones show whole.
- **Studies out of the tree.**
  The semantic maps and biome variations that `/api/places` lists as studies stay out of the tree: they have no runs and no data scene, so opening one would show nothing but "not served".
- **Library.**
  Only Styles: the service serves no archetypes, flowers, grounds or covers yet.
- **Overview.**
  Its title is "Project overview" and its cards are the studies only: the service serves no project name, no zone or place picture and no deliverable.
  The right column holds Waiting for you (the renders behind) and Today; Agents waits for a source.
  The filters (All, Open, Semi-open, Underground, Waiting for you) and the sort wait for zone kinds in the API.
- **Outliner.**
  Kinds are the scene's own (`haie`, `maison`), with their count, not the mockup's English groups; groups do not fold yet, there is no Critics tab, no entity search and no visibility toggle, since nothing writes visibility yet.
- **Inspector.**
  Details shows an entity's fields as the last named change that touched it left them: the service does not serve an entity's parameters.
  No role chips, sliders or swatches, no Frame in board or Isolate; Revert undoes the selected entity's last change (since 18 December 2026).
- **Dock.**
  Activity, Changes, Runs, Jobs and Verdicts; Walks, Cost and Log wait for their data.
  Activity has no author picker; a change of the feed has Diff and Revert, a change of Changes has Revert (since 18 December 2026); a change discloses its operations as text lines, and the Outliner marks the entities it touched.
- **Toolbar.**
  Undo and Redo act on the open study's scene (Ctrl+Z, Ctrl+Shift+Z; their tooltip names the change each would revert).
  Render (`render.start`), and the board's Render now beside "scene is N changes ahead", queue a render of the open study in the core's queue under the writer's name: a toast "Render queued", the Jobs tab and the status bar count it, and both stay disabled with "A render of this study is waiting or under way" until it ends; on anything but a study they say a zone or a place is walked in Live.
  The style is a picker on a study whose scene is read (`style.choose`): the styles the core knows, each with its title, the current one checked; a pick writes a named change from the revision read, which the core refuses if the scene moved since, then the toast says the change, how many places took the style at once, and that the scene renders again.
  While it cannot run (a zone or a place, which take the style of the study they are dressed from; another write) it shows as a pill with the reason in its tooltip.
  Walk and Stop are drawn disabled with their reason (Live, slice 7; the queue's Stop, later).
  On a narrow main column the tools drop their words, then the style.
  No project switcher: there is one project.
- **Status bar.**
  Service, Godot version, jobs and the open study's render state; no agents, Live updates, Follow agent or repository commit, which the service does not serve.
- **Viewport.**
  Live runs the game and Map draws a study's plan (see "Viewport" above); the Board has no Compare, no selection marker and no composer.

## As built in slice 5b

Slice 5b closes the gaps above that `/api/project`, `Vignette::short_title` and `/api/entity` now serve; captures in `captures/slice-5b/`.
What slice 5 said still holds where this section does not replace it.

- **Title bar.**
  The sidebar header names the open project; a chevron after it is the project switcher, disabled with its reason while there is one project (`project.switch`).
  There is no connection circle after it: the header's error dot only shows while the service does not answer.
- **Sidebar groups.**
  Zones, Places, Studies and Library have a header each, with a chevron, the label in small capitals and the count of its rows; a header folds its group (`tree.fold`), and the folds are remembered across launches.
  The count is the rows the group draws, so Zones counts letters (4 in the recording), not folders.
- **Zones.**
  One row per letter, its main folder's short name and the letter at its end; the main folder is the one with the shortest name.
  A letter with several folders has a chevron after it that lists the others as indented rows, titled by folder name (`tree.fold` with `zone-<letter>`); which letters are open is remembered.
  The recording serves letters C, D, F and G: the service lists no zone under the mockup's Carrière (A).
- **Studies.**
  The tree and the overview cut a study's title at its first comma as well as at its colon, "V02 · Le Moutier de la reculée", since the service's short title keeps the epithet ("« la cathédrale de lumière »").
  The cut belongs in the service; until it moves there, the desktop makes it in `tree::study_title`.
  The mockup's shorter names ("V02 Moutier, lumière") are not in the data.
- **Styles count.**
  The Library counts the styles the service lists: 6 in the live game repository, 5 in the recording, since `doux_roche_peinte.json` was added after it.
- **Outliner.**
  A line names the scene file, its count of entities and its revision; a search field keeps the entities whose name or id holds the text (`outliner.filter`).
  The groups are English (Buildings, Trees, Hedges, Water, Relief, Paths, Effects, Other), each with a chevron and its count, folded and remembered (`outliner.fold`); a group longer than four shows four, then "N more" (`outliner.more`).
  A row shows the name, then at its end the id in the monospace face, the last change that touched it with its author ("c5 Main") and an eye for whether it shows.
  The mockup puts the id right after the name; the design system's row has no slot there, its title fills the row, so the id sits at the end.
  The eye is a state, not a control: nothing writes visibility yet.
  No Critics tab and no By kind sort.
- **Inspector Details.**
  The selected entity's name and id, chips for its kind and for Repoussoir, then its parameters as the service serves them, read-only and in English (Position, Lean, Height, Crown, the colours as a swatch and three numbers, Width, Depth, Roof, Heading, Radius, "N points"); a key the desktop does not know keeps its own name.
  Values sit in quiet boxes rather than the mockup's sliders, since nothing can be written yet and a slider would look draggable.
  An entity the service does not record says "Its parameters are not served." quietly, with the reason in its tooltip.
  Last change names the change that last touched the entity, its author, when and its revision.
  Frame in board, Isolate and Revert are drawn and refused with their reason (`entity.frame`, `entity.isolate`, `entity.revert`).
- **Dock tabs.**
  Pills in the mockup's order with their counts: Activity, Changes, Runs, Walks, Jobs, Verdicts, Cost, Log, then Hide or Show.
  Walks, Cost and Log are disabled with "not served yet" in their tooltip (`dock.walks`, `dock.cost`, `dock.log`).
  They are pills rather than the design system's segmented control because a disabled segment carries no tooltip.
- **Activity.**
  Filter chips with their counts (All, Changes, Renders, Styles, Failures); no author picker, since the feed names one author.
  The feed groups its lines under day headings ("Yesterday", "Dec 16") that the mockup does not draw.
  A line reads: the clock time in the monospace face, a glyph (a change in the success hue, a failure in the danger hue), a sentence, and at its end the change's revision with Diff and Revert, refused until slice 9 (`change.diff`, `change.revert`), or the render's run number with up to four thumbnails for the two newest renders.
  Times follow the system's clock format ("7:01 AM" here) rather than the mockup's 24-hour "07:01", as every time in the window does.
  The revision sits at the line's end rather than after the sentence, for the same reason as the Outliner's id.
- **Changes.**
  One line per change, as the mockup draws it: the id in the monospace face, the label, then the author and time and the count of operations; the unfolded change adds Revert, refused (`change.revert`).
- **Overview.**
  The title is the project's name; the subtitle counts the zone folders, places and studies the service lists, then the Godot version and the branch: "6 zones · 12 places · 6 studies · Godot 4.8 · branch codex/aubepine-sandbox".
  The zones count folders (6), while the tree draws a row per letter (4).
  The last column's feed is headed by its day as the Activity feed heads it, "Yesterday" when nothing happened today, rather than always "Today".
  Agents, the filters and the zone and place cards still wait for their data.
- **Status bar.**
  The game repository's commit, and "modified" while tracked files differ, sits at the bar's end ("Game repository 8a1a2d7, modified"); on a narrow window it gives way first.
  Agents, Live updates and Follow agent still wait for a source.

## Order of work

1. The layout with what the API serves today: project tree with Studies, Board, Outliner, Activity, Changes, Runs, status bar.
2. The service API for the rest: project tree (zones, places, library), entity parameters, write access with the application's own token (changes, revert, style, verdicts).
3. Inspector editing, Diff and Revert, Style, Verdicts, Cost.
4. Composer (Hideout's agent client).
5. Selection marker on the Board (entity screen bounds written by the renderer).
6. Live in the application (the spike is done), then Map.
7. Deliverables: a manifest written by agents at hand-over, served by the core.
