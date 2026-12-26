# Calque, dans ce projet

**Le jeu.** Un auto-battler en 2D, vu de dessus, inventé pour essayer Calque. Deux équipes se battent toutes seules sur un plateau de 9 cases sur 5, en une vingtaine de secondes. Il y a quatre sortes d'unités (bouclier, lame, archer, soigneur) et six équipes toutes faites. Pas de boutique, pas de manches, pas de son.

## Ce qui se juge

- Est-ce qu'on comprend pourquoi une équipe gagne, rien qu'en regardant ?
- Est-ce qu'une équipe gagne trop souvent, ou jamais ?
- Est-ce que le combat traîne ?

## Les sujets

Un seul, « Un auto-battler d'essai », dans le dossier Combat, tant que le jeu tient dans un combat. Le combat, les nombres et cette fiche s'y répondent d'un bouton.

## Quand je travaille sur… je montre…

| Travail | Vue | Ce qu'il y a dedans |
|---|---|---|
| Une règle de combat | `jouer` | Le même combat avec l'ancienne règle, puis avec la nouvelle, sur une graine où l'issue change. Puis un ou deux combats où elle pourrait gêner. |
| | `page` | L'équilibrage, en document. L'équipe qui monte le plus donne le titre, posé sur un combat dont l'issue change : on le rejoue avec l'une ou l'autre règle. Puis ce qu'on fait de la règle, à trancher. Puis chaque équipe contre chaque autre, 1 000 combats par rencontre, avant et après, et la durée des combats. |
| La force d'une unité | `page` | La même page. Le combat le plus injuste devient un bouton de `jouer`. |
| Le dessin d'une unité | `dessins` | Sur le plateau, à sa taille, dans les deux couleurs, à côté des trois autres. |
| Un effet, un coup | `jouer` | Un combat où il arrive dans les cinq premières secondes. |

## Comment le jeu s'ouvre

- Export : préréglage « Windows ». `godot --headless --path . --export-release "Windows" <dossier>/jeu/MonJeu.exe`
- `-- --combat <1 à 3> --graine <nombre>` : un combat, tout de suite. `--regle avant` le joue avec l'ancienne règle.
- `--headless -- --simuler 1000` : chaque équipe contre chaque autre, avec les deux règles. Une ligne `BILAN {…}` par rencontre : combien de combats chacune gagne, et leur durée. Compter dix minutes sur un cœur ; `--equipe <1 à 5>` partage le travail.
- `--headless -- --raconter 1 --graine 1` : le premier combat, écrit pas à pas avec chaque règle, une ligne `COMBAT {…}` pour chacune. De quoi le rejouer dans une page.
- `Calque.dire` écrit : « combat 1 avec l'ancienne règle, graine 7, à 14 s, l'équipe bleue gagne ».

## Le style du jeu

Fond `#17161c`, cases `#211f28`. L'équipe de gauche est orange, `#e58a5c` ; celle de droite est bleue, `#62a9d8`. Un carré est un bouclier, une flèche une lame, un losange un archer, un rond avec une croix un soigneur : un document montre ces formes, pas seulement les noms.

Un document s'ouvre sur un vrai combat, redessiné sur une toile avec ce que `--raconter` en dit. `--ambiance: #46425e`.

## Ce que la personne veut

Rien de dit pour l'instant.

## À trancher

- Les six équipes sont censées coûter le même prix. Sans boutique, c'est une supposition.
- Un combat sans gagnant ne compte pour personne : les deux dernières unités tombent ensemble, ou il atteint 60 secondes. C'est 13 combats sur 30 000.
