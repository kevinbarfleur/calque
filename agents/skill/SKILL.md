---
name: calque
description: Work on a Godot game's places (levels, zones, scenes, sketches) with Calque, the project's workshop tool. Use it before looking at, walking, capturing, comparing, measuring or handing over a place, and whenever you are about to write a probe, a capture or measure script, or launch Godot yourself.
---

# Calque

Calque runs the game for you, hidden and muted, and answers in JSON: what the walker reaches, what a station looks like, what a change altered, what a frame costs.
Use its commands instead of writing your own scripts or launching Godot.

In this project: `calque` below means `python -X utf8 -B {{cli}}`, run from the repository root.

## Rules

1. Start with `calque brief`, then `calque stage <place>` before working on a place.
   The stage says what the work needs and which commands it allows. Do only that.
2. A refusal (`ABOVE_STAGE`, `GPU_BUSY`, `BAD_ARGUMENT`, ...) carries a `repair`. Follow it; do not work around it. `calque explain <code>` says more.
3. Do not write a substitute for a Calque command: no probe, walk, capture, film or measure script of your own, no Godot launched by hand.
   If Calque cannot do what you need, say so in your report and in {{gaps}}, and stop at that point.
4. Every Godot Calque starts is hidden, muted and time-limited. Never pass `--jouer` and never show a window: the person works on the same screen.
5. Stop the games you started: `calque game stop`. Set `CALQUE_ACTEUR` to your name so your game and activity are yours.
6. Frame-time measures (`game cost`, `game cadence`, `game trial`) need a free GPU; Calque refuses them while another program loads it. Everything else works anytime.
7. Do the step you were asked for, nothing more. Report what you ran, what you saw, and the paths of the captures.
   The person looks at handed-over work in the Calque application, installed on this computer (Start menu: Calque; `brief` gives its path): hand over with `deliver` and point there.
   Never open it yourself; to check what it shows, drive it with its `appctl`, in the background, on a scratch profile.
8. Commits are local and name their files: `calque version save message="..." paths=[...]`. Never push.

## The stages

`calque stage <place> <stage>` moves a place. Up to `play` or `delivery` only with the person's own words validating the art (`--because "..."`), never on your own judgement; down freely when the art is reworked.

| Stage | What the person wants to see | Typical commands |
| --- | --- | --- |
| plan | a plan, cuts, stations, landmarks | `plan <name> --out plan.png` |
| volumes | masses, passages, scale, sight lines | `game start`, `game captures`, `fly <sketch>` |
| dressing | matter, light, painted pass | `game captures`, `compare`, `zoom`, `render` |
| life | wind, water, people, sound over time | `game film along=straight clock=running` |
| play | the walk itself: walker, collisions, gestures | `game path`, `game reach`, `game cross`, `game film` |
| delivery | the place handed over | `game cadence`, `deliver` |

Below `play` nothing computes collisions or walk proofs: that is the point, not a gap.

## One loop

```text
calque brief
calque stage dedale/c-mine
calque game start dedale/c-mine            # hidden, ready in a few seconds
calque game captures dir=<work>/before     # one image per station
# ... change the place's sources ...
calque game stop
calque game start dedale/c-mine
calque game captures dir=<work>/after
calque compare <work>/before <work>/after  # which views changed, where, and a board
calque zoom <work>/after/<view>.png --at 640,360 --with <work>/before/<view>.png
calque game stop
calque deliver dedale/c-mine --title "..." --summary "..." --before <work>/before --after <work>/after
```

## A sketch

A sketch (`calque list`) is a small place drawn by its recipe; each `render` is a version the person opens in the Calque application, by view and by light, and judges there.

```text
calque stage sketch/<name>
calque show <name>                         # its newest version: views, lights, images, the person's verdicts
calque verdicts <name>                     # what the person kept or asked to rework, with their notes
# ... change the recipe (or a named change: calque change <name> "<label>" ops.json --expect <rev>) ...
calque render <name> --label "..."         # a new version in a few seconds; the label says what it tries ("trial: ...")
calque runs <name>                         # its versions, newest first; diff <name> <runA> <runB> for the recipe
calque fly <name>                          # free flight, hidden: look from angles the views do not frame
calque deliver <name> --title "..." --summary "..." --before-run <id>   # the newest version, compared with <id>
```

## Which command answers which question

| Question | Command |
| --- | --- |
| Where does the project stand? | `brief` |
| What may I do on this place? | `stage <place>` |
| Which places exist, with their stations? | `game places`, then `game stations` |
| What does the place look like at each station? | `game captures dir=...` |
| What did my change alter? | `compare <before> <after>`, then `zoom` on a spot |
| Can the walker go from A to B? | `game path from=<station> to=<station>` (a station's id or index, or `[x,y,z]`) |
| Which stations link to which, and where are the traps? | `game reach out=<file>`; after a change `game reach against=<file>` |
| Is this passage open or closed? | `game cross middle=[x,y,z] toward=[dx,dz] width=3` |
| Can the walker stand and step here? | `game teleport feet=[x,y,z]` |
| Does anything jump while walking? | `game film dir=... stations=[0,3]` |
| Does the world close the horizon all around, or does the place float in the void? | `game horizon dir=...` (its highest stations by default) |
| Is it fast enough on the reference PC? | `game cadence <place>` (delivery stage, free GPU) |
| Try a property without editing files | `game set ...`, then `game undo all=true` |
| Keep the place before a risky change, or undo it | `keep <place>`, `kept <place>`, `restore <place> <id>` |
| Hand the result to the person | `deliver <place> ...`; a sketch: `deliver <sketch> --before-run <id>` |
| Change how a scene is painted | the `calque-style` skill |

Arguments are `key=value` with JSON values; in PowerShell quote a pair that holds `$` or brackets (`"feet=[$x,14,-7]"`).
Every command, with all its options: [references/commands.md](references/commands.md).
