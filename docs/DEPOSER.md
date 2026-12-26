# Déposer un livrable dans Calque

Pour les fils de The Last Guest. Calque est l'application où Kévin essaie ce que vous livrez et donne son avis. Un livrable est un dossier avec un fichier `depot.json`. Rien d'autre à installer, rien à compiler.

Ce guide dit ce qui est propre à ce projet. Le format, le même pour tous les jeux, est dans le dossier `skill`, à côté de ce guide dans `/mnt/project-files/calque/` ([dans le dépôt](../skill/SKILL.md)) :

- `skill/depot.md` : les champs de `depot.json`, et chaque sorte de vue, avec un exemple. **À lire avant un premier dépôt.**
- `skill/document.md` : le style des documents. **À lire avant d'écrire une page qui se lit**, un audit ou une proposition par exemple.
- `skill/jeu.md` : ce qu'il faut savoir d'un niveau qui se joue dans la fenêtre.
- `skill/SKILL.md`, « Choisir la vue » : quoi montrer pour qu'il puisse décider. Ses commandes ne sont pas pour vous : elles servent aux agents qui travaillent sur l'ordinateur de quelqu'un.

## En trois étapes

1. **Préparer un dossier** où tu veux : tes fichiers, et un `depot.json` qui les décrit.
2. **Le déposer :**
   ```
   python3 /mnt/project-files/calque/deposer.py <ton dossier>
   ```
   Le programme vérifie tout, puis range le dépôt dans `/mnt/project-files/calque/livrables/<sujet>/<date>-<fil>/`. S'il manque quelque chose, il le dit et ne dépose rien. Pour vérifier seulement : `--verifier <ton dossier>`.
3. **Prévenir le fil Tools**, avec le chemin qu'il affiche. Tools l'envoie sur l'ordinateur de Kévin, quel que soit le nombre de fichiers. Calque le montre dans les secondes qui suivent, sans redémarrer.

Dans ta réponse à Kévin, une ligne suffit : « La nouvelle Aubépine est dans Calque. »

```json
{
  "sujet": "Aubépine",
  "fil": "World",
  "date": "2026-12-24T22:10:00Z",
  "titre": "Le départ à l'auberge",
  "change": "Ce qui est nouveau, en une ou deux phrases. Dire aussi ce qui est seulement proposé, ou pas encore testé.",
  "a_regarder": ["La hauteur de la falaise, vue de la terrasse.", "Est-ce que le trajet se comprend sans aide ?"],
  "vues": [ { "vue": "dessins", "elements": [ { "titre": "La falaise, de face", "fichier": "face.jpg", "texte": "Le trait rouge est à 17 m." } ] } ]
}
```

Kévin lit le `change` du dernier dépôt, pas ceux d'avant. S'il n'a pas regardé tes versions précédentes, la nuit par exemple, dis aussi ce qu'elles apportaient.

## Les sujets

Un sujet est ce que Kévin choisit dans la liste : un lieu, un film, une musique, une interface. Plusieurs fils déposent dans le même sujet, sous le même nom (« Aubépine »). Calque réunit leurs vues derrière un bouton : World apporte la carte, les dessins et la fiche, Levels apporte le niveau.

**Ne redépose que ce qui a changé** : un nouveau niveau ne fait pas disparaître la carte. En revanche, une vue remplace toute la précédente de la même sorte : une nouvelle carte doit contenir tous ses étages.

## Un niveau

- Les niveaux sont exportés avec Godot 4.8, pour Windows.
- Pour un niveau, les `dessins` commencent par le parcours du joueur, avec la hauteur visible.
- Kévin veut passer du niveau à sa carte : ajoute `calque.gd` au projet, à côté de ce guide lui aussi (dans le dépôt : [`godot/`](../godot/calque.gd)). La carte montre alors où il est, et « Y aller » l'emmène au lieu choisi, tourné vers la chose qui s'y trouve.
- Les positions du niveau et de la carte doivent être dans les mêmes axes. Un niveau peut n'être qu'un morceau de la carte, du moment qu'il garde ces axes : « Y aller » vers un lieu pas encore bâti laisse le joueur où il est, et le niveau l'écrit à l'écran.

