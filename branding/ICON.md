# Calque's icon

Second version, 20 December 2026, made with the `icon-direction` method of [kevinbarfleur/icon-skills](https://github.com/kevinbarfleur/icon-skills) and its renderer for the proofs.
This is the agent's assessment; the person's validation is still to come.

## Brief

Calque is where agents make the places of a game in layers (stages, versions), and where the person looks, compares and judges.
The person asked for a succession of tracing sheets, in blacks and dark greys on a light theme and inverted on a dark one.
The first version (geometric sheets with a registration cross at their core, `icon-studies/geometric/`) was rejected: the centred cross read as a rifle sight, and the drawing was not beautiful.
The reference given for the expected quality is Hideout's icon, the Drawn expression of Between frames in Kevin's icon collection: a hand-drawn line, few large shapes, a value progression that ends on the lightest shape, and one gesture.

## The drawing

Two sheets of tracing paper are laid; the newest, the clearest, turns as it is laid over them, and a quick stroke around its far corner gives that turn.
The sheets are translucent: the edges of the older ones show through the newer, as through tracing paper.
Nothing sits at the centre.

The hand: each sheet is a wobbly fill set a little off its outline, and the outline is drawn in separate strokes that overshoot the corners, with the corners set down apart.
This is the language of Hideout's icon, so both of Kevin's applications read as a family; the composition and the subject are Calque's own.
Its generator (`icon/drawing.mjs`) was rewritten for Calque from what Hideout's icon shows, because the collection's own generator is not in the published repository.

## Sources

`icon/make.mjs` draws both themes and writes `icon.svg` (light theme) and `icon-dark-theme.svg` (dark theme); never edit those two by hand.
The drawing is deterministic: each sheet has a seed, and the same seed gives the same hand.
The desktop crate's `build.rs` compiles both into the executable; the application shows the one of Windows' taskbar theme (`theme_icon.rs`).

## Palette

Hue-less, on a rounded tile with transparent corners.
Light theme: tile `#E8E8E9`; sheets `#B4B6B8`, `#76797C`, `#2A2B2E`, darkening toward the newest; outlines `#111214`; turn stroke `#6A6D70`.
Dark theme: tile `#202124`; sheets `#5A5C60`, `#9A9C9F`, `#F3F3F0`, lightening toward the newest; outlines `#111214`; turn stroke `#8E9094`.
The newer sheets are drawn at 84 % opacity.

## Studies (`icon-studies/drawn/`)

- Round 1: a succession of sheets against a tracing sheet laid over a shape. The second read only as two overlapping squares.
- Round 2: the hand made livelier (offset fill, overshooting strokes) and three layouts; beside Hideout, the plain stack stayed static, close to the generic layers symbol.
- Round 3: the newest sheet given a turn and a motion stroke; the gesture appears.
- Round 4: a large translucent sheet over smaller ones: the luminous last sheet, which makes the image, was lost to grey.
- Round 5: the chosen layout without the stroke (clean but still), with it (chosen), and with an onion-skin echo of the newest sheet (a doubled outline that blurs the image).

## Observed at real sizes (`icon-studies/drawn/chosen.png`)

- 256 to 48 px: three sheets, the value progression, the newest turned, the stroke reading as its turn.
- 32 and 24 px (taskbar): three stepped sheets, the newest the most contrasted; the stroke becomes a small tick beside them.
- 16 px: a small stepped stack.

## Remaining risks

- Kinship with Hideout is intended, but the motion stroke is close to Hideout's inner arc; without it (round 5, first rows) the icon is calmer and loses its gesture.
- The stack of squares stays near the common layers symbol; the hand, the turn and the translucency are what set it apart.
- The tile is nearly the colour of the taskbar in its own theme: the sheets carry the icon, not the tile.
