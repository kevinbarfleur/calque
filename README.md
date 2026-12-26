# Calque

Un seul endroit pour essayer ce que des agents livrent, et leur répondre. Fait pour The Last Guest, et le même pour n'importe quel jeu : voir [« Pour un autre jeu »](#pour-un-autre-jeu).

Chaque fil dépose son travail dans un dossier. Calque le montre : la liste des sujets à gauche, le sujet ouvert au centre, l'avis de Kévin à droite. En haut, un bouton passe d'une vue à l'autre du même sujet : **Jouer** (le niveau, dans la fenêtre), **Carte**, **Dessins**, **Fiche**, et aussi Page, Film, Musique ou Programme. Pendant qu'on joue, Ctrl + Tab passe à la carte, puis ramène au même endroit, et Ctrl + P joint une photo à l'avis sans quitter le niveau. Un avis donné en jouant dit où on était dans le niveau ; sur un film ou un morceau, « Noter le moment » y écrit où on en est.

C'est une application Windows, en Rust avec GPUI, dans un seul fichier : `Calque.exe`. Elle ne demande pas internet.

## Où est quoi

| Dossier | Ce qu'il contient |
|---|---|
| `native/crates/calque/` | L'application. Commencer par `src/main.rs`, puis `src/fenetre.rs`. |
| `native/crates/live/` | Un programme Godot qui tourne dans la fenêtre. |
| `native/crates/ui/` | Les boutons, les listes, les couleurs et les polices, repris de Hideout. En anglais, comme là-bas. |
| `native/shaders/` | Les programmes graphiques déjà compilés, pour fabriquer Calque sans Windows. |
| `native/webview2/` | De quoi joindre le moteur de pages de Windows, pour montrer une page, un film ou une musique dans la fenêtre. |
| `skill/` | Le mode d'emploi de Calque pour les agents, le même pour tous les jeux : `SKILL.md`, le format des dépôts (`depot.md`), un jeu dans la fenêtre (`jeu.md`), et comment écrire la fiche d'un projet (`fiche.md`). Il est dans `Calque.exe`. |
| `godot/calque.gd` | À ajouter à un jeu, en 2D ou en 3D : la carte montre où est le joueur, peut l'emmener ailleurs, et un avis dit où en était la partie. |
| `outils/deposer.py` | Vérifie et range ce qu'un fil livre. |
| `outils/regarder.cjs` | Ouvre les pages d'un dépôt comme Calque les montre, et dit ce qui n'irait pas. |
| `outils/ecouter.py` | Écoute un niveau sans image ni haut-parleur, et dit ce qu'on y entend. |
| `outils/licences.py` | Écrit `LICENCES.txt`, les licences de ce que `Calque.exe` contient. |
| `branding/` | L'icône, et ce qui a mené à elle. |
| `essais/` | Ce qui tourne sur la machine de GitHub. `windows.ps1` essaie chaque vue, avec une petite bibliothèque de livrables et un niveau minuscule (`niveau/`). `auto-battler.ps1` suit une autre personne, du dossier reçu à la réponse à un avis, avec un jeu en 2D (`combat/`) et sa livraison (`livraison/`). `wine/` ouvre Calque sous Linux. |
| `docs/DEPOSER.md` | Ce qui est propre à The Last Guest : comment un de ses fils dépose un livrable, et où il lit les avis. |
| `docs/LISEZ-MOI.txt` | Pour la personne à qui on donne Calque. |
| `livrables/` | Les livrables eux-mêmes, sur l'ordinateur de Kévin. Jamais dans Git. |

## Fabriquer

Pousser suffit : `.github/workflows/windows.yml` fabrique `Calque.exe`, l'essaie sur un vrai Windows, et garde le programme et une image de chaque étape dans les fichiers du passage. Changer la skill refabrique le programme, puisqu'il la contient.

Depuis Linux, avec `gcc-mingw-w64-x86-64` et la cible `x86_64-pc-windows-gnu` :

```
cd native
GPUI_SHADERS_DIR=$PWD/shaders cargo build --release -p calque --target x86_64-pc-windows-gnu
```

Sur l'ordinateur de Kévin, passer par `native/build.ps1` : il limite la place que prend la compilation, parce que d'autres agents y travaillent en même temps.

Les essais du code : `cargo test -p calque -p live`, sous Linux ou Windows.

## Pour un autre jeu

L'application ne sait rien de The Last Guest : elle montre des dossiers. Ce qui change d'un jeu à l'autre tient dans une page, `CALQUE.md`, à la racine du projet : ce qui s'y juge, quelle vue montre quel travail, le style. L'agent de ce projet l'écrit une fois, en lisant le jeu, et la relit avant chaque livraison ; la personne la corrige à la main. Exemple : [essais/combat/CALQUE.md](essais/combat/CALQUE.md).

Pour le donner à quelqu'un, le fichier « Calque » d'un passage de GitHub est un dossier prêt : `Calque.exe`, `LISEZ-MOI.txt` et `LICENCES.txt`. En l'ouvrant la première fois, la personne copie une consigne et la colle à son agent, qui pose la skill dans son projet et s'en sert.

Sur l'ordinateur où est Calque, un agent n'a besoin de rien d'autre que lui. Ces demandes n'ouvrent pas de fenêtre :

| | |
|---|---|
| `Calque.exe --skill <projet>` | Pose la skill dans `.claude/skills/calque`, ou la remet à jour. |
| `Calque.exe --verifier <dossier>` | Dit ce qui manque à un dépôt. |
| `Calque.exe --deposer <dossier>` | Le vérifie, puis en range une copie parmi les livrables. |
| `Calque.exe --avis [sujet]` | Donne les avis qui attendent une suite. |

## Ce qu'on peut demander au lancement

`Calque.exe --livrables <dossier> --sujet <nom du dossier> --vue <genre> --jouer --muet`

Sans rien, Calque ouvre le dossier `livrables` à côté de lui, et le dernier sujet regardé. Ses réglages, son journal et les avis commencés sont dans `%LOCALAPPDATA%\Calque`.

Une seule fenêtre à la fois : lancer Calque une seconde fois ramène celle qui est ouverte.

## Sur l'ordinateur de Kévin

Calque est installé dans `%LOCALAPPDATA%\Programs\Calque` : c'est lui qu'ouvrent les icônes du menu Démarrer et du bureau. Les livrables, eux, sont dans `Documents\GitHub\calque\livrables`.

Pour donner une nouvelle version, il suffit de poser `Calque.exe` à côté de `livrables`. Le Calque installé la voit en quelques secondes et montre un bouton « Nouvelle version », en bas de la liste. Un clic la met à sa place et la rouvre. Si Windows refuse de la lancer, l'ancienne reprend sa place ; `Calque-avant.exe`, à côté, est l'ancienne tant que la nouvelle ne s'est pas ouverte.

## L'ancien Calque

L'atelier d'avant (plans en couches, télécommande, serveur Python) est dans l'historique : `git show a121f9a`. Rien ici n'en dépend plus.
