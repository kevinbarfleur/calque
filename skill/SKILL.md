---
name: calque
description: Montrer un travail dans Calque, l'application où la personne essaie ce que ses agents livrent et laisse ses notes. À lire dès qu'un travail se joue, se regarde, s'écoute ou se compare (combat, niveau, équilibrage, interface, dessin, animation, son, règle écrite), dès qu'il y a quelque chose à présenter ou à faire choisir (audit, recherche, résultats, proposition, formulaire), avant de reprendre un travail déjà montré, et quand la personne parle de Calque, d'un livrable, de ses notes ou de ses retours, demande à voir quelque chose ou à ranger la liste.
---

# Montrer un travail dans Calque

Calque est une application Windows, installée sur l'ordinateur de la personne avec qui tu travailles. Tu prépares un dossier, avec un fichier `depot.json` qui le décrit, et Calque le montre dans sa fenêtre : un jeu s'y joue, une page s'y ouvre, un dessin s'y regarde de près. La personne essaie, et laisse une note accrochée à ce qu'elle regarde, photos comprises. Quand elle te le dit, tu vas la lire.

## Pour un nouveau projet

Calque est le même pour tous les jeux. Ce qui est propre à celui-ci tient dans sa fiche, `CALQUE.md`, à la racine du projet : ce qui se juge ici, les noms des sujets et leurs dossiers, quelle vue montre quel travail, et comment la personne veut qu'on lui parle.

**Relis-la avant chaque livraison.** Là où elle contredit ce qui suit, c'est elle qui a raison.

Elle n'existe pas encore ? Commence par là, avant de livrer quoi que ce soit :

1. **Écris-la** en lisant le projet. [fiche.md](fiche.md) explique comment.
2. **Ajoute une ligne aux règles du projet**, dans le fichier que les agents lisent en arrivant (`AGENTS.md`, `CLAUDE.md`…), pour que les conversations suivantes le sachent aussi : « Ce qui se joue, se regarde, s'écoute ou se décide se montre dans Calque. Avant de livrer, lire `CALQUE.md` et la skill `calque`. »
3. **Dépose-la dans Calque.** C'est ta première livraison, et la preuve que tout marche entre vous deux.
4. **Dis-le en une phrase**, et continue ton travail.

## Les commandes

Calque écrit où il se trouve dans un petit fichier, toujours au même endroit. Avec Git Bash :

```bash
CALQUE="$(cat "$LOCALAPPDATA/Calque/programme.txt")"
"$CALQUE" --notes
```

Avec PowerShell :

```powershell
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$calque = Get-Content "$env:LOCALAPPDATA\Calque\programme.txt" -Encoding UTF8
& $calque --notes | Out-String
```

| Commande | Ce qu'elle fait |
|---|---|
| `--deposer <dossier>` | Vérifie le dossier, puis en range une copie. Calque revient tout seul sur son accueil et l'y montre. S'il était fermé, il s'ouvre, réduit dans la barre des tâches. |
| `--verifier <dossier>` | Dit ce qui manque à un dépôt, sans rien ranger. |
| `--notes [sujet ou fil]` | Donne les notes qui attendent une suite, et où sont leurs photos. |
| `--montrer <sujet>` | Amène Calque sur ce sujet, sans passer devant les autres fenêtres. `--vue dessins` choisit la vue, et `--element "La boutique"` l'image, le plan ou le chapitre. Sans sujet, dit ce qu'il peut montrer. |
| `--accueil` | Amène Calque sur son accueil, où la personne voit ce qui est nouveau et ce qui l'attend. Une livraison le fait déjà. |
| `--rangement` | Donne la liste de gauche telle que la personne la voit : ses dossiers, et ce qu'il y a dans chacun. |
| `--revue` | Aide à remettre la liste en ordre : ce qui ne s'ouvre plus, ce qui a vieilli, et ce que montre chaque sujet. |
| `--ranger <sujet> --dossier <nom>` | Met un ou plusieurs sujets dans un dossier de la liste. `Archives` les archive, `aucun` les en sort. |
| `--skill .` | Remet cette skill à jour, après une nouvelle version de Calque. `CALQUE.md` ne change pas. |

