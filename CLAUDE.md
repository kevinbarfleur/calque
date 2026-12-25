# Travailler sur Calque

L'application Windows où Kévin essaie ce que les fils livrent, et leur répond. Commencer par [README.md](README.md). Tout s'écrit en français simple, les commentaires du code aussi ; seuls `native/crates/ui` et `native/crates/live`, venus de Hideout, restent en anglais.

## Ce que Kévin en veut, dans ses mots (24 décembre 2026)

- « que tous les threads, tous les agents puissent utiliser les outils exposés par un Calc pour que tous les livrables soient au même endroit et que moi, à chaque fois qu'il y a un livrable, je peux aller voir dans Calc, tester directement dans Calc, voir comment ça se passe, éventuellement faire mes retours dans Calc. »
- « Je veux une vraie application standalone avec la stack technique qu'on a actuellement. » Donc Rust et GPUI, dans un seul fichier, jamais une page web.
- « j'aimerais bien pouvoir, du coup, switch toggle pour voir les spécifications, les dessins, les schémas qui ont été faits » : passer du niveau à sa carte est le cœur de l'application.
- L'ancien Calque était « probablement trop complexe, même si toutes les features semblent intéressantes ». Avant d'ajouter une chose, se demander si le dépôt d'un fichier ne suffit pas.
- Sur la version 0.3 : « C'est maintenant ça notre nouvelle application calque et on va itérer dessus petit à petit et l'améliorer. »

## Sur son ordinateur

- Ne jamais ouvrir une fenêtre depuis un outil, ni celle de Calque, ni celle d'un niveau : elle passerait devant les siennes. On essaie sous Linux (`essais/wine/`), ou sur le Windows de GitHub.
- `essais/windows.ps1` prend la souris et le clavier. Il refuse de tourner ailleurs que chez GitHub.
- Ses icônes ouvrent le Calque installé dans `%LOCALAPPDATA%\Programs\Calque`. Une nouvelle version se pose à côté du dossier `livrables` : le Calque installé la propose, et se remplace lui-même.
- Fabriquer passe par `native/build.ps1`, qui laisse de la place aux autres agents.

## Comment c'est monté

- `depot.rs` et `bibliotheque.rs` lisent les dossiers des fils ; `fenetre.rs` tient l'état ; `fenetre/` le dessine, un fichier par endroit de la fenêtre.
- Un niveau (`jeu.rs`, `crates/live`) et une page (`web.rs`) sont de vraies fenêtres de Windows, posées sur leur zone. Rien de ce que Calque dessine ne peut les couvrir : les commandes se rangent autour, jamais dessus.
- `lien.rs` parle avec `godot/calque.gd`, dans le niveau. Une ligne de JSON par message.
- Le format des dépôts est dans [docs/DEPOSER.md](docs/DEPOSER.md). Un champ ajouté doit rester facultatif : les anciens dépôts se relisent toujours.

## Pièges

- `essais/niveau/calque.gd` est une copie de `godot/calque.gd` : changer les deux ensemble.
- Un grand plan montré en petit scintille et perd ses traits fins : passer par `images.rs`, qui prépare chaque image en plusieurs tailles.
- Le programme se fabrique sous Linux grâce aux programmes graphiques de `native/shaders`. Changer de version de `gpui-kit` oblige à les refaire sous Windows.
- Chaque bouton doit avoir un nom (`accessibility_label`, `aria_label`) : l'essai sur Windows les trouve par leur nom.
