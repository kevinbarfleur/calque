# Travailler sur Calque

L'application Windows où Kévin essaie ce que les fils livrent, et leur laisse ses notes. Commencer par [README.md](README.md). Tout s'écrit en français simple, les commentaires du code aussi ; seuls `native/crates/ui` et `native/crates/live`, venus de Hideout, restent en anglais.

## Ce que Kévin en veut, dans ses mots (24 décembre 2026)

- « que tous les threads, tous les agents puissent utiliser les outils exposés par un Calc pour que tous les livrables soient au même endroit et que moi, à chaque fois qu'il y a un livrable, je peux aller voir dans Calc, tester directement dans Calc, voir comment ça se passe, éventuellement faire mes retours dans Calc. »
- « Je veux une vraie application standalone avec la stack technique qu'on a actuellement. » Donc Rust et GPUI, dans un seul fichier, jamais une page web.
- « j'aimerais bien pouvoir, du coup, switch toggle pour voir les spécifications, les dessins, les schémas qui ont été faits » : passer du niveau à sa carte est le cœur de l'application.
- L'ancien Calque était « probablement trop complexe, même si toutes les features semblent intéressantes ». Avant d'ajouter une chose, se demander si le dépôt d'un fichier ne suffit pas.
- Sur la version 0.3 : « C'est maintenant ça notre nouvelle application calque et on va itérer dessus petit à petit et l'améliorer. »
- Pour un ami dont le jeu Godot est un auto-battler en 2D (25 décembre) : « il faut que l'outil puisse s'adapter, il faut que les agents puissent comprendre comment l'outil fonctionne avec un système de skills et s'adapter à comment rendre les informations » ; « c'est par rapport aux instructions et au contexte du projet que l'agent sait comment rendre les informations et les rendus. »
- Un même style pour tous les documents (26 décembre) : « l'agent qui travaille n'a pas de questions à se demander, n'a pas de questions à se poser sur comment est-ce qu'il va mettre en forme le document pour me le présenter. Il va simplement utiliser le design system qui est proposé par Calc, qui est cohérent avec le style de Calc, pour me permettre de facilement voir et comprendre. » Le jeu, lui, garde son style : « tout ce qui est scène de jeu et éléments artistiques, c'est normal ».
- Ce style doit être beau : « il a le droit quand même de faire pas mal d'illustrations » ; « un système de hero section avec une image » ; « J'aime quand mes applications sont magnifiques. »
- Des notes, plus d'envoi (26 décembre) : « Je pense pas que ça devrait envoyer quoi que ce soit. Je pense juste que ça devrait laisser la note […] associée simplement à cette vue. Et ensuite, on n'a qu'à aller voir manuellement notre agent et dire qu'on a fait les reviews ». C'est ce qui « rend le truc compatible vraiment avec n'importe quel type d'agent ».
- Un mode d'emploi « inclus dans le logiciel, une documentation sur la manière dont le logiciel est conçu et les commandes qui lui sont fournies » ; un installeur ; et un message à coller à n'importe quel agent, « marqué dans le GitHub » aussi : « ça peut être installé n'importe où, donc l'application se débrouillera ».
- Des dossiers dans la liste, « pour une belle organisation bien simple » : « l'utilisateur pourra le faire lui s'il veut, mais l'agent pourra le faire lui » ; « il faut qu'il y ait une CLI pour contrôler la sidebar » ; Calque « gère les icônes lui-même des dossiers pour que ce soit cohérent » ; l'agent « a la responsabilité de garder l'espace de travail cohérent et bien rangé ».
- Avec tout ça, « on sera bon pour la 1.0 ». Ensuite, « à part peut-être des fixes de bugs, je sais pas ce qu'on pourra rajouter avant que je lui envoie pour qu'il teste de son côté » : corriger d'abord, ajouter seulement ce qu'il demande.
- L'accueil (27 décembre) : « il faudrait un home un peu tout en haut », avec « les éléments qui sont à regarder » et « éventuellement certains KPIs ». Et tout seul : « dès qu'un agent a quelque chose à montrer […] il devrait trigger automatiquement l'application. Pour qu'elle se mette automatiquement sur l'accueil et qu'elle sorte de là où l'utilisateur était avant » ; « la plupart du temps, son application sera minifiée […]. Comme ça, quand il la réouvre, il est sur l'accueil et il voit tout de suite ».
- Un livrable coché comme lu par erreur (28 décembre) : « J'aimerais pouvoir mettre quelque chose en non lu pour qu'il revienne […] dans la home screen ».
- Ses chiffres, en petits schémas, étaient « un peu ridicule » : « je pense qu'il y a un moyen plus artistique de faire ça ». D'où la pile de calques.
- Dans la liste, un dossier et ce qu'il contient se distinguent « au premier coup d'œil ». Le trait le long d'un dossier est « en gris assez fin et assez discret », pas en couleur, et le rond bleu est centré dessus.
- La liste redevient un mélange de choses à jour et de choses périmées (28 décembre). Qui la surveille : « il faut pas forcément que ce soit toi qui soit le responsable. Parce que du coup, ça veut dire que si quelqu'un d'autre utilise mon repo, ça va pas fonctionner de la même manière. […] il faut que ce soit un skills dans le repo. Et si quelqu'un d'autre utilise mon repo, il faut que son agent maître soit capable de vérifier les choses ».

## Sur son ordinateur

