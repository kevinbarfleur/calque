---
name: calque
description: Montrer un travail dans Calque, l'application où la personne essaie ce que ses agents livrent et donne son avis. À lire dès qu'un travail se joue, se regarde, s'écoute ou se compare (combat, niveau, équilibrage, interface, dessin, animation, son, règle écrite), dès qu'il y a quelque chose à présenter ou à faire choisir (audit, recherche, résultats, proposition, formulaire), avant de reprendre un travail déjà montré, et quand la personne parle de Calque, d'un livrable ou d'un avis.
---

# Montrer un travail dans Calque

Calque est une application Windows, ouverte sur l'ordinateur de la personne avec qui tu travailles. Tu prépares un dossier, avec un fichier `depot.json` qui le décrit, et Calque le montre dans sa fenêtre : un jeu s'y joue, une page s'y ouvre, un dessin s'y regarde de près. La personne écrit son avis au même endroit, photos comprises, et tu le lis.

## D'abord, la fiche du projet

Calque est le même pour tous les jeux. Ce qui est propre à celui-ci tient dans `CALQUE.md`, à la racine du projet : ce qui se juge ici, les noms des sujets, quelle vue montre quel travail, et comment la personne veut qu'on lui parle. **Relis-la avant chaque livraison.** Là où elle contredit ce qui suit, c'est elle qui a raison.

Elle n'existe pas encore ? Écris-la avant de livrer quoi que ce soit : [fiche.md](fiche.md) explique comment.

## Les commandes

En ouvrant Calque, la personne lui fait écrire où il se trouve. Avec Git Bash :

```bash
CALQUE="$(cat "$LOCALAPPDATA/Calque/programme.txt")"
"$CALQUE" --avis
```

Avec PowerShell :

```powershell
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$calque = Get-Content "$env:LOCALAPPDATA\Calque\programme.txt" -Encoding UTF8
& $calque --avis | Out-String
```

| Commande | Ce qu'elle fait |
|---|---|
| `--avis [sujet]` | Donne les avis qui attendent une suite, et où sont leurs photos. |
| `--verifier <dossier>` | Dit ce qui manque à un dépôt, sans rien ranger. |
| `--deposer <dossier>` | Vérifie, puis range une copie du dossier. Calque la montre dans les secondes qui suivent. |
| `--skill .` | Remet cette skill à jour, après une nouvelle version de Calque. La fiche du projet ne change pas. |

Aucune n'ouvre de fenêtre. Si `programme.txt` manque, demande à la personne d'ouvrir Calque une fois. Si tu travailles sur une autre machine que la sienne, tu ne peux pas déposer : dis-le.

## Livrer un travail

1. **Lis les avis** qui attendent. Ils passent avant une nouveauté.
2. **Choisis le sujet et la vue**, avec la fiche. Une livraison pose une ou deux questions, celles qui font avancer. Elle ne raconte pas ta journée.
3. **Prépare un dossier hors du projet**, dans le dossier temporaire par exemple : tes fichiers et `depot.json`. Le format est dans [depot.md](depot.md). Lis aussi [document.md](document.md) pour ce qui se lit dans une page : Calque en fournit le style. Et [jeu.md](jeu.md) pour un jeu qui se joue dans la fenêtre.
4. **Regarde-le comme elle le verra** : chaque image, la page à la largeur de Calque, en clair et en sombre, le jeu lancé sans fenêtre et ce qu'il écrit. Ce que tu n'as pas pu essayer, dis-le dans `change`.
5. **Dépose.** La commande refuse un dossier incomplet et dit pourquoi. Lis aussi ses « À savoir ».
6. **Préviens en une phrase** : quoi essayer, dans quel sujet, et ce que tu veux savoir. « Le combat des deux soigneurs est dans Calque, sujet « Les combats » : est-ce qu'il traîne ? »

## Choisir la vue

Montre ce qu'il faut décider, pas tout ce que tu as fait.

| Ce qu'il y a à juger | La vue | Ce qui la rend utile |
|---|---|---|
| Une sensation, un rythme, un combat, un menu | `jouer` | Un bouton par situation, qui part juste avant ce qu'il faut voir. La personne ne doit jamais avoir à recréer une situation pour la juger. |
| Un audit, une recherche, une proposition, des choix à faire | `page` | Un document dans le style de Calque : [document.md](document.md). Le résultat en une phrase, sur une image du sujet ; la question juste après, à laquelle la personne répond en touchant une réponse ; le détail, replié. |
| Des nombres, un équilibrage, plusieurs pistes | `page` | Un document aussi. Tout côte à côte, avant et après, la différence visible sans calcul. Les nombres viennent de parties jouées par la machine : dis combien. |
| Une disposition : niveau, plateau, parcours | `carte` | Chaque lieu dit pourquoi il est là. Quand un personnage se promène, la carte et le jeu se parlent. |
| Une image, une interface, un personnage | `dessins` | À la taille du jeu, sur son vrai fond, à côté de ce qui existe déjà. |
| Un mouvement, un effet, un enchaînement | `film` | Court, à la vitesse du jeu. |
| Un son, une musique | `musique` | Un titre par morceau. Un bruit qui accompagne un geste se juge mieux dans le jeu. |
| Une règle, un texte court | `fiche` | Une page au plus : ce qui change d'abord, puis un exemple avec des nombres. |

- Un sujet réunit plusieurs vues, et on passe de l'une à l'autre d'un bouton. Un combat à jouer et, derrière, le résultat de mille combats pareils s'expliquent l'un l'autre : mets-les dans le même sujet.
- Plusieurs pistes se montrent ensemble, dans une seule livraison, avec celle que tu conseilles et pourquoi.
- Une vue remplace la précédente de la même sorte. Redépose seulement ce qui a changé.

## Lire un avis

`--avis` donne les réponses touchées dans ta page, chacune sous sa question et mot pour mot, puis le texte, le dépôt et l'endroit dont la personne parle, et les chemins de ses photos. Ouvre ces photos : elles montrent souvent ce que le texte ne dit pas. Réponds par un nouveau dépôt du même sujet, dont le `change` commence par ce qu'elle a demandé.

« C'est bon » veut dire fini : n'y reviens pas sans raison nouvelle.

Un avis porte parfois sur ta façon de montrer : « trop de texte », « mets toujours l'ancien à côté ». Corrige alors `CALQUE.md` tout de suite, avec ses mots, pour que les prochaines livraisons en tiennent compte.

## Ce qui ne change pas

- Ne touche pas au dossier des livrables à la main. Un dépôt et un avis déjà rangés ne se modifient pas et ne s'effacent pas : une correction est un nouveau dépôt.
- N'ouvre ni Calque ni le jeu sur l'écran de la personne sans qu'elle l'ait demandé : une fenêtre qui surgit lui prend le clavier. Godot se lance sans fenêtre et sans bruit avec `--headless`.
- Dis ce qui est validé, ce que tu proposes, et ce qui n'est pas encore essayé.
