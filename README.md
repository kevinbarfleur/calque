# Calque

L'application Windows où l'on essaie ce que ses agents livrent, et où on leur laisse ses notes. Elle a été faite pour The Last Guest, et c'est la même pour n'importe quel jeu.

Un agent range son travail dans un dossier, et Calque le montre dans sa fenêtre : un niveau s'y joue, un document s'y lit et s'y tranche, un dessin s'y regarde de près, un film et une musique s'y passent. L'accueil met en avant ce qui est nouveau, et Calque y revient tout seul à chaque livraison. À gauche, les sujets, rangés en dossiers. En haut, un bouton par vue du même sujet : du jeu à sa carte, de la carte aux nombres. À droite, une note, qui s'enregistre pendant qu'on l'écrit et reste accrochée à ce qu'on regarde. Quand on a fini, on dit à son agent de la lire.

![À gauche, les sujets rangés en dossiers. Au centre, un document à lire et à trancher. À droite, ce qui a changé et la note.](docs/calque.png)

C'est une vraie application, en Rust avec GPUI, dans un seul fichier. Elle n'a ni compte ni serveur, et ne demande pas internet.

## S'en servir

**1. Installe Calque** avec `Installer-Calque-<version>.exe`, dans le dossier que tu veux. C'est le fichier « Installeur » du [dernier passage](https://github.com/kevinbarfleur/calque/actions/workflows/windows.yml). Windows ne le connaît pas et prévient : « Informations complémentaires », puis « Exécuter quand même », si tu fais confiance à la personne qui te l'a donné.

**2. Colle ce message à ton agent**, là où tu lui parles de ton projet. Claude Code, Codex, Cursor, Copilot, Gemini ou un autre : il suffit qu'il travaille sur le même ordinateur. Une fois par projet.

```text
Dans ce projet, on va se servir de Calque. C'est une application Windows, installée sur cet
ordinateur : tu y déposes ce que tu fais, je l'essaie, et j'y laisse mes notes.

1. Trouve-la. Son chemin est écrit dans %LOCALAPPDATA%\Calque\programme.txt. S'il n'y est pas,
   cherche Calque.exe sur l'ordinateur.
2. À la racine du projet, lance-la avec « --skill . ». Elle n'ouvre aucune fenêtre : elle range
   son mode d'emploi dans .agents\skills\calque, et aussi dans .claude\skills\calque.
3. Lis le SKILL.md qu'elle vient d'y mettre, et fais ce qu'il demande pour un nouveau projet.
```

**3. Ouvre Calque.** L'agent lit ton jeu et t'y dépose une page, `CALQUE.md` : ce qui se juge dans ce jeu-là, et comment te le montrer. Corrige-la si elle se trompe. Tout le reste est dans l'application, en bas de la liste : « Mode d'emploi ».

## Comment il s'adapte à un jeu

L'application ne sait rien d'aucun jeu : elle montre des dossiers. Ce qui change d'un jeu à l'autre tient dans `CALQUE.md`, à la racine du projet. L'agent l'écrit une fois et la relit avant chaque livraison ; la personne la corrige à la main. Un exemple : [essais/combat/CALQUE.md](essais/combat/CALQUE.md).

Le reste, l'agent le trouve dans [la skill](skill/SKILL.md), qui est dans `Calque.exe` : `--skill` la pose dans un projet, à l'endroit où les agents cherchent leurs modes d'emploi. Elle dit comment livrer, quelle vue choisir, comment lire les notes et comment garder la liste rangée. Chaque agent y dit ce que sa livraison remplace, et celui qui coordonne les autres passe la liste en revue avec `--revue`. [Toutes les commandes](skill/SKILL.md#les-commandes) y sont ; aucune ne passe devant les fenêtres de la personne, et `--aide` les donne aussi.

## Où est quoi