**Pour savoir si le son sort**, sans haut-parleur ni image :

```
python3 /mnt/project-files/calque/ecouter.py <ton dossier> --godot <Godot 4.8 pour Linux>
```

Le programme ouvre le niveau, l'enregistre au départ puis à chacun de ses points de vue, et donne pour chaque endroit la force du son et les fichiers qui jouent. Il prévient si un endroit est muet ou si le son sature. Il mesure : que ce soit beau reste à juger à l'oreille. Il ouvre les données du niveau avec le Godot de travail : il ne prouve pas que le programme exporté démarre.

## Un document

Un audit, une recherche, des résultats, une proposition, des choix à faire : **tous les documents ont le même style, celui de Calque**. Kévin l'a demandé le 26 décembre, pour ne plus réapprendre à lire d'un fil à l'autre, et il a choisi ce style sur une maquette. Tout est dans `skill/document.md` ; pars de `skill/document/modele.html`.

- La page appelle `calque/document.css` et `calque/document.js`, à côté d'elle. `regarder.cjs` et `deposer.py` ajoutent ce dossier `calque` pour toi, et Calque le tient à jour : n'y change rien.
- Kévin répond dans la page, d'un clic. Sa réponse part avec son avis, et tu la reçois mot pour mot.
- Il veut des images : « on a le droit de faire quelque chose de joli ». Elles viennent du travail : les dessins, les écrans, les êtres, les lieux photographiés dans le moteur (`banc/lieu.tscn`, dans `niveaux/` de the-last-guest). Jamais d'image générée.
- Cite ses mots sans les signer : il n'aime pas voir son nom mis en avant.
- Une scène du jeu, un écran, un essai à jouer gardent la direction artistique qu'il t'a donnée.
- Les documents déjà rendus restent comme ils sont. Refais-en un dans ce style quand tu le reprends.

## Une page

Mets la page et tout ce qu'elle charge dans le dossier : elle s'ouvre dans la fenêtre, sans internet et sans connexion. Une page Claude se donne avec `"adresse": "https://…"` ; elle s'ouvre dans le navigateur de Kévin, parce que Calque n'est pas connecté à son compte.

Avant de la déposer, regarde-la comme Calque la montre :

```
node /mnt/project-files/calque/regarder.cjs <ton dossier>
```

Le programme l'ouvre aux deux largeurs, en clair et en sombre, dit ce qui manque, ce qui vient d'internet, les erreurs, ce qui dépasse et ce qui reste caché sur le côté, et range une image de chaque, plus la page entière. Il ne clique sur rien : essaie toi-même les boutons.

## Lire les avis de Kévin

Kévin écrit son avis dans Calque, avec des photos s'il veut, puis l'envoie. Calque le range sur son ordinateur, dans `livrables/<sujet>/retours/<date>/retour.json`, et le copie : Kévin le colle dans ton fil.

S'il a répondu dans ta page, son message commence par là : chaque question, puis « → » et sa réponse, mot pour mot. Il finit par « Depuis Calque » : le sujet, la vue et le dépôt dont il parle. S'il jouait, il dit aussi où il était, vers où il regardait, et combien d'images par seconde le niveau montrait. Si la vue montrait plusieurs dessins ou plusieurs morceaux, il dit lequel. Puis viennent les fichiers : ses photos, chacune avec l'endroit du niveau, ou le moment du film, où elle a été prise, et `niveau.txt`, ce que le niveau a écrit pendant sa visite, erreurs comprises.

Regarde-les avant de répondre. Ils se lisent avec `device_stage_files` si le dossier `calque` de son ordinateur t'est ouvert ; sinon, demande-les au fil Tools.

Quand il a dit « C'est bon », ne redépose pas le même travail.
