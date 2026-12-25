# Calque

Un seul endroit pour essayer ce que les fils livrent, et leur répondre.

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
| `godot/calque.gd` | À ajouter à un niveau : la carte montre où est le joueur, et peut l'emmener ailleurs. |
| `outils/deposer.py` | Vérifie et range ce qu'un fil livre. |
| `outils/regarder.cjs` | Ouvre les pages d'un dépôt comme Calque les montre, et dit ce qui n'irait pas. |
| `outils/ecouter.py` | Écoute un niveau sans image ni haut-parleur, et dit ce qu'on y entend. |
| `branding/` | L'icône, et ce qui a mené à elle. |
| `essais/` | Une petite bibliothèque de livrables, un niveau minuscule, et l'essai qui tourne sur la machine de GitHub. `essais/wine/` ouvre Calque sous Linux. |
| `docs/DEPOSER.md` | Comment un fil dépose un livrable, et où il lit les avis. |
| `livrables/` | Les livrables eux-mêmes, sur l'ordinateur de Kévin. Jamais dans Git. |

## Fabriquer

Pousser suffit : `.github/workflows/windows.yml` fabrique `Calque.exe`, l'essaie sur un vrai Windows, et garde le programme et une image de chaque étape dans les fichiers du passage.

Depuis Linux, avec `gcc-mingw-w64-x86-64` et la cible `x86_64-pc-windows-gnu` :

```
cd native
GPUI_SHADERS_DIR=$PWD/shaders cargo build --release -p calque --target x86_64-pc-windows-gnu
```

Sur l'ordinateur de Kévin, passer par `native/build.ps1` : il limite la place que prend la compilation, parce que d'autres agents y travaillent en même temps.

Les essais du code : `cargo test -p calque -p live`, sous Linux ou Windows.

## Ce qu'on peut demander au lancement

`Calque.exe --livrables <dossier> --sujet <nom du dossier> --vue <genre> --jouer --muet`

Sans rien, Calque ouvre le dossier `livrables` à côté de lui, et le dernier sujet regardé. Ses réglages, son journal et les avis commencés sont dans `%LOCALAPPDATA%\Calque`.

Une seule fenêtre à la fois : lancer Calque une seconde fois ramène celle qui est ouverte.

## Sur l'ordinateur de Kévin

Calque est installé dans `%LOCALAPPDATA%\Programs\Calque` : c'est lui qu'ouvrent les icônes du menu Démarrer et du bureau. Les livrables, eux, sont dans `Documents\GitHub\calque\livrables`.

Pour donner une nouvelle version, il suffit de poser `Calque.exe` à côté de `livrables`. Le Calque installé la voit en quelques secondes et montre un bouton « Nouvelle version », en bas de la liste. Un clic la met à sa place et la rouvre. Si Windows refuse de la lancer, l'ancienne reprend sa place ; `Calque-avant.exe`, à côté, est l'ancienne tant que la nouvelle ne s'est pas ouverte.

## L'ancien Calque

L'atelier d'avant (plans en couches, télécommande, serveur Python) est dans l'historique : `git show a121f9a`. Rien ici n'en dépend plus.