- Ne jamais ouvrir une fenêtre depuis un outil, ni celle de Calque, ni celle d'un niveau : elle passerait devant les siennes. On essaie sous Linux (`essais/wine/`), ou sur le Windows de GitHub.
- `essais/windows.ps1`, `essais/auto-battler.ps1` et `essais/installeur.ps1` prennent la souris et le clavier. Ils refusent de tourner ailleurs que chez GitHub.
- Ses icônes ouvrent le Calque installé dans `%LOCALAPPDATA%\Programs\Calque`. Une nouvelle version se pose à côté du dossier `livrables` : le Calque installé la propose, et se remplace lui-même.
- Kévin ne veut rien payer à GitHub (28 décembre). Aucun essai n'y part tout seul : ne jamais remettre `push`, `pull_request` ou `schedule` dans `.github/workflows/`. On essaie d'abord sous Linux. Pour une version à installer, lui demander de lancer « Windows » : les agents n'en ont pas le droit.
- Fabriquer passe par `native/build.ps1`, qui laisse de la place aux autres agents.

## Comment c'est monté

- `depot.rs` et `bibliotheque.rs` lisent les dossiers des fils ; `fenetre.rs` tient l'état ; `fenetre/` le dessine, un fichier par endroit de la fenêtre.
- Un niveau (`jeu.rs`, `crates/live`) et une page (`web.rs`) sont de vraies fenêtres de Windows, posées sur leur zone. Rien de ce que Calque dessine ne peut les couvrir : les commandes se rangent autour, jamais dessus.
- `lien.rs` parle avec `godot/calque.gd`, dans le niveau. Une ligne de JSON par message.
- `document.rs` met le style de `skill/document/` à côté d'une page qui le demande. La page dit ce qu'on y répond par messages (`web.rs`) ; `fenetre/reponses.rs` le garde dans la note, et le lui redit quand elle se rouvre.
- Une note par vue et par dépôt : `retours.rs` la lit et l'écrit, `fenetre/note.rs` la dessine. Elle est récrite au même endroit une demi-seconde après la dernière lettre. `note` est le mot de l'application ; sur le disque, le dossier s'appelle toujours `retours`, comme dans les livraisons d'avant.
- Les dossiers de la liste s'appellent `rayons` dans le code, parce que « dossier » y veut déjà dire un dossier du disque. `rayons.rs` tient `livrables/dossiers.json`, et lit dans les livraisons ce qu'elles remplacent (`remplace`) : rien n'est écrit, un dépôt copié à la main archive donc aussi. `commandes/revue.rs` relève ce qui a vieilli, pour l'agent maître. `signes.rs` donne l'icône et la couleur d'après le nom, `fenetre/rayons.rs` dessine et range à la souris.
- `fenetre/accueil.rs` dessine l'accueil, et décide quand y revenir : `vouloir_l_accueil` quand un livrable arrive, `revenir_seul` dès que personne ne se sert de Calque. `vignette.rs` choisit l'image de chaque livraison et la prépare à côté.
- Une commande qui livre ouvre Calque s'il est fermé, réduit dans la barre des tâches (`--reduit`, `systeme::place_reduite`), et rend la main tout de suite (`systeme::lancer_pour_un_agent`). Pas avec `--livrables` : les essais ne doivent rien ouvrir.
- `commandes.rs` répond aux agents sans ouvrir de fenêtre. La liste est dans `COMMANDES`, d'où viennent `--aide` et la page « Mode d'emploi » ; `cargo test` vérifie que la skill les nomme toutes, et que le README donne le même message que l'application. `outils/deposer.py` fait la même vérification pour les fils de The Last Guest, qui n'ont pas Calque sous la main.
- `installeur/calque.iss` écrit `%LOCALAPPDATA%\Calque\programme.txt`, et Calque le récrit à chaque ouverture : c'est par là qu'un agent le trouve. Le numéro `AppId` ne change jamais.
- Le format des dépôts est dans [skill/depot.md](skill/depot.md), et nulle part ailleurs. Un champ ajouté doit rester facultatif : les anciens dépôts se relisent toujours. `cargo test` relit chaque exemple de la skill.
- Un seul Calque pour tous. Rien de propre à un jeu dans l'application, dans `skill/` ni dans `docs/LISEZ-MOI.txt` : ni nom, ni lieu, ni règle. Ce qui est propre à The Last Guest va dans [docs/DEPOSER.md](docs/DEPOSER.md).

## Pièges

- Changer un fichier de `skill/document/` demande d'augmenter le numéro de `document.css`, sinon un Calque plus ancien remettrait son vieux style dans un document qui a besoin du nouveau. `cargo test` le rappelle. Les noms des pièces ne changent plus : des documents déjà livrés s'en servent.
- `essais/niveau/calque.gd` et `essais/combat/calque.gd` sont des copies de `godot/calque.gd` : changer les trois ensemble.
- `docs/DEPOSER.md`, `skill/`, `godot/calque.gd` et les outils des fils ont une copie dans le dossier partagé du projet, `/mnt/project-files/calque/`, que les fils lisent : la refaire quand on les change.
- `Calque.exe` lancé sans rien ouvre sa fenêtre et ne rend pas la main au terminal : un essai lui passe toujours une demande.
- Une fenêtre réduite dès sa première apparition reste noire en se rouvrant : Windows lui dit deux fois qu'elle est réduite, et GPUI y perd de quoi dessiner. `systeme::place_reduite` la montre d'abord sous l'écran.
- GPUI n'arrondit pas une image aux coins de son cadre : l'image a les siens (`arrondir`, dans l'accueil).
- Un grand plan montré en petit scintille et perd ses traits fins : passer par `images.rs`, qui prépare chaque image en plusieurs tailles.
- Le programme se fabrique sous Linux grâce aux programmes graphiques de `native/shaders`. Changer de version de `gpui-kit` oblige à les refaire sous Windows.
- Chaque bouton doit avoir un nom (`accessibility_label`, `aria_label`) : l'essai sur Windows les trouve par leur nom.
- `calque.iss` et les `.ps1` s'enregistrent en UTF-8 avec BOM, sinon leurs accents se cassent sous Windows.
