# Écrire un document

Un document est une page qu'on lit pour comprendre ou pour décider : un audit, une recherche, des résultats, une proposition, une comparaison, un plan, un formulaire. Calque en fournit le style : les lettres, les couleurs, les boutons et l'ordre de lecture. Tu n'as rien de tout ça à choisir. La personne apprend à lire un document une seule fois, et les suivants se lisent pareil, quel que soit l'agent.

**Ce qui appartient au jeu garde son propre air** : une scène, un écran, un dessin, un niveau, un essai jouable. Montré dans un document, il va dans un cadre, et le style s'arrête au bord. Une page qui n'est qu'une scène du jeu ne s'en sert pas.

## Commencer

Copie le dossier [document/](document/modele.html) de cette skill à côté de ta page, sous le nom `calque`, et pars de son `modele.html` :

```
mon-depot/
  depot.json
  index.html          copie de modele.html
  calque/             document.css, document.js et les lettres
  images/
```

- Les fichiers de `calque/` ne se changent pas : Calque y remet sa version chaque fois qu'il montre la page. Si le style évolue, tous les documents suivent.
- Ce qui est propre à ta page va dans sa balise `<style>` et dans son script, placé après `calque/document.js`. N'y mets ni police, ni couleur de texte, ni bouton à toi : prends les pièces ci-dessous et les couleurs du style, comme `var(--second)` ou `var(--bleu)`.
- `--ambiance` est la couleur du sujet, prise dans son image. Elle ne teinte que les fonds d'images.

## Toujours le même ordre

1. **L'ouverture** : l'image du sujet, et le résultat en une phrase posé dessus.
2. **Où ça en est** : validé, proposé, pas testé. Toujours les trois.
3. **À trancher** : la question, avec les réponses possibles. Une, deux au plus. Rien à décider ? Pas de carte.
4. **Le travail** : une partie par idée, avec autant d'images qu'il en faut.
5. **Pour aller plus loin** : tout le détail, replié.

## Les mots et les images

- Le titre est le résultat, pas le sujet. « Trois archers gagnent 71 combats sur 100 », et non « Analyse de l'équilibrage ».
- Écris pour quelqu'un qui n'a rien suivi : des phrases courtes, les mots du jeu, aucun nom de fichier ni de variable. Un nombre dit d'où il vient.
- Sois complet, mais range : ce qui aide à décider se voit tout de suite, le reste est replié. Rien ne se perd.
- **Montre la chose.** Un document sur des monstres s'ouvre sur les monstres. L'image d'ouverture est large, 2100 × 900 par exemple, et son bas à gauche reste calme : le titre s'y pose.
- Les images viennent du travail : tes dessins, les écrans, un lieu photographié dans le moteur, un graphique. Une image faite pour décorer n'apprend rien. Pas de capture sous la main ? Compose la scène avec les dessins du jeu, sur une toile de la page.
- Une couleur a un seul sens. Bleu : regarde ici. Ambre : ça attend une réponse, ou c'est proposé. Vert : c'est décidé, ou ça va. Rouge : ça ne va pas. Le reste est gris.

## Poser une question

```html
<section class="trancher">
  <h2>Comment calmer les archers ?</h2>
  <p class="pourquoi">À trois, ils gagnent 71 combats sur 100. Une équipe forte devrait rester sous 60.</p>
  <div class="options">
    <button class="option"><b>Renforcer le bouclier <span class="conseil">Conseillé</span></b><span class="dit">54 victoires sur 100. Les autres équipes ne bougent presque pas.</span></button>
    <button class="option"><b>Leur enlever une case de portée</b><span class="dit">57 sur 100, mais un archer seul ne sert plus à rien.</span></button>
  </div>
  <p class="suite">En attendant, rien ne change dans le jeu.</p>
</section>
```

La réponse s'enregistre dans la note de la personne, à droite dans Calque, et `--notes` te la donne mot pour mot. Ce sont les mots en gras, alors ils doivent se comprendre seuls. Tes scripts peuvent écouter `tranche` sur la carte ; `detail` est la `value` du bouton touché.

- Plusieurs réponses à la fois : `data-plusieurs` sur `.options`.
- Répondre à sa façon : `<textarea class="champ" placeholder="Ou dis-le à ta façon"></textarea>` sous les options, ou à leur place.
- Une réponse se montre : `<img class="image" src="images/a.webp" alt="">` en premier dans le bouton. Une réponse s'écoute : `data-son="sons/a.mp3"` sur le bouton.
- Une question déjà tranchée : `class="trancher fait"`, avec les mots de la personne dans `<blockquote class="parole">`.

Toute pièce qui porte `data-question` devient une question, avec ses mots à elle. Deux questions d'une même page n'ont jamais les mêmes mots, ni deux choses d'une même liste le même nom : une réponse est rangée sous sa question.

