# Icons

The application draws its glyphs from the Lucide set bundled with `gpui-kit-assets` 0.13.0 (Lucide 1.43.0, ISC licence, `LICENSE-LUCIDE` in that crate).
This folder holds our own drawings of bundled glyphs: one so far, `message-square.svg`, which takes the place of the bundled file of the same name (see "Drawing review").
The few marks the set lacks (the stop square, the selection disc, the effort pie, the status dots, the count badge) are drawn from fills and geometry in `src/glyphs/`.
Any SVG added here must be our own drawing or come from an upstream set under its licence, never from the reference application.

## Pipeline

Every bundled file writes a 2 unit stroke on a 24 unit grid, so its line grows and shrinks with the glyph: 1.0 px at 12, 1.5 px at 18.
The toolkit rasterises an SVG into a tinted alpha mask at twice the element's device size and draws it at that size, so the line is fixed when the document is parsed.
`src/icon/document.rs` therefore rewrites the root element of the bundled file for each use: its width and height become the use's size, and its stroke becomes `line * 24 / size` units, so the line keeps its pixel width at every size.
Documents are built once per glyph and use, and the mask is rasterised for the window's scale factor, so nothing is resampled between scales.

A file in this folder named like a bundled glyph replaces it: `src/icon/redrawn.rs` lists it, and `document.rs` reads it through the same root rewrite, so it keeps each use's line.
Every use of the name through `Glyph` (and so every `Face`, icon button, pill and row glyph) draws our file.
A bare `IconName` child or the toolkit's own `Icon` component reads the bundled file directly and bypasses both the line and the redraw.
Our files keep the set's format, which the tests in `redrawn.rs` hold: a 24 unit grid, `stroke-width="2"` on the root, round caps and joins, no fill.

A use (`Glyph` in `src/icon.rs`) pairs a size from `tokens::glyph` with a line from `tokens::stroke`:

| Use | Size | Line | Where |
| --- | ---: | ---: | --- |
| `CONTROL` | 16 | 1.33 | Buttons, docks, pane controls, the send arrow |
| `COMPOSER` | 16 | 1.0 | The composer's tools (attach, terminal) |
| `CHIP` | 14 | 1.225 | Chips; a chip glyph drawn at 12 keeps 1.225 |
| `HEADER` | 13 | 1.33 | Small header actions |
| `ROW` | 14 | 1.33 | Transcript tool rows and their disclosure |
| `MENU` | 12 | 1.33 | Menu and select chevrons |
| `DISC_CHECK` | 12 | 1.5 | The check inside the selection disc |
| `CHECK` | 16 | 1.5 | A bare confirmation check |
| `STATUS` | 18 | 1.33 | A toast's or a task's status glyph |

The reference's non-default strokes map onto these lines: 1.5 units at 16 px is `COMPOSER`, 2.1 and 2.45 units are `CHIP` at 14 and 12, 2.5 and 3 units are `CHECK` and `DISC_CHECK`.
Its 1.75 units (compact tab bar), 2.2 units (jump chevron) and 2.5 units (retro skin plus) belong to surfaces we do not build; the jump button keeps our arrow at `CONTROL`.

`tests/icons.rs` rasterises the documents with the toolkit's own renderer at 12 to 18 px and 1x to 2x and measures each line; the renderer resolves an edge in quarters of a mask pixel, which bounds the measured error.

## Meanings

`Symbol` in `src/icon/registry.rs` names what the shell draws by meaning: the pane tabs (Chat, Terminal, Changes), header actions (Search, New chat, Split, Close), the composer (Send, Stop), Jump to latest, and the plan step marks (done, active, pending).
Stop is our filled square, not a glyph of the set: an outline square in a disc reads as an empty checkbox (D-066).
Chat is `MessageSquare`, drawn from our own file in this folder (see "Drawing review").

## Drawing review

The reference application draws 22 of its Lucide exports from Lucide 0.508.0, whose geometry differs from our 1.43.0 files (`docs/hideout-2/inventory/13-icons-assets.md`, ICO-49).
F-013 reviewed all 22, under conflict C21 of the inventory README: redraw only what our direction wants.
One glyph is redrawn, `MessageSquare`; the other 21 keep our drawing.

### Method

