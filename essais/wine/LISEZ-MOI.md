# Ouvrir Calque sans Windows

Wine imite Windows sous Linux. De quoi voir une fenêtre en quelques secondes, avec de vrais livrables, sans toucher à l'ordinateur de Kévin ni attendre GitHub. L'essai qui fait foi reste `essais/windows.ps1`, sur un vrai Windows.

## Préparer, sur une machine jetable (Ubuntu 24.04)

- Wine **12** ou plus récent, le paquet `winehq-devel` de WineHQ. Wine 9, celui d'Ubuntu, s'arrête au démarrage ; Wine 11 ouvre les niveaux, mais pas Calque.
- `apt-get install xvfb openbox xdotool x11-utils imagemagick mesa-vulkan-drivers gcc-mingw-w64-x86-64`
- Un `Calque.exe` : fabriqué ici (voir [DEVELOPING](../../docs/DEVELOPING.md)), ou pris dans un passage de GitHub.

## Ouvrir

```
. essais/wine/gestes.sh
ouvrir native/target/x86_64-pc-windows-gnu/release/calque.exe <dossier des livrables> --sujet aubepine --vue carte
photo carte.png
clic 657 21
fermer
```

`gestes.sh` dit le reste. `manques.c` ajoute à Wine ce qui lui manque pour ouvrir Calque ; le programme essayé n'est pas changé.

## Ce que Wine ne montre pas

- Les pages web, les films et la musique : il n'a pas le moteur de pages de Windows.
- La fluidité : sans carte graphique, un niveau tourne à quelques images par seconde.
- Maj + Échap : Calque le reçoit, mais le clavier reste au niveau. Sur un vrai Windows, il revient.
- Un niveau peut s'arrêter d'un coup, sans rien écrire, juste après un changement de taille : une fois sur treize ici.
