# Déposer un livrable dans Calque

Pour les fils de The Last Guest. Calque est l'application où Kévin essaie ce que vous livrez et laisse ses notes. Un livrable est un dossier avec un fichier `depot.json`. Rien d'autre à installer, rien à compiler.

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
3. **Prévenir le fil Tools**, avec le chemin qu'il affiche. Tools l'envoie sur l'ordinateur de Kévin, quel que soit le nombre de fichiers. Dans les secondes qui suivent, Calque revient tout seul sur son accueil et l'y met en avant : vous n'avez rien à lancer.

Dans ta réponse à Kévin, une ligne suffit : « La nouvelle Aubépine est dans Calque. »

```json
{
  "sujet": "Aubépine",
  "chantier": "Un départ qui se lit",
  "dossier": "Lieux",
  "fil": "World",
  "date": "2026-12-24T22:10:00Z",
  "titre": "Le départ à l'auberge",
  "change": "Ce qui est nouveau, en une ou deux phrases. Dire aussi ce qui est seulement proposé, ou pas encore testé.",
  "a_regarder": ["La hauteur de la falaise, vue de la terrasse.", "Est-ce que le trajet se comprend sans aide ?"],
  "image": "face.jpg",
  "vues": [ { "vue": "dessins", "elements": [ { "titre": "La falaise, de face", "fichier": "face.jpg", "texte": "Le trait rouge est à 17 m." } ] } ]
}
```

Kévin lit le `change` du dernier dépôt, pas ceux d'avant. S'il n'a pas regardé tes versions précédentes, la nuit par exemple, dis aussi ce qu'elles apportaient.

**L'accueil.** Kévin l'a demandé le 27 décembre : son Calque est réduit la plupart du temps, et « quand il la réouvre, il est sur l'accueil et il voit tout de suite » ce qu'il y a à regarder. Ta livraison y apparaît avec une image, son `titre`, son `change` et le nombre de tes questions. Choisis l'image avec `image` : une belle vue, plus large que haute, qui dit de quoi il s'agit. Sans elle, Calque prend une image de tes vues ou de ta page.

**Où le trouver.** Quand tu l'invites à lire, essayer ou répondre, dis-lui que c'est dans Calque, avec le nom du livrable et son dossier : « « Les batailles » est dans Calque, dossier « Combat ». » Il ouvre Calque et le trouve. Pas de page Claude à la place : ce qu'il y répond n'arrive pas dans Calque. Attends que le dépôt soit copié sur son ordinateur pour le lui dire.

**La langue.** À partir de la 1.3, la fenêtre de Calque est en anglais. Tes livraisons, elles, restent en français, la langue dans laquelle il te parle : titres, textes, documents. Mets `lang="fr"` dans `<html>` : les mots que le style des documents ajoute lui-même suivent cette langue.

**La sorte.** Calque montre d'un petit signe si ta livraison est un jeu, une question, un document, un film, un son ou des images. Il le trouve tout seul, d'après tes vues : tu n'as rien à écrire. Dans un dossier, le plus récent est en haut.

## Les sujets

Un sujet est ce que Kévin choisit dans la liste : un lieu, un film, une musique, une interface. Plusieurs fils déposent dans le même sujet, sous le même nom (« Aubépine »). Calque réunit leurs vues derrière un bouton : World apporte la carte, les dessins et la fiche, Levels apporte le niveau.

**Ne redépose que ce qui a changé** : un nouveau niveau ne fait pas disparaître la carte. En revanche, une vue remplace toute la précédente de la même sorte : une nouvelle carte doit contenir tous ses étages.

## La liste, rangée

Kévin a demandé des dossiers le 26 décembre : la liste devenait « le bordel dès que les trucs s'ajoutent ». L'agent « a la responsabilité de garder l'espace de travail cohérent et bien rangé ». Nomme donc le dossier de ton sujet dans chaque dépôt, avec `dossier`. Prends un de ceux-ci, écrit pareil :

| `dossier` | Ce qu'on y range |
|---|---|
| `Jeu` | Le jeu entier : son exécutable, ce qui le présente |
| `Lieux` | Aubépine, les autres biomes, les scènes repères |
| `Personnages` | Les gens d'Aubépine, les compagnons, le laboratoire |
| `Créatures` | Le bestiaire, les ennemis et les boss. Un sujet par biome : « Les créatures du Port » |
| `Combat` | Les règles, la roue des talents, l'équilibrage |
| `Objets` | Les objets et leurs dessins |
| `Sons` | Les musiques, les bruits, les voix |
| `Interfaces` | Les écrans, le carnet, les bulles |
| `Cinématiques` | L'ouverture, les scènes, les films |
| `Outils` | Calque et ce qui l'entoure |

Le sujet s'y range en arrivant. S'il est déjà dans un dossier, il y reste : c'est peut-être Kévin qui l'y a mis. Il en manque un ? Demande à Tools.

