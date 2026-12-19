# What Talos's editor teaches Levelsmith

Study of 17 December 2026, from six captures of the Talos Engine editor collected from talos.gg by the game project (`%USERPROFILE%/Documents/etudes-jeux/talos/medias/`, `item-ai-tools`, `item-live-edits`, `item-profiler`, `item-shaders`, `sequencer-key`, and the owner's own capture).
They are third-party images, used here for research only; none of them goes into Levelsmith.

## Why the first Levelsmith screens felt poor

Slice 4 put Hideout's chat layout around Levelsmith's data: a list on the left, one large image on the right.
That is a gallery.
Talos is laid out as an engine editor: the place is the centre of the screen and every tool docks around it.
The owner's reaction, "it feels like being in Godot", comes from that layout and from the density of facts, not from the look: Talos's palette is as neutral as Hideout's.

## Anatomy of the Talos editor

1. **A project is open.**
   The project name sits in the toolbar and "Close project" ends the session; everything shown belongs to that project.
2. **The viewport is the centre.**
   It takes about 60 % of the window.
   Overlays sit on it instead of around it: the scene file and mode (`scenes/main.scene.json · Play · Ejected`), the speed, camera and lighting pickers, the transform tools with their snaps (0.1 m, 10°), and a prompt "Ask AI to build something...".
3. **Outliner and Details on the right.**
   The Outliner names its file and size (`cinematic.scene.json · 954 entities`), lists entities with a name, a stable `#id`, a kind icon and a visibility eye, and nests them.
   Details shows the selected entity: name, id, tags, Duplicate and Delete, Transform as numeric fields, then each component; an asset shows its provenance (path, sha256, triangles, collider).
   With nothing selected it says how to select something.
4. **A bottom dock of tools in tabs.**
   Activity (49), Jobs (2), Content, Library, Output Log, Undo History, Profiler, Animator, Sequencer; one is open at a time and "Hide" folds the dock.
   Activity has filters with counts (All, Failures, Jobs, Changes, Service) and an author picker; each finished change is a green line with its revision and two buttons, **Diff** and **Revert**, and the steps of the agent between them are dimmer lines ("staged 1 edit", "writing 1 file").
5. **A status bar of facts.**
   "Play is up to date", "1 agent", "Live updates", "Follow AI", the agent's current action, then "Build: Ready", "Service", "Saved" or "Unsaved changes", the content hash.
   Each item is a measured state, never a promise.
6. **Tools that measure.**
   The Profiler opens on one sentence that answers the question before the graph ("Bound by GPU · opaque 66% · frame 9.34 ms, p95 11.10 · a 499.6 ms spike every 511 ms, topped by render.submit"), then Timeline, Flame, Heat, Capture now, Compare with.
   The shader editor shows the code, the controls generated from its parameters, its cost ("396 units", "1.8 ms to draw"), "No problems", and a live preview.
7. **Quick creation.**
   "New in the scene: Terrain, Road, Foliage, Building, Street, Lake, Ocean" sits under Details.

## What Levelsmith takes, and what it already has

| Talos | Levelsmith today | In the application |
| --- | --- | --- |
| Open project | The game repository; zones, places, studies, library live in it | The sidebar is the project tree: Zones, Places, Studies, Library |
| Viewport | Board renders (views by lights, 13 runs of V06); Godot 4.8 accepts `--wid <window_id>` ("Request parented to window", checked on our build) | Centre with three modes: **Board** (renders), **Live** (Godot inside the window, spike), **Map** (plan of the place) |
| Outliner with `#id` | `levelsmith.py scene`: 22 entities of V06 with kind and last author | Right panel, grouped by kind, `#id`, author of the last change, eye |
| Details | `levelsmith.py entity`: parameters (`at`, `h`, `couronne`, `feuillage`, `penche`, `repoussoir`) | Inspector with numeric fields, sliders and swatches; Style and Place tabs |
| Activity with Diff and Revert | Named changes c1 to c11 with revision; `revert` in the command line | Bottom dock, Activity and Changes tabs, Diff and Revert on each change |
| Jobs | Renders run by `render` (about 5 to 10 s) | Jobs tab and the Render button |
| Profiler | GPU time of the painted pass per shader family, measured by `outils/profiler_lieu.gd` (in the moulin, grass costs 60 % of the frame and trees under 5 %, `APPRENTISSAGES.md`) | Cost tab, opening on one sentence like Talos's |
| Ask AI | Hideout is already a client of OpenCode agents | Hideout's composer over the viewport, with `@entity` mentions |
| Status facts | Run provenance (commit, Godot version, source hashes), scene revision | Status bar: service, Godot version, "render N changes behind", agents, live updates, Follow agent, game commit |
| Selection in the viewport | Not available: renders are images | Each render writes the screen bounds of every entity, so the Board marks the selection |

## What Levelsmith does not take

- **Talos's menu bar.** Hideout has none; the palette (Ctrl+K) and the toolbar cover it.
- **Free transform gizmos.** In Levelsmith a person or an agent changes a place through a named change, and the scene thread's critics check it; dragging an object would bypass both.
  Numeric fields in the inspector make a named change on commit.
- **Talos's colours.** Hideout's neutral palette stays; hue only marks state (waiting, progress, success, danger).

## What has to be built for it, outside the application

- Screen bounds of each entity in every render (Godot side, in the vignette renderer), for the selection marker.
- The service API: the project tree (zones, places, studies, library), entity parameters, write access for the application (changes, revert, style, verdicts) with its own token.
- A spike for **Live**: Godot started with `--wid` on a child window of the application, with the private-desktop and no-focus rules of the game project for agent runs.