```html
<ul class="a-juger" data-question="Le bruit de chaque unité">
  <li><img class="pastille" src="images/archer.webp" alt=""><div><b>L'archer</b><i>Une corde qui claque</i></div><span class="juge"></span></li>
  <li><img class="pastille" src="images/soigneur.webp" alt=""><div><b>Le soigneur</b><i>Une petite cloche</i></div><span class="juge"></span></li>
</ul>
<button class="bouton" data-tout="Le bruit de chaque unité">Tout me va, sauf ce que j'ai marqué</button>

<label class="curseur" data-question="La vitesse des combats" data-unite=" %">Vitesse<input type="range" min="50" max="200" value="100"></label>

<label class="demande"><span>Comment s'appelle cette unité ?</span><input class="champ" placeholder="Un nom, ou une idée"></label>
```

- `.a-juger` : chaque ligne reçoit un ✓ et un ✕, et la réponse dit « Ça va : L'archer » et « À changer : Le soigneur ». `data-oui` et `data-non` changent ces deux mots.
- **Juger des images** : `.a-juger` autour d'une `.galerie` ou de `.portraits`, et chaque image dans `<div data-nom="La boutique, vide">`, suivie de son `<span class="juge"></span>`. Les deux boutons se rangent à droite de ses mots. Si une fiche porte le même nom, on juge aussi depuis la fiche.
- `data-tout` : pour une longue liste, un bouton met un ✓ à tout ce qui n'est pas encore marqué. Il porte la question de la liste, et se met juste après elle. Vide, il vaut pour toutes les listes de la page.
- `.curseur` : la valeur laissée. La page écoute `input` pour montrer l'effet tout de suite.
- `.demande` : un champ, une zone de texte (`<textarea class="champ">`) ou une liste (`<select class="champ">`). Plusieurs à la suite font un formulaire.
- Une pièce à toi : `Calque.repondre('Mon équipe', 'Deux boucliers devant, un archer derrière')`. Au retour sur la page, l'événement `reponses` de `window` redonne tout ce qui avait été répondu.

Ouverte dans un navigateur, hors de Calque, la page le dit : rien ne s'y enregistre, mais un bouton copie toutes les réponses.

## Montrer

L'ouverture accepte, à la place de son image, plusieurs images à égalité, que l'on compare :

```html
<div class="volets">
  <div class="volet elu"><img src="images/echoppe.webp" alt="La boutique, en échoppe"><span class="nom">L'échoppe <span class="etat valide">Choisie</span></span></div>
  <div class="volet"><img src="images/chariot.webp" alt="La boutique, en chariot"><span class="nom">Le chariot</span></div>
</div>
```

Elle accepte aussi une toile `<canvas class="image">` animée par `Calque.anime`, ou des dessins posés sur l'image : tout ce qui précède `.dire` passe sous le voile sombre.

```html
<div class="portraits">
  <button class="portrait" data-fiche="geant">
    <span class="cadre"><img class="fond" src="images/plaine.webp" alt=""><img class="lui" src="images/geant.webp" alt="" style="--h: 108"></span>
    <b>Le géant <span>900 de vie</span></b><i>Il frappe lentement, mais trois cases à la fois.</i>
  </button>
</div>

<section class="bande">
  <img class="image" src="images/plaine.webp" alt="">
  <div class="dire"><h3>Les unités, à la même échelle</h3><p>Une image d'un bord à l'autre de la page.</p></div>
  <div class="rang" style="--hauteur: 340px">
    <div style="--h: 100"><img src="images/geant.webp" alt="Le géant"><span>Le géant</span></div>
    <div style="--h: 58"><img src="images/archer.webp" alt="L'archer"><span>L'archer</span></div>
  </div>
</section>

<div class="galerie">
  <button class="vignette"><span class="cadre"><img src="images/boutique-vide.webp" alt=""></span><b>La boutique, vide</b><i>Quand il ne reste plus rien à acheter.</i></button>
</div>

<figure class="scene"><div class="cadre"><img src="images/ecran.webp" alt="La boutique, au troisième tour"></div><figcaption>L'écran, tel qu'il est dans le jeu.</figcaption></figure>
```

| Pièce | Pour montrer |
|---|---|
| `.portrait` | Quelqu'un, ou quelque chose, debout devant son lieu. Le dessin est détouré ; `--h` est sa hauteur, et au-dessus de 100 il sort du cadre. |
| `.bande` | Une scène d'un bord à l'autre. `.rang` y met des dessins détourés sur le même sol, `--h` de 0 à 100. |
| `.galerie` | Des images à regarder en grand, d'un clic. `data-grand` donne une image plus fine que la vignette ; `--forme: 4 / 3` change leur format. |
| `.scene` | Le jeu : un écran, un film, un essai jouable. Rien du style n'y entre. |
| `.planche` | Un dessin détouré, posé sur du papier. |
| `.duo` | Une image, et ce qu'on en dit juste à côté. |
| `.pastille` | Un petit visage à côté d'un nom. `.pastille.lieu` : un petit lieu. |