Aucune ne passe devant les fenêtres de la personne, ni ne lui prend le clavier. Un nom qui contient une espace se met entre guillemets. Si `programme.txt` manque, cherche `Calque.exe` sur l'ordinateur, ou demande à la personne de l'ouvrir une fois. Si tu travailles sur une autre machine que la sienne, tu ne peux ni déposer ni lire ses notes : dis-le.

## Livrer un travail

1. **Lis les notes** qui attendent. Elles passent avant une nouveauté.
2. **Choisis le sujet et la vue**, avec la fiche. Une livraison pose une ou deux questions, celles qui font avancer. Elle ne raconte pas ta journée.
3. **Prépare un dossier hors du projet**, dans le dossier temporaire par exemple : tes fichiers et `depot.json`. Le format est dans [depot.md](depot.md). Lis aussi [document.md](document.md) pour ce qui se lit dans une page : Calque en fournit le style. Et [jeu.md](jeu.md) pour un jeu qui se joue dans la fenêtre.
4. **Regarde-le comme elle le verra** : chaque image, la page à la largeur de Calque, en clair et en sombre, le jeu lancé sans fenêtre et ce qu'il écrit. Ce que tu n'as pas pu essayer, dis-le dans `change`.
5. **Dépose**, après un `--verifier`. La commande refuse un dossier incomplet et dit pourquoi. Lis aussi ses « À savoir » : ils disent ce que la personne a déjà à côté, et c'est le moment de nommer dans `remplace` ce que ton travail rend périmé. **Tu n'as rien d'autre à lancer** : Calque se met de lui-même sur l'accueil, et la personne y trouve ta livraison dès qu'elle rouvre la fenêtre.
6. **Préviens en une phrase** : quoi essayer, dans quel sujet, et ce que tu veux savoir. « Le combat des deux soigneurs est dans Calque, sujet « Les combats » : est-ce qu'il traîne ? »

**Dépose dès que tu as quelque chose à montrer**, sans attendre qu'on te le demande. L'accueil met ta livraison en avant avec son image, son `titre`, son `change` et le nombre de tes questions : ce sont eux qui donnent envie de l'ouvrir. Soigne-les, et choisis l'image avec `image` dans `depot.json`.

`--montrer` amène sur un sujet précis. Il sert quand la personne demande à voir quelque chose, pas après chaque livraison : l'accueil s'en charge, et montre aussi le reste. Si elle se sert de Calque à ce moment-là, il attend, ou le lui propose, au lieu de changer sous ses yeux.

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

## Lire les notes

La note de la personne s'enregistre pendant qu'elle écrit, et reste accrochée à la vue. Rien ne t'est envoyé : c'est elle qui te dit d'aller les lire, quand elle a fini. Ne surveille pas, n'attends pas : continue ton travail. Et lis-les aussi de toi-même avant de reprendre un sujet déjà montré.

`--notes` donne tout ce qui attend une suite ; `--notes "Les combats"`, les notes d'un sujet ; `--notes "Règles"`, celles laissées sur ce que ce fil a livré. Pour chacune :

- les réponses touchées dans ta page, chacune sous sa question et mot pour mot ;
- le texte, avec l'image, le moment du film ou l'endroit du jeu que la personne regardait en écrivant ;
- les chemins de ses photos. Ouvre-les : elles montrent souvent ce que le texte ne dit pas.

Réponds par un nouveau dépôt du même sujet, dont le `change` commence par ce qu'elle a demandé. La note cesse d'attendre quand une nouvelle version de sa vue est arrivée.

« C'est bon » veut dire fini : n'y reviens pas sans raison nouvelle.

Une note porte parfois sur ta façon de montrer : « trop de texte », « mets toujours l'ancien à côté ». Corrige alors `CALQUE.md` tout de suite, avec ses mots, pour que les prochaines livraisons en tiennent compte.

