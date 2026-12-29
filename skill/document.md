# Writing a document

A document is a page that is read to understand or to decide: an audit, some research, results, a proposal, a comparison, a plan, a form. Calque provides its style: the letters, the colours, the buttons and the reading order. You have none of that to choose. The person learns to read a document once, and the next ones read the same way, whichever agent wrote them.

**What belongs to the game keeps its own look**: a scene, a screen, a drawing, a level, something to play. Shown in a document, it goes in a frame, and the style stops at its edge. A page that is only a scene of the game does not use this style.

## The language of the page

Write it in the language the person speaks to you, and say so in the first line: `<html lang="fr">`. The examples here are in English; your page follows the person, not the examples. That goes for everything they read: titles, buttons, captions, units, and the three states (“Approved”, “Proposed”, “Not tested”).

The words the style writes itself (“To decide”, “Your answer will be saved in your note.”) follow `lang`. They exist in English and French. For another language, give them before `calque/document.js`; the full list is at the top of that file, and anything missing stays in English:

```html
<script>
window.MOTS_DE_CALQUE = { trancher: 'Por decidir', attend: 'Nada cambia antes de tu respuesta.', repos: 'Tu respuesta se guardará en tu nota.', notee: 'Guardado en tu nota.', oui: 'Bien', non: 'Por cambiar' };
</script>
```

The names of the classes are in French, and do not change: they are the names of the pieces.

## Getting started

Copy the [document/](document/modele.html) folder of this skill next to your page, under the name `calque`, and start from its `modele.html`:

```
my-delivery/
  depot.json
  index.html          copy of modele.html
  calque/             document.css, document.js and the letters
  images/
```

- The files in `calque/` are not to be changed: Calque puts its own version back each time it shows the page. If the style evolves, every document follows.
- What belongs to your page goes in its `<style>` tag and in its script, placed after `calque/document.js`. Put no font, no text colour and no button of your own there: take the pieces below and the colours of the style, such as `var(--second)` or `var(--bleu)`.
- `--ambiance` is the colour of the subject, taken from its image. It only tints the backgrounds of images.

## Always the same order

1. **The opening**: the image of the subject, with the result in one sentence on top of it.
2. **Where it stands**: approved, proposed, not tested. Always all three.
3. **To decide**: the question, with the possible answers. One, two at most. Nothing to decide? No card.
4. **The work**: one part per idea, with as many images as it needs.
5. **Going further**: all the detail, folded.

## The words and the images

- The title is the result, not the subject. “Three archers win 71 fights out of 100”, not “Balancing analysis”.
- Write for someone who has followed nothing: short sentences, the words of the game, no file name and no variable name. A number says where it comes from.
- Be complete, but tidy: what helps to decide shows right away, the rest is folded. Nothing is lost.
- **Show the thing.** A document about monsters opens on the monsters. The opening image is wide, 2100 × 900 for example, and its bottom left stays calm: the title goes there.
- Images come from the work: your drawings, the screens, a place photographed in the engine, a chart. An image made to decorate teaches nothing. No capture at hand? Compose the scene with the drawings of the game, on a canvas in the page.
- A colour has a single meaning. Blue: look here. Amber: it is waiting for an answer, or it is proposed. Green: it is decided, or it is fine. Red: something is wrong. The rest is grey.

## Asking a question

```html
<section class="trancher">
  <h2>How do we calm the archers down?</h2>
  <p class="pourquoi">Three of them win 71 fights out of 100. A strong team should stay under 60.</p>
  <div class="options">
    <button class="option"><b>Strengthen the shield <span class="conseil">Recommended</span></b><span class="dit">54 wins out of 100. The other teams hardly move.</span></button>
    <button class="option"><b>Take one square off their range</b><span class="dit">57 out of 100, but a single archer becomes useless.</span></button>
  </div>
  <p class="suite">In the meantime, nothing changes in the game.</p>
</section>
```

The answer is saved in the person's note, on the right in Calque, and `--notes` gives it to you word for word. It is the words in bold, so they must be understood on their own. Your scripts can listen to `tranche` on the card; `detail` is the `value` of the button touched.

- Several answers at once: `data-plusieurs` on `.options`.
- Answering in their own words: `<textarea class="champ" placeholder="Or say it your way"></textarea>` under the options, or instead of them.
- An answer can be shown: `<img class="image" src="images/a.webp" alt="">` first in the button. An answer can be heard: `data-son="sounds/a.mp3"` on the button.
- A question already decided: `class="trancher fait"`, with the person's words in `<blockquote class="parole">`.