**Dis quel but tu sers.** À partir de la 1.4, un nouveau sujet nomme son chantier, avec `chantier` : un but, et tous les sujets qui y mènent. Un nouvel essai pour le même but va dans le même chantier, qui tient sur une seule ligne de la liste, le plus récent devant. Sans lui, `deposer.py` refuse, et te donne les chantiers en cours, le plus ressemblant d'abord : reprends un de ces noms, ou écris-en un nouveau si le but est nouveau. Un sujet déjà déposé n'a rien à redire.

`deposer.py` connaît les chantiers par les dépôts, et par `/mnt/project-files/calque/chantiers.json`, à côté de `livrables`, où Tools recopie ce qui a été rangé dans Calque. Sans ce fichier, il se contente des dépôts.

**Ce que Kévin range à la souris ne bouge plus.** Ni un dépôt ni une commande ne le défait.

**Dis ce que tu remplaces.** Kévin, le 28 décembre : « On se retrouve avec […] un mélange de pages de présentations qui sont toujours d'actualité, mélangées avec des présentations qui sont plus d'actualité. » Quand ta livraison rend un autre sujet périmé, nomme-le dans `depot.json` : `"remplace": ["Le vieil essai"]`. Il part dans « Archives ». `deposer.py --verifier` te donne ce qu'il y a déjà dans le même dossier. Une nouvelle version du même sujet n'en a pas besoin. Rien ne s'efface, et une nouvelle livraison ressort un sujet des archives toute seule.

L'ensemble de la liste se passe en revue avec `--revue`, comme `skill/SKILL.md` l'explique à « L'agent maître ». Dans ce projet, c'est Tools qui la lance, puisque lui seul atteint l'ordinateur de Kévin. Il te demandera peut-être si ton sujet est encore vrai.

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
- Kévin répond dans la page, d'un clic. Sa réponse s'enregistre dans sa note, mot pour mot.
- Il veut des images : « on a le droit de faire quelque chose de joli ». Elles viennent du travail : les dessins, les écrans, les êtres, les lieux photographiés dans le moteur (`banc/lieu.tscn`, dans `niveaux/` de the-last-guest). Jamais d'image générée.
- Cite ses mots sans les signer : il n'aime pas voir son nom mis en avant.
- Une scène du jeu, un écran, un essai à jouer gardent la direction artistique qu'il t'a donnée.
- Les anciens documents passent eux aussi dans ce style : il l'a demandé, et Tools s'en occupe. Si tu en reprends un avant, refais-le dans ce style, et dis-le à Tools.

## Une page

Mets la page et tout ce qu'elle charge dans le dossier : elle s'ouvre dans la fenêtre, sans internet et sans connexion. Une page Claude se donne avec `"adresse": "https://…"` ; elle s'ouvre dans le navigateur de Kévin, parce que Calque n'est pas connecté à son compte.

Avant de la déposer, regarde-la comme Calque la montre :

```
node /mnt/project-files/calque/regarder.cjs <ton dossier>
```

Le programme l'ouvre aux deux largeurs, en clair et en sombre, dit ce qui manque, ce qui vient d'internet, les erreurs, ce qui dépasse et ce qui reste caché sur le côté, et range une image de chaque, plus la page entière. Il ne clique sur rien : essaie toi-même les boutons.

## Lire ses notes

Dans Calque, Kévin écrit une note à côté de ce qu'il regarde, avec des photos s'il veut, ou dit « C'est bon » (« All good » depuis la 1.3). Elle s'enregistre toute seule et reste accrochée à cette vue. **Rien ne vous est envoyé** : il vient vous dire de les lire, quand il a fini.

Elles sont sur son ordinateur, dans son dossier `Documents\GitHub\calque`, sous `livrables\<sujet>\retours\<date>\`. Prends-les avec `device_list_dir`, puis `device_stage_files`. Si ce dossier ne t'est pas encore ouvert, demande-le une fois avec `device_request_folder_access`, en lecture seule. Tu n'y arrives pas ? Demande-les à Tools.

- `retour.json` : la vue et le dépôt dont il parle, son texte (`texte`), ce qu'il a répondu dans ta page, chaque question avec sa réponse mot pour mot (`reponses`), ce qu'il a écrit sur un bloc de ta page, avec les premiers mots de ce bloc (`blocs`, depuis la 1.3), et `"avis": "bon"` s'il a dit que c'est bon. Chaque ligne garde l'endroit du niveau, le dessin ou le moment du film qu'il regardait en l'écrivant.
- Ses photos, à côté. Regarde-les avant de répondre.
- `niveau.txt` : ce que le niveau a écrit pendant sa visite, erreurs comprises.

Réponds par un nouveau dépôt du même sujet, dont le `change` commence par ce qu'il a demandé.

Quand il a dit « C'est bon », ne redépose pas le même travail.
