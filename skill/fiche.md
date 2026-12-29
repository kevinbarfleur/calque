# Écrire la fiche du projet

`CALQUE.md`, à la racine du projet, dit comment on se sert de Calque **ici**. Elle tient en une page. Tu l'écris une fois, tu la relis avant chaque livraison, et la personne la corrige à la main quand elle veut. C'est par elle qu'un combat, une boutique ou une falaise ne se montrent pas de la même façon.

## D'où elle vient

Du projet, pas de tes habitudes. Lis ce qu'il dit déjà : `CLAUDE.md` ou `AGENTS.md`, le `README`, les documents de conception, `project.godot` (2D ou 3D, scène de départ, taille de la fenêtre), les scènes et les scripts principaux, les derniers commits. Lance le jeu sans fenêtre pour savoir ce qui marche aujourd'hui.

Ne pose pas une question dont la réponse est dans le projet. Ce que tu as dû deviner va dans « À trancher », avec ce que tu fais en attendant : la personne corrige plus vite qu'elle ne répond.

## Ce qu'elle dit

1. **Le jeu**, en deux ou trois phrases : ce que fait le joueur, comment on voit la scène, où en est le projet.
2. **Ce qui se juge** : les trois à cinq questions qui reviennent sans cesse dans ce jeu-là. C'est le cœur de la fiche. Une bonne question serait absurde pour un autre genre de jeu.
3. **Les sujets**, avec leurs noms exacts, et le dossier où chacun se range. Un sujet est une chose du jeu qu'on suit de version en version, pas une tâche ni une date. Entre trois et huit pour commencer. Un dossier est un domaine du jeu.
4. **Quand je travaille sur… je montre…** : pour chaque sorte de travail, le sujet, la vue, et ce qu'elle doit contenir pour qu'on puisse décider.
5. **Comment le jeu s'ouvre** : la commande d'export, les arguments qui mènent droit à une situation, ce que `Calque.dire` écrit. S'il manque de quoi partir d'une situation précise, c'est la première chose à ajouter au jeu : [jeu.md](jeu.md) explique comment.
6. **Le style du jeu** : ses couleurs, sa police et ses mots, pour ce qui le montre. Les documents ont déjà le leur, celui de Calque : [document.md](document.md). Dis seulement d'où viennent leurs images, et l'`--ambiance` de chaque sujet.
7. **Qui passe la liste en revue**, et quand : l'agent maître, celui qui coordonne les autres. [SKILL.md](SKILL.md) dit comment, à « Garder la liste rangée ».
8. **Ce que la personne veut**, dans ses mots, avec la date. Rien que tu aies déduit.
9. **À trancher**.

Avant de la garder, relis-la comme si tu ne connaissais rien au projet : saurais-tu quoi déposer demain ? Enlève chaque phrase qui serait vraie pour n'importe quel jeu.

## Un exemple : un auto-battler en 2D

Le jeu est inventé. Prends-en la forme et la précision, pas le contenu.