Une fiche s'ouvre par-dessus la page, avec les flèches pour passer à la suivante :

```js
Calque.fiches([{ id: 'geant', sur: 'Unité rare', nom: 'Le géant', dit: 'Il frappe lentement, mais trois cases à la fois.',
  image: 'images/geant.webp', fond: 'images/plaine.webp', faits: [['Vie', '900'], ['Craint', 'Les archers']] }]);
```

## Compter

```html
<dl class="barres">
  <div class="ici" style="--v: 71"><dt>Trois archers</dt><dd>71 %</dd></div>
  <div style="--v: 48"><dt>Deux boucliers</dt><dd>48 %</dd></div>
</dl>

<dl class="ecarts"><div style="--a: 71; --b: 54"><dt>Trois archers</dt><dd><span>71 →</span> 54 %</dd></div></dl>

<table class="tableau">
  <thead><tr><th>Équipe</th><th class="n">Victoires</th></tr></thead>
  <tbody><tr class="vedette"><td>Trois archers <span class="doux">et un bouclier</span></td><td class="n ici">71 %</td></tr></tbody>
</table>

<div id="or"></div>
```

```js
Calque.courbes('#or', { x: ['Manche 1', 'Manche 2', 'Manche 3'], unite: ' pièces',
  series: [{ nom: 'Tout dépenser', valeurs: [5, 9, 12], ici: true }, { nom: 'Économiser', valeurs: [5, 7, 16] }] });
```

- `.barres` compare des quantités, `--v` de 0 à 100. `.ecarts` va d'avant (`--a`) à après (`--b`). `Calque.courbes` suit ce qui évolue ; trois autres courbes au plus. `.ici` met en bleu ce dont on parle, une seule fois par dessin.
- `.tableau` : `.n` pour une colonne de nombres. `.tableau.croise` dit qui bat qui : chaque `<td style="--v: 72">` se teinte selon son nombre.
- `.nombres` : deux ou trois nombres qui résument, `<dl class="nombres"><div><dt>combats joués</dt><dd>30 000</dd></div></dl>`.
- Un dessin de nombres à toi : les classes `.courbe`, `.axe` et `.fin`, `Calque.aLaLargeur(boite, dessine)` pour le refaire quand la fenêtre change, et `Calque.bulle(html, x, y)` pour lire un nombre à la souris.

## Raconter, écouter, agir

```html
<div class="texte"><h3>Pourquoi ils gagnent</h3><p>Du texte suivi, en vrais paragraphes.</p><ul><li>Une liste.</li></ul></div>

<dl class="faits"><div><dt>Vie</dt><dd>900</dd></div><div><dt>Craint</dt><dd>Les archers</dd></div></dl>

<ol class="etapes"><li class="faite"><b>Le combat</b><p>Il se joue.</p></li><li class="ici"><b>La boutique</b><p>En cours.</p></li><li><b>Les sons</b></li></ol>

<blockquote class="parole">« Trop de texte. »</blockquote>

<p class="note">Une remarque qui change la lecture de ce qui précède.</p>

<div class="lecteur" data-son="sons/victoire.mp3" data-nom="La victoire"></div>

<div class="commandes">
  <div class="choix" role="group" aria-label="Ce que montre le tableau"><button value="gagne" aria-pressed="true">Victoires</button><button value="duree" aria-pressed="false">Durée</button></div>
  <button class="bouton fort" data-ic="joue">Rejouer</button>
  <label class="inter"><input type="checkbox" checked>Les noms</label>
</div>

<details class="plus"><summary>Comment c'est mesuré</summary><div><p>Combien d'essais, et avec quoi.</p></div></details>
```

- `.choix` change ce qu'on regarde. La page écoute `choix` ; `detail` est la `value` du bouton.
- `data-ic` pose un signe : `joue`, `pause`, `avant`, `suivant`, `ferme`, `coche`, `fleche`, `ouvre`, `plus`, `recommence`. `.bouton.seul` ne porte qu'un signe, et un `aria-label`.
- `.partie.large` prend toute la largeur : pour des portraits, une bande, un grand tableau.

## Avant de déposer

Regarde la page comme elle s'ouvrira, à 852 puis à 1280 pixels de large, **en clair et en sombre** : Calque choisit, et la page suit. [depot.md](depot.md) dit comment la photographier. Puis relis-la avec ces questions :

- Avec le premier écran seul, sait-on ce que tu as trouvé, et voit-on de quoi tu parles ?
- La question se comprend-elle sans lire le reste ? Chaque réponse aussi ?
- Qu'est-ce qui ne sert pas à décider, et n'est pas replié ?