Any piece that carries `data-question` becomes a question, with its own words. Two questions on the same page never have the same words, nor two things in the same list the same name: an answer is stored under its question.

```html
<ul class="a-juger" data-question="The sound of each unit">
  <li><img class="pastille" src="images/archer.webp" alt=""><div><b>The archer</b><i>A string that snaps</i></div><span class="juge"></span></li>
  <li><img class="pastille" src="images/healer.webp" alt=""><div><b>The healer</b><i>A small bell</i></div><span class="juge"></span></li>
</ul>
<button class="bouton" data-tout="The sound of each unit">All good, except what I marked</button>

<label class="curseur" data-question="The speed of the fights" data-unite="%">Speed<input type="range" min="50" max="200" value="100"></label>

<label class="demande"><span>What is this unit called?</span><input class="champ" placeholder="A name, or an idea"></label>
```

- `.a-juger`: each line gets a ✓ and a ✕, and the answer says “Good: The archer” and “To change: The healer”. `data-oui` and `data-non` change these two words.
- **Judging images**: `.a-juger` around a `.galerie` or `.portraits`, and each image in `<div data-nom="The shop, empty">`, followed by its `<span class="juge"></span>`. The two buttons go to the right of its words. If a card has the same name, it can be judged from the card too.
- `data-tout`: for a long list, one button puts a ✓ on everything not marked yet. It carries the question of the list, and goes right after it. Empty, it counts for every list on the page.
- `.curseur`: the value left there. The page listens to `input` to show the effect right away.
- `.demande`: a field, a text area (`<textarea class="champ">`) or a list (`<select class="champ">`). Several in a row make a form.
- A piece of your own: `Calque.repondre('My team', 'Two shields in front, one archer behind')`. On coming back to the page, the `reponses` event of `window` gives back everything that was answered.

Opened in a browser, outside Calque, the page says so: nothing is saved there, but a button copies all the answers.

## Showing

The opening accepts, instead of its image, several images side by side, to be compared:

```html
<div class="volets">
  <div class="volet elu"><img src="images/stall.webp" alt="The shop, as a stall"><span class="nom">The stall <span class="etat valide">Chosen</span></span></div>
  <div class="volet"><img src="images/cart.webp" alt="The shop, as a cart"><span class="nom">The cart</span></div>
</div>
```

It also accepts a `<canvas class="image">` animated by `Calque.anime`, or drawings placed on the image: everything before `.dire` goes under the dark veil.

```html
<div class="portraits">
  <button class="portrait" data-fiche="giant">
    <span class="cadre"><img class="fond" src="images/plain.webp" alt=""><img class="lui" src="images/giant.webp" alt="" style="--h: 108"></span>
    <b>The giant <span>900 health</span></b><i>Hits slowly, but three squares at once.</i>
  </button>
</div>

<section class="bande">
  <img class="image" src="images/plain.webp" alt="">
  <div class="dire"><h3>The units, at the same scale</h3><p>An image from one edge of the page to the other.</p></div>
  <div class="rang" style="--hauteur: 340px">
    <div style="--h: 100"><img src="images/giant.webp" alt="The giant"><span>The giant</span></div>
    <div style="--h: 58"><img src="images/archer.webp" alt="The archer"><span>The archer</span></div>
  </div>
</section>

<div class="galerie">
  <button class="vignette"><span class="cadre"><img src="images/shop-empty.webp" alt=""></span><b>The shop, empty</b><i>When there is nothing left to buy.</i></button>
</div>

<figure class="scene"><div class="cadre"><img src="images/screen.webp" alt="The shop, at the third round"></div><figcaption>The screen, as it is in the game.</figcaption></figure>
```

| Piece | To show |
|---|---|
| `.portrait` | Someone, or something, standing in front of its place. The drawing is cut out; `--h` is its height, and above 100 it sticks out of the frame. |
| `.bande` | A scene from edge to edge. `.rang` puts cut-out drawings on the same ground, `--h` from 0 to 100. |
| `.galerie` | Images to look at large, with a click. `data-grand` gives a finer image than the thumbnail; `--forme: 4 / 3` changes their shape. |
| `.scene` | The game: a screen, a film, something to play. Nothing of the style enters it. |
| `.planche` | A cut-out drawing, laid on paper. |
| `.duo` | An image, and what is said about it right next to it. |
| `.pastille` | A small face next to a name. `.pastille.lieu`: a small place. |