Each glyph was rasterised with resvg 0.49, the toolkit's own renderer, the way the window draws it: the use's document (size and line rewritten as above), a mask at twice the device size, box-filtered to device pixels.
Ours and the reference's 0.508.0 drawing were laid side by side at 13, 14, 15 and 16 px with the 1.33 px line, at 16 px with the composer's 1.0 px line, and at 1x, 1.25x, 1.5x and 2x.
Those comparison images stayed in a scratch folder, since they contain the reference's drawings.
The gallery's redrawn section (`src/gallery/redrawn.rs`) shows the bundled file beside ours at each use, and the three pane tab glyphs together.

Three questions decided each glyph, in this order:

1. Does it read at its use size and line?
   A glyph is judged at 1x, where a 1.33 px line always covers parts of two pixels; at 1.5x the 24 unit grid lands on device pixels and nearly every drawing is clean.
2. Does it sit in our set?
   Our files share one generation's geometry: rounded feet, folds, joints and tails.
   One Lucide set on every platform is the adopted default (inventory README, default 50).
3. Does it reach the reference's polish without its drawing?
   A redraw keeps the reference's intent and footprint, built from our set's own construction.

A glyph is redrawn only when the first question fails; a difference of style that reads as well keeps our drawing.

### Decisions

| Export | Our file | Where we draw it | Ours beside the reference, at use size | Decision | Why |
| --- | --- | --- | --- | --- | --- |
| `Bookmark` | `bookmark.svg` | Not yet (saved items, F-144) | Rounded feet and a shallower rounded notch against sharp mitred points; at 13 to 16 px both notches read as a V, the points differ only from 2x | Keep | Reads as well; the rounded joins are the set's |
| `Calendar` | `calendar.svg` | Not yet | One unit higher: half a pixel at 13 to 16 px, same silhouette | Keep | No visible difference |
| `CheckCircle` | `circle-check-big.svg` | Not yet | The open ring ends a unit earlier; indistinguishable at use size | Keep | No visible difference |
| `CheckCircle2` | `circle-check.svg` | Plan step "done", row 14 px | Our check is one unit wider and fills the ring; the reference's is smaller and blurs at 13 and 14 px | Keep | Ours reads better and matches our bare `Check` |
| `FileDiff` | `file-diff.svg` | Changes tab | See below | Keep | Within a pixel at use size; one family with `FileText` |
| `FileText` | `file-text.svg` | Transcript read row, 14 px | Rounded, smaller fold, same text lines; within a pixel at 14 px | Keep | One family with `FileDiff` and the set's file glyphs |
| `GitBranch` | `git-branch.svg` | Not yet (composer, 16 px at 1.0) | Trunk and curve in one stroke against a separate trunk; both read as a branch at 16 px with either line | Keep | Reads as well |
| `HardDrive` | `hard-drive.svg` | Not yet (telemetry) | Rounder shoulders; the same at use size | Keep | No visible difference |
| `ListChecks` | `list-checks.svg` | Not yet | Lines one unit further apart; both read | Keep | Reads as well |
| `ListFilter` | `list-filter.svg` | Not yet | Wider, taller bars; both read as a narrowing stack of lines | Keep | Reads as well |
| `Megaphone` | `megaphone.svg` | Not drawn (status notes, X-19) | See below | Keep | No use to judge it at; a recommendation is recorded |
| `MemoryStick` | `memory-stick.svg` | Not yet (telemetry) | A plain module against a notched one; both read | Keep | Reads as well |
| `MessageCircle` | `message-circle.svg` | Not yet | Radius 10 bubble with a rounded tail against radius 9 with a straight-cut tail; ours is smaller but sits on the circle's corner and still shows at 13 px | Keep | Reads; look again if a surface draws it at 13 px |
| `MessageCircleQuestion` | `message-circle-question-mark.svg` | Not yet | The same bubble change; the same question mark | Keep | As `MessageCircle` |
| `MessageSquare` | ours, `message-square.svg` in this folder | Chat tab | See below | Redrawn | The bundled tail does not read at 13 and 14 px |
| `Paperclip` | `paperclip.svg` | Composer attach, 16 px at 1.0 | One stroke with other end points; the same silhouette at every use | Keep | Reads as well |
| `Pause` | `pause.svg` | Not yet | Bars 5 units wide against 4; ours keeps a wider clear inside at 13 px | Keep | Ours reads a little better |
| `Play` | `play.svg` | Row actions | Rounded corners against a sharp triangle; the same size | Keep | Reads as well; the set's corners |
| `Settings` | `settings.svg` | Not yet (settings, F-168) | See below | Keep | Reads as well; a difference of style |
| `Sparkles` | `sparkles.svg` | Chip glyph, 14 px at 1.225 | Rounded tips and a small circle where the reference has a second plus; at 13 and 14 px both are a star with two accents | Keep | Reads as well |
| `Trash2` | `trash.svg` | Delete actions | The same lines with radius 2 corners; within a pixel | Keep | No visible difference |
| `VolumeX` | `volume-x.svg` | Not yet | Cross half a unit smaller; invisible at use size | Keep | No visible difference |