## Garder la liste rangée

La liste de gauche est le bureau de la personne. La tenir en ordre est votre travail, pas le sien : elle peut ranger à la souris, mais elle ne devrait jamais en avoir besoin.

### Chaque agent, quand il livre

- **Nomme le dossier**, avec `dossier` dans `depot.json` : `"dossier": "Combat"`. Le sujet s'y range en arrivant.
- **Reprends les dossiers qui existent.** Regarde `--rangement` avant d'en inventer un. Un par domaine du jeu, de trois à sept en tout, avec un nom court et courant : Combat, Créatures, Personnages, Lieux, Objets, Interfaces, Sons, Documents. Calque lui donne son icône et sa couleur d'après ce nom.
- **Reprends un sujet qui existe**, plutôt que d'en ouvrir un à côté. Un nouveau sujet est une nouvelle chose à suivre, pas une nouvelle étape.
- **Dis ce que tu remplaces**, avec `remplace` : `"remplace": ["Le vieil essai"]`. Ce sujet part dans « Archives ». Tu l'as peut-être oublié, ou un autre agent l'a livré : `--verifier` te donne ce qu'il y a déjà dans le même dossier.
- **Ce qui est déjà dans un dossier y reste**, sauf pour l'archiver ou si la personne le demande : c'est peut-être elle qui l'y a mis.

Rien ne s'efface jamais, et une nouvelle livraison ressort toute seule un sujet des archives.

### L'agent maître, de temps en temps

Chacun ne voit que son travail. Il faut quelqu'un qui voie l'ensemble : c'est l'agent qui coordonne les autres, celui à qui la personne parle d'habitude. Si tu travailles seul, c'est toi. La fiche du projet dit qui c'est.

Il passe la liste en revue quand une étape se termine, quand plusieurs livraisons sont arrivées depuis la dernière fois, quand le jeu change de forme, et quand la personne dit « range la liste » :

1. **Lance `--revue`.** Elle commence par ce qui cloche, puis donne chaque sujet avec ce qu'il montre, de quand, et par qui.
2. **Répare « À reprendre ».**
   - *Ne s'ouvre plus* : redépose une version qui s'ouvre, ou archive.
   - *Son programme a changé* : la fiche décrit une ancienne version. Redépose-la avec le bon `change`.
   - *Rien de nouveau à jouer* : le jeu ne sait sans doute plus s'ouvrir sur une situation. C'est à réparer dans le jeu, avant les documents suivants : [jeu.md](jeu.md).
   - *Une note attend* : fais-la suivre à l'agent qui a livré.
3. **Relis chaque sujet**, et demande-toi s'il est encore vrai, et s'il sert encore. Archive une piste abandonnée, une proposition déjà tranchée ou déjà faite, un document qu'un autre contredit, un sujet où tout est bon et où plus rien n'est prévu : `--ranger "Le vieil essai" --dossier Archives`. Si tu ne sais pas, demande à l'agent qui l'a livré, ou laisse.
4. **Compare avec le travail récent.** Ce qui a été fait et qui se joue, se regarde ou s'écoute, mais qui n'est pas dans Calque, se demande à son auteur.
5. **Dis en deux phrases** à la personne ce que tu as archivé et ce qui manque.

Il ne range pas à la place des autres : quand un agent oublie toujours la même chose, il corrige la fiche, ou les règles du projet.

## Ce qui ne change pas

- Ne touche pas au dossier des livrables à la main. Un dépôt et une note déjà rangés ne se modifient pas et ne s'effacent pas : une correction est un nouveau dépôt.
- Ne lance ni `Calque.exe` sans commande, ni le jeu, sur l'écran de la personne sans qu'elle l'ait demandé : une fenêtre qui surgit lui prend le clavier. Les commandes, elles, laissent Calque où il est. Godot se lance sans fenêtre et sans bruit avec `--headless`.
- Dis ce qui est validé, ce que tu proposes, et ce qui n'est pas encore essayé.
