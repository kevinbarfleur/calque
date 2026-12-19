# Levelsmith desktop: brief

Written on 17 December 2026, from Kevin's decisions in the tool thread of the game project.
Kevin speaks French in chat; code and documents here stay in English.

## What Levelsmith is

Levelsmith is the method and the tooling with which agents make the places of Kevin's Godot game, and later complete Godot games.
Its method and core live today in the game repository (`advanced-roguelike-prototype/experiences/levelsmith/`): scenes as data with stable entity ids, named changes with diff and exact revert, a style layer (ground, cover, flowers, walk), renders by a hidden Godot, filmed walks, critiques and refusal codes.
The current viewer is a small web page (the Atelier, `127.0.0.1:47830`).
This repository replaces that page with a native application.

## Intention

Kevin opens Levelsmith as a native desktop application, with the same shell and finish as Hideout, and looks at, compares, judges and reverts the places the agents make, and follows what the agents are doing, without a browser.

## Constraints

1. Same stack, visuals, design system and behaviour as Hideout's native desktop application (Rust 2024, GPUI through `gpui-kit` 0.13, the `ui` crate, the `appctl` control surface), duplicated into this standalone repository (`UPSTREAM.md`). Windows first, macOS next.
2. The Levelsmith core in the game repository stays the single source of truth; this application is its client through a versioned local API, the way Hideout native is a client of the OpenCode server.
3. No window comes in front of Kevin during tests: launches by tools open in the background without activation and are driven and captured through the control surface.

## Acceptance gesture of the first usable slice

Kevin double-clicks Levelsmith.
The window has Hideout's shell: translucent sidebar, title bar, section strip.
In the sidebar he finds the Basse-Vive mill, opens it, sees its latest board and the history of its named changes with their authors.
On a throwaway copy of a scene, he reverts a change from the application, sees the place go back, and restores it.
The same steps succeed through `appctl` with the window in the background.

## Slices, in order

| Slice | Content | Size |
| --- | --- | --- |
| 1 | Repository, duplicated `ui`, the component gallery builds here. | 1 session |
| 2 | Shell and control surface duplicated from Hideout's `desktop` and `control` crates: window, translucent sidebar, title bar, section strip, palette, layout persistence, background launch, `appctl` screenshot. Sections empty. | 2 to 3 sessions; the `desktop` crate mixes the shell with the chat, which is what makes it long |
| 3 | Screens of Levelsmith designed in a `.design` document in Hideout's visual direction, validated by Kevin before any view is built. | 1 session, plus Kevin's review |
| 4 | `core` crate (neutral contract, service discovery and launch, HTTP client) and API v1 of the Python service (places, runs, history, styles, archetypes); the Places section, read-only. | 2 sessions |
| 5 | Changes from the application: revert, style switch, verdicts, blind pairs, live activity and jobs. | 2 sessions |
| 6 | Filmed walks played in the application. | 1 spike session first |

Later, outside this brief: a chat section where Kevin talks to the agents from Levelsmith (Hideout's `agent` crate), and the Godot-side inspection tools of the roadmap.

## Known unknowns

- Video: Hideout's `ui` has an image viewer and no video playback. Playing the walk clips needs a spike (decoded frames through ffmpeg into images, or the platform media frameworks).
- API: the Atelier's API covers vignettes only. Places, styles, archetypes and walks need new endpoints in shared files of the game repository, coordinated with the scene thread.
- Disk and memory: Hideout's agents keep 100 GB free and report 40 to 70 GB per build directory; on 17 December 2026, 105 GB were free and 6.7 GB of RAM. Levelsmith builds with limited jobs and low priority, and its build directory size is reported after each slice.