### The four glyphs F-012 flagged

`MessageSquare`, the Chat tab, is redrawn.
The bundled file spans x 2 to 22 and y 3 to 19, and its tail drops 3 units below the body: 1.6 px at 13 px and 1.75 px at 14 px.
At those sizes the tail is a smudge at the corner, and the glyph reads as a plain box beside the Terminal prompt and the Changes page.
The reference's 0.508.0 drawing spans x 3 to 21 and y 3 to 17 with a straight-cut tail 4 units deep, which reads as a bubble.
Our drawing keeps that intent and footprint, built from the set's own construction as in the bundled 1.43.0 file: radius 2 corners, a concave radius 2 joint where the tail leaves the body, a 45 degree tail, and a rounded tip of radius 0.71 that meets the left edge.
The body spans x 3 to 21 and y 3 to 17; the tail leaves the bottom edge at x 9.3 and its tip reaches y 21.5, 4.5 units below the body: 2.4 px at 13 px, 2.6 px at 14, 3 px at 16.
The narrower body also sits closer to the 16 unit width of the page glyphs beside it on the pane tabs.
What differs from the reference: the joint and the tip are rounded, the tail is half a unit deeper, and the path is our own.

`FileDiff`, the Changes tab, keeps our drawing.
Ours rounds the folded corner with 2.4 unit arcs where the reference cuts it with a straight diagonal; the plus and minus, which carry the meaning, are identical.
At 13 and 16 px at 1x the two outlines differ by less than a pixel at the fold; the difference shows only from 2x, where ours is the softer of the two and matches `FileText` (our read row) and the set's whole file family.
In both drawings the plus's upright straddles two pixels at 1x, its centre falling on a pixel edge under a 1.33 px line: a property of the grid at that scale, clean at 1.5x, and no reason to prefer either drawing.

`Settings` keeps our drawing.
Ours is a cog of six smooth lobes; the reference's is the earlier gear of six teeth, each with its own rounded corners.
At 16 px at 1x, the size of the reference's sidebar gear, both are equally busy and ours has fewer small features; at 1.5x and 2x ours is the smoother of the two and matches the set's softness.
The reference's teeth look more mechanical, which is a matter of style, not of reading.
The settings window (F-168) puts it in the sidebar header, and should look at it there, beside Search and New chat.

`Megaphone` keeps our drawing, and nothing draws it.
Ours has three parts (a horn, an inner divider and a handle) against the reference's single horn with a small arc, and it is the busier of the two at 13 to 15 px at 1x, where its handle closes up.
Status notes are deferred (inventory C13, X-19), so there is no use to judge it at, and an unused drawing would only age.
If X-19 is built, the first change to try is dropping the inner divider (`M8 6v8`): rendered at 13 to 16 px, that leaves one clean horn with the handle below.

### Tests

`src/icon/redrawn.rs` checks that a redrawn glyph is drawn from our file through the same rewrite, that our files keep the set's format, and that other glyphs keep the bundled file.
`tests/icons.rs` rasterises the chat bubble at 13, 14 and 16 px and 1x to 2x: the ink down its middle column and across its middle row measures two of the use's lines, and its tail drops 4.5 units (at least 2 px) where the bundled tail drops under 2 px at 13 and 14 px.
A new redraw adds its name and source to `redrawn.rs` and its own measurements to `tests/icons.rs`; `the_reviewed_set_is_the_chat_bubble` fails until it does.

The reference's Phosphor glyphs (ICO-09) resolve to our outlines: chevron, check, image and x have direct equivalents; the duotone file, folder and globe plates are drawn as plain outlines; the filled waving hand of "needs you" is not drawn, since the waiting dot and its words carry that state.