```markdown
# Calque, dans ce projet

**Le jeu.** Un auto-battler en 2D, vu de dessus. Entre deux combats, on achète des unités et on les place sur
un plateau de 9 cases sur 5. Le combat se joue ensuite tout seul, en une trentaine de secondes. Dix-huit
unités sur trente se battent, la boutique marche, il n'y a pas encore de son.

## Ce qui se juge
- Est-ce qu'on comprend pourquoi on a gagné ou perdu, sans relire les règles ?
- Est-ce qu'une équipe gagne trop souvent, ou jamais ?
- Est-ce qu'on a envie de changer son équipe après une défaite ?
- Est-ce que le combat traîne ?

## Les sujets
- Dossier Combat : « Les combats », « L'équilibrage », « Les règles ».
- Dossier Unités : « Les unités ».
- Dossier Interfaces : « La boutique », « L'interface ».

## Quand je travaille sur… je montre…
| Travail | Sujet | Vue | Ce qu'il y a dedans |
|---|---|---|---|
| Une unité, un pouvoir, une règle de combat | Les combats | `jouer` | Trois combats au plus, graine 7, chacun choisi parce que le changement s'y voit. Quand une règle change, le même combat avec l'ancienne. |
| L'équilibrage | L'équilibrage | `page` | Équipe contre équipe, la part de victoires sur 1 000 combats, avant et après. En couleur ce qui dépasse 60 %. Sous le tableau, la durée des combats. |
| | L'équilibrage | `jouer` | Le combat le plus injuste des mille, avec sa graine. |
| L'or, les prix, les manches | La boutique | `jouer` | Un départ à la manche 1, un autre à la manche 6 avec 20 pièces. |
| | La boutique | `page` | L'or gagné et dépensé, manche par manche, pour trois façons de jouer. |
| Le dessin d'une unité | Les unités | `dessins` | Sur le vrai plateau, à sa taille, dans les deux couleurs d'équipe, à côté de trois unités déjà validées. |
| Une animation, un effet | Les unités | `film` | Dans un vrai combat, puis quatre fois plus lent. |
| Un écran | L'interface | `dessins` | Un dessin par état : vide, plein, survolé, trop cher. Dès que ça marche, `jouer`. |
| Une règle à décider | Les règles | `fiche` | Ce qui change, puis un combat raconté coup par coup, avec les nombres. |

## Comment le jeu s'ouvre
- Export : préréglage « Windows ». `godot --headless --path . --export-release "Windows" <dossier>/jeu/Jeu.exe`
- `-- --combat <1 à 12> --graine <nombre>` : un combat, tout de suite. `-- --manche <nombre> --or <nombre>` : la boutique.
- `--headless -- --simuler 1000` : mille combats de chaque sorte sans image, le bilan en JSON.
- `Calque.dire` écrit : « manche 6, combat 2, graine 7, à 14 s, l'équipe bleue gagne ».

## Le style du jeu
Fond `#17161c`, équipe orange `#e58a5c`, équipe bleue `#62a9d8`. Police : `interface/polices/`.
On dit « manche », « unité », « graine ». Pas de rouge et vert pour comparer : ce sont déjà les dégâts et les soins.
Un document s'ouvre sur le plateau, redessiné avec les images de `unites/`, au moment dont il parle. `--ambiance: #4a4560`.

## Qui range
La conversation « Production », qui répartit le travail : `--revue` à la fin de chaque étape, et après chaque
export qui change les arguments du jeu.

## Ce que la personne veut
- « Montre-moi le combat, pas un paragraphe sur le combat. » (12 mars)
- Aucune fenêtre ouverte pendant qu'elle travaille. (12 mars)

## À trancher
- Une égalité au bout de 60 secondes : comptée comme une défaite des deux côtés, en attendant.
```

## Pour un autre genre de jeu

La forme reste, ce qui se juge change :

- **On explore, en 2D ou en 3D.** Sait-on où aller, a-t-on envie d'aller voir ? La `carte`, où chaque lieu dit pourquoi il est là, et `jouer` avec un départ par endroit important. Le jeu et la carte se parlent.
- **Adresse, plateforme.** Est-ce que le geste est agréable ? `jouer`, un bouton par passage, et deux réglages du même saut à essayer l'un après l'autre.
- **Cartes, tour par tour.** Est-ce qu'il y a un vrai choix ? `jouer` à partir d'une main ou d'une position donnée, et une `page` qui montre ce qui se joue vraiment sur des milliers de parties.
- **Gestion.** Est-ce que la partie s'essouffle ? `jouer` à la dixième puis à la quarantième minute, et une `page` qui déroule une partie entière.
- **Récit.** Est-ce qu'on a envie de la suite ? `jouer` à partir de la scène, et une `fiche` avec le texte seul.

## Une fois écrite

Dépose-la dans Calque : sujet « La fiche du projet », dossier « Documents », vue `fiche`, et les questions de « À trancher » dans `a_regarder`. Continue ton travail sans attendre la réponse.

Corrige-la dès qu'une note porte sur ta façon de montrer, qu'un sujet naît, que la liste change de dossiers, ou que le jeu sait s'ouvrir autrement. Si elle dépasse une page, c'est qu'elle raconte : coupe.
