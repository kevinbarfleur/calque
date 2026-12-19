# Spike: a Godot scene running inside Levelsmith

17 December 2026.
Question: can the Live view of Levelsmith run a place of the game inside its own window, so the owner plays the scene an agent just delivered without leaving the editor?
Answer: yes, with the mechanism the Godot editor itself uses to embed its running game; it worked on the first real run, with the game's own scene.

## How it works

- Levelsmith starts Godot with `--wid <its window handle>`, the project path, the scene (`res://ateliers/assemblage_tuiles/<place>/Visiter.tscn`) and the viewport's size.
- On Windows, Godot 4.8 then creates its main window as a borderless popup **owned** by our window, with no taskbar entry (`DisplayServerWindows::_get_window_style`, `p_embed_child`, at tag `4.8-stable`).
  It is not a child window: it is a separate top-level window that stays above its owner and is placed by the host.
- Levelsmith finds that window by process id (class `Engine`) and keeps it exactly over the viewport with `SetWindowPos`, as the editor's `EmbeddedProcess` does on every update (`editor/run/embedded_process.cpp`, `DisplayServerWindows::embed_process`).
- Switching the centre to Board or Map hides the window (`ShowWindow SW_HIDE`); the game keeps running and comes back at once.
- Closing sends `WM_CLOSE` to Godot.

## What was measured

`host.py` is a plain Win32 host with the editor's layout (toolbar, sidebar, right panel, dock) that does exactly the above.
It ran on the game project's private desktop (`experiences/outillage/godot-bureau`), Godot with the Dummy audio driver, so nothing appeared in front of the owner and nothing was heard.
Results of `run-1/result.json`, Godot 4.8 stable, scene `moulin-de-la-basse-vive/Visiter.tscn`:

| Check | Result |
| --- | --- |
| Godot's window found after launch | 0.3 s |
| First picture | 4.1 s |
| Owner of Godot's window | the host (`GW_OWNER`), `WS_POPUP`, no `WS_CHILD`, no taskbar entry |
| Window exactly over the viewport | yes, to the pixel (804 x 577 at 368, 155) |
| After moving and resizing the host | follows to the pixel (964 x 657); the game re-lays its HUD to the new size |
| Hidden for Board, shown again | hidden, process alive, picture back |
| Foreground taken by Godot | no |
| Clean close | 0.95 s |
| Interactive mode, closed by the host's close button | Godot closed in 1.0 s |

Captures: `run-1/1-embedded.png` (the moulin, Ilo and the game's HUD inside the host), `run-1/2-moved-resized.png`.

A second run (`run-2`, `--viewport 1926x1144`, the mockup's Live viewport at 2x) gave the same checks, the first picture after 5.6 s at that size, and closed in 0.84 s.
Its `1-godot-alone.png` is the game picture of the Live view in the review document.

## Keyboard handover (the owner, 17 December)

The owner ran `Essayer Live.cmd` on his desktop: the game walked, and the handovers logged in `result.json` show the game taking the keyboard at 1.3 s, Levelsmith taking it back at 19.4 s (Shift+Escape, a global hotkey of the host), then the game again after a click.
A click is needed for the game to get the keyboard; the application's Play can give it directly.

## Frame rate: alone against embedded

`measure_fps.py` runs the same place at the same size (1452 x 869), vsync off, alternating Godot alone and Godot inside the host, twice, on the private desktop, and drops the first 15 seconds (`fps/fps.json`).

| Condition | Round 1 | Round 2 |
| --- | --- | --- |
| Alone | median 25 fps, min 23 | median 25 fps, min 23 |
| Inside the host | median 25 fps, min 23 | median 25 fps, min 23 |

No measurable cost: Godot draws in its own process and its own window, and the host never copies its pixels.
The absolute rate is low and does not move with the size (26 fps at 640 x 360, `fps/alone-small.log`), so it is not the GPU: either the place is bound by the processor, or Windows slows programs on a desktop nobody looks at.
The comparison holds either way, both conditions ran in the same place.
Another agent's Godot capture was running during the four runs (about 0.4 of a core), alike for both conditions.
Godot alone ran with its window moved off-screen by the game's `fenetre.gd` (a tool never passes `--jouer`), which can only favour it.
The interactive host now shows the game's live frame rate in its dock (`--print-fps`), so the owner reads the real figure on his own screen.

## Consequences for the application

- **Nothing can be drawn over the running game.**
  Godot's window sits above Levelsmith's, so GPUI cannot paint pickers or the composer over it.
  The Live view puts its controls in a strip above the game and its composer below, as the Godot editor does around its game view.
  (Overlays would need their own small popup windows; not worth it.)
- **Following the window.**
  The application repositions Godot on every bounds change of its window and of the viewport (GPUI layout), not on a timer; during a drag, Windows may show one frame of lag.
- **Keyboard and mouse.**
  A click in the game activates Godot's window, so keys go to the game (Windows behaviour, not yet tried by hand: the private desktop cannot test input).
  Proposed for the application: Shift+Escape or a click outside the game gives the keyboard back to Levelsmith.
- **The game's window rule.**
  `godot/moteur/fenetre.gd` sends a tool's window off-screen once at start and centres a player's window and brings it to the front.
  The host overrides both by placing the window itself, so the spike needed no change in the game.
  For the application, propose a branch in `fenetre.gd`: when `Engine.is_embedded_in_editor()` (true with `--wid`), leave the position to the host; sound still follows `--jouer`.
- **Who launches.**
  When the owner presses Play in Levelsmith, the game gets `-- --jouer` and the real audio driver: it is heard.
  When an agent drives Levelsmith (`appctl`), Levelsmith runs on the private desktop and starts Godot with `--audio-driver Dummy`, never `--jouer`.
- **Agents can see it too.**
  `PrintWindow` with `PW_RENDERFULLCONTENT` captured Godot's Vulkan picture on the private desktop, so the control surface can capture Live like any other view.

## Try it

`Essayer Live.cmd` opens the host with the moulin running inside, on your desktop, with sound.
Click the game to walk; close the host window to stop both.
An optional argument names another place of `godot/ateliers/assemblage_tuiles/`.
It is a spike: a bare Win32 window with the editor's layout as flat colours, not the application.