A card opens over the page, with arrows to go to the next one:

```js
Calque.fiches([{ id: 'giant', sur: 'Rare unit', nom: 'The giant', dit: 'Hits slowly, but three squares at once.',
  image: 'images/giant.webp', fond: 'images/plain.webp', faits: [['Health', '900'], ['Fears', 'Archers']] }]);
```

## Counting

```html
<dl class="barres">
  <div class="ici" style="--v: 71"><dt>Three archers</dt><dd>71%</dd></div>
  <div style="--v: 48"><dt>Two shields</dt><dd>48%</dd></div>
</dl>

<dl class="ecarts"><div style="--a: 71; --b: 54"><dt>Three archers</dt><dd><span>71 →</span> 54%</dd></div></dl>

<table class="tableau">
  <thead><tr><th>Team</th><th class="n">Wins</th></tr></thead>
  <tbody><tr class="vedette"><td>Three archers <span class="doux">and a shield</span></td><td class="n ici">71%</td></tr></tbody>
</table>

<div id="gold"></div>
```

```js
Calque.courbes('#gold', { x: ['Round 1', 'Round 2', 'Round 3'], unite: ' coins',
  series: [{ nom: 'Spend it all', valeurs: [5, 9, 12], ici: true }, { nom: 'Save', valeurs: [5, 7, 16] }] });
```

- `.barres` compares quantities, `--v` from 0 to 100. `.ecarts` goes from before (`--a`) to after (`--b`). `Calque.courbes` follows what evolves; three other curves at most. `.ici` puts in blue what is being talked about, once per drawing.
- `.tableau`: `.n` for a column of numbers. `.tableau.croise` says who beats whom: each `<td style="--v: 72">` is tinted according to its number.
- `.nombres`: two or three numbers that sum up, `<dl class="nombres"><div><dt>fights played</dt><dd>30,000</dd></div></dl>`.
- A drawing of numbers of your own: the classes `.courbe`, `.axe` and `.fin`, `Calque.aLaLargeur(box, draw)` to redo it when the window changes, and `Calque.bulle(html, x, y)` to read a number with the mouse.

## Telling, listening, acting

```html
<div class="texte"><h3>Why they win</h3><p>Running text, in real paragraphs.</p><ul><li>A list.</li></ul></div>

<dl class="faits"><div><dt>Health</dt><dd>900</dd></div><div><dt>Fears</dt><dd>Archers</dd></div></dl>

<ol class="etapes"><li class="faite"><b>The fight</b><p>It can be played.</p></li><li class="ici"><b>The shop</b><p>In progress.</p></li><li><b>The sounds</b></li></ol>

<blockquote class="parole">“Too much text.”</blockquote>

<p class="note">A remark that changes how what comes before is read.</p>

<div class="lecteur" data-son="sounds/victory.mp3" data-nom="Victory"></div>

<div class="commandes">
  <div class="choix" role="group" aria-label="What the table shows"><button value="wins" aria-pressed="true">Wins</button><button value="length" aria-pressed="false">Length</button></div>
  <button class="bouton fort" data-ic="joue">Replay</button>
  <label class="inter"><input type="checkbox" checked>The names</label>
</div>

<details class="plus"><summary>How it is measured</summary><div><p>How many tries, and with what.</p></div></details>
```

- `.choix` changes what is being looked at. The page listens to `choix`; `detail` is the `value` of the button.
- `data-ic` puts a sign: `joue`, `pause`, `avant`, `suivant`, `ferme`, `coche`, `fleche`, `ouvre`, `plus`, `recommence`. `.bouton.seul` carries only a sign, and an `aria-label`.
- `.partie.large` takes the full width: for portraits, a band, a large table.

## Before delivering

Look at the page as it will open, at 852 then at 1280 pixels wide, **in light and in dark**: Calque chooses, and the page follows. [depot.md](depot.md) says how to photograph it. Then read it again with these questions:

- With the first screen alone, do we know what you found, and see what you are talking about?
- Can the question be understood without reading the rest? Each answer too?
- What does not help to decide, and is not folded?
- Is every word in the person's language?
