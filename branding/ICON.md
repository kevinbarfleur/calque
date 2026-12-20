# Calque's icon

Made on 20 December 2026 with the `icon-direction` method of [kevinbarfleur/icon-skills](https://github.com/kevinbarfleur/icon-skills), and its renderer for the proofs.
This is the agent's assessment; the person's validation is still to come.

## Intention

Calque is where agents make the places of a game in layers (stages, versions), and where the person looks, compares and judges.
The change it makes: a place comes out of its layers, and the layers can be laid over one another to compare.
The brief kept from the person: a succession of tracing sheets, in blacks and dark greys, aesthetic, with the feeling of tracing paper; the first drawing (a ridge and a door on the top sheet) was not liked.

## The drawing

Four sheets laid by hand, each turned a little (-7, -2.5, 2.5, 7 degrees), stepping down the diagonal.
Being translucent, they deepen where they overlap, and the core where all four agree is the deepest.
At that core, a draughtsman's registration mark, the point at which tracing sheets are aligned: the one specific event, light on the darkest value.

`icon.svg` is for the light theme (dark sheets, a light mark); `icon-dark-theme.svg` is the same geometry for the dark theme (light sheets, a dark mark).
Their geometry must stay identical; only fills and opacities differ.

## Palette

One hue-less range, by design: the identity is value, not color.
Light theme: sheets `#0e0e11` at 50 %, so one, two, three and four layers give four steps from mid grey to near black; mark `#f2f2f6`.
Dark theme: sheets `#f4f4f8` at 42 %, the steps going from dim grey to near white; mark `#111114`.
Each version is unreadable on the other theme (dark on dark, light on light: `icon-studies/round-3-themes.png`, rows 3 and 4), which is why the application switches.

## Alternatives considered (`icon-studies/`)

- A, a line traced through three sheets: the line led, the sheets became a background, and at 29 px it was a squiggle.
- B, the top sheet's corner lifted: read as a generic document.
- C, four straight sheets stepping: the strongest silhouette, but the generic "layers" symbol.
- D, C with a heavy registration mark: the mark read as a gun sight.
- F, the turned sheets alone: the best tonality, still generic.
- Chosen: the turned sheets of F with a lighter registration mark (E, then thinner and smaller).

## Observed at real sizes (`icon-studies/chosen-themes.png`)

- 288 to 48 px: four sheets, four values, the mark centred on the darkest core.
- 32 and 24 px (taskbar): the stepped silhouette holds; the mark becomes a small cross.
- 16 px: a slanted square with a lighter speck; the steps merge.

## Remaining risks

- The bottom edges of the third and fourth sheets run close and almost parallel: a slightly muddy band at 24 to 32 px.
- The stack of squares remains near the common "layers" symbol; the turn of the sheets and the mark are what set it apart.
- Places Windows draws from the executable itself (the file in Explorer, Installed apps) show `icon.svg`; the window and the shortcuts follow the theme.