| Dossier | Ce qu'il contient |
|---|---|
| `native/crates/calque/` | L'application. Commencer par `src/main.rs`, puis `src/fenetre.rs`. |
| `native/crates/live/` | Un programme Godot qui tourne dans la fenêtre. |
| `native/crates/ui/` | Les boutons, les listes, les couleurs et les polices, repris de Hideout. En anglais, comme là-bas. |
| `native/shaders/` | Les programmes graphiques déjà compilés, pour fabriquer Calque sans Windows. |
| `native/webview2/` | De quoi joindre le moteur de pages de Windows, pour montrer une page, un film ou une musique dans la fenêtre. |
| `skill/` | Le mode d'emploi pour les agents, le même pour tous les jeux : `SKILL.md`, le format des dépôts (`depot.md`), un jeu dans la fenêtre (`jeu.md`), un document à lire et à trancher (`document.md`), et comment écrire la fiche d'un projet (`fiche.md`). |
| `skill/document/` | [Le style des documents](#le-style-des-documents) : la feuille, les gestes, les lettres, et une page à copier. |
| `godot/calque.gd` | À ajouter à un jeu, en 2D ou en 3D : la carte montre où est le joueur, peut l'emmener ailleurs, et une note dit où en était la partie. |
| `installeur/` | L'installeur, et le programme qui dessine ses images. |
| `outils/deposer.py` | Vérifie et range ce qu'un fil de The Last Guest livre. |
| `outils/regarder.cjs` | Ouvre les pages d'un dépôt comme Calque les montre, et dit ce qui n'irait pas. |
| `outils/ecouter.py` | Écoute un niveau sans image ni haut-parleur, et dit ce qu'on y entend. |
| `outils/licences.py` | Écrit `LICENCES.txt`, les licences de ce que `Calque.exe` contient. |
| `branding/` | L'icône, et ce qui a mené à elle. |
| `essais/` | Ce qui tourne sur la machine de GitHub. `windows.ps1` essaie chaque vue, avec une petite bibliothèque de livrables et un niveau minuscule (`niveau/`). `auto-battler.ps1` suit une autre personne, de l'installation à la première note, avec un jeu en 2D (`combat/`) et sa livraison (`livraison/`). `installeur.ps1` installe, met à jour et enlève. `wine/` ouvre Calque sous Linux. |
| `docs/DEPOSER.md` | Ce qui est propre à The Last Guest : comment un de ses fils dépose un livrable, et où il lit les notes. |
| `docs/LISEZ-MOI.txt` | Posé à côté de `Calque.exe` par l'installeur. |
| `livrables/` | Les livrables de The Last Guest, sur le seul ordinateur où on les essaie. Jamais dans Git. |

## Fabriquer

Pousser ne lance rien : les minutes gratuites de GitHub sont comptées. Pour une version à installer, ouvrir [« Windows »](https://github.com/kevinbarfleur/calque/actions/workflows/windows.yml), puis « Run workflow ». Ce passage fabrique `Calque.exe` et son installeur, les essaie sur un vrai Windows, et garde les deux, avec une image de chaque étape, dans ses fichiers. Changer la skill refabrique le programme, puisqu'il la contient.

Tous les jours, on fabrique et on essaie sous Linux, sans rien dépenser.

Depuis Linux, avec `gcc-mingw-w64-x86-64` et la cible `x86_64-pc-windows-gnu` :

```
cd native
GPUI_SHADERS_DIR=$PWD/shaders cargo build --release -p calque --target x86_64-pc-windows-gnu
```

Sur l'ordinateur où les agents travaillent, passer par `native/build.ps1` : il limite la place que prend la compilation, parce que d'autres y travaillent en même temps.

Les essais du code : `cargo test -p calque -p live`, sous Linux ou Windows.

L'installeur est fait avec Inno Setup, gratuit pour un usage non commercial et déjà là sur la machine de GitHub : `ISCC.exe /DProgramme=<dossier de Calque.exe> /O<sortie> installeur\calque.iss`.

## Le style des documents

Un audit, une recherche, une proposition ou un formulaire se lisent tous pareil, quel que soit l'agent qui les écrit : la grande image et le résultat, où ça en est, la question à trancher, le travail, le détail replié. Les scènes du jeu gardent leur propre air. `skill/document.md` dit quoi mettre où ; `skill/document/` contient de quoi le faire.

- **Il voyage avec chaque dépôt**, dans un dossier `calque/` à côté de la page. `Calque.exe --deposer` et `outils/deposer.py` l'y ajoutent, et la page s'ouvre donc aussi dans un navigateur.
- **Il se corrige à un seul endroit.** Avant de montrer une page, Calque y remet sa propre version (`document.rs`) : tous les documents déjà livrés suivent. Une page faite avec un style plus récent que celui de Calque garde le sien : c'est le numéro de la première ligne de `document.css` qui le dit, et il augmente dès qu'un fichier du dossier change. Un essai le vérifie.
- **La page suit le clair ou le sombre de Calque.** Ce qu'on y répond s'enregistre dans la note, à droite, mot pour mot : c'est `reponses`, dans `retour.json`. Dans un navigateur, un bouton copie les réponses.

## Ce qu'on peut demander au lancement

`Calque.exe --livrables <dossier> --sujet <nom du dossier> --vue <genre> --jouer --muet`

Sans rien, Calque ouvre le dossier `livrables` qui est à côté de lui, sinon `Calque\livrables` dans le dossier de la personne, et le dernier sujet regardé. Ses réglages et son journal sont dans `%LOCALAPPDATA%\Calque`, avec `programme.txt`, qui dit aux agents où il se trouve.

Une seule fenêtre à la fois : lancer Calque une seconde fois ramène celle qui est ouverte.

## Donner une nouvelle version

- **Avec l'installeur**, par-dessus l'ancienne : il ferme Calque s'il est ouvert, et ne touche ni aux livrables, ni aux notes, ni aux réglages.
- **Sur l'ordinateur où est ce dépôt**, il suffit de poser `Calque.exe` à côté de `livrables`. Le Calque installé la voit en quelques secondes et montre un bouton « Nouvelle version », en bas de la liste. Un clic la met à sa place et la rouvre. Si Windows refuse de la lancer, l'ancienne reprend sa place ; `Calque-avant.exe`, à côté, est l'ancienne tant que la nouvelle ne s'est pas ouverte.

Dans chaque projet, dire ensuite à son agent : « Remets la skill de Calque à jour. »

## L'ancien Calque

L'atelier d'avant (plans en couches, télécommande, serveur Python) est dans l'historique : `git show a121f9a`. Rien ici n'en dépend plus.
