"""Build the owner's review document of the Levelsmith editor mockups in Hideout.

    python -X utf8 -B docs/mockups/views.py
    python -X utf8 -B docs/mockups/presentation.py [--force]

The document lives in the game repository, which Hideout knows as a project:
`advanced-roguelike-prototype/design/levelsmith-editeur.design`, images under `design/levelsmith-editeur/`.
Its text is French because the owner reads it; the mockups' interface copy stays English.

Once the owner has annotated the document, do not rebuild it: refresh the images in place (same file names) with
`views.py --publish`, and edit the text through Hideout (`hideout design apply`). Without --force this script
refuses to overwrite an existing document.
"""
import json
import shutil
import sys
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
GAME = Path.home() / "Documents" / "GitHub" / "advanced-roguelike-prototype"
DOC = GAME / "design" / "levelsmith-editeur.design"
ASSETS = "levelsmith-editeur"
OUT = GAME / "design" / ASSETS

BG, CARD, INK, SOFT, FAINT, LINE = "#131316", "#1B1B1E", "#EDEDEF", "#A8A8B0", "#8D8D96", "#2A2A2F"
WAIT, OK, BLUE, RED = "#E0B15F", "#6DBF8B", "#7FA9E6", "#E8776E"
FONT, MONO = "Geist", "Geist Mono"
NBSP = " "

nodes, frames = [], {}
count = [0]


def fr(t):
    for a, b in ((" :", NBSP + ":"), (" ?", NBSP + "?"), (" ;", NBSP + ";"), (" !", NBSP + "!"),
                 ("« ", "«" + NBSP), (" »", NBSP + "»"), (" %", NBSP + "%")):
        t = t.replace(a, b)
    return t


def nid(p):
    count[0] += 1
    return f"{p}-{count[0]}"


def frame(fid, name, x, y, w, h):
    frames[fid] = (x, y, w, h)
    nodes.append({"type": "frame", "parentId": None, "id": fid, "name": name, "x": x, "y": y, "width": w,
                  "height": h, "fill": BG, "clip": True})


def at(p, x, y):
    return frames[p][0] + x, frames[p][1] + y


def rect(p, x, y, w, h, fill, radius=0, name="Bloc", stroke=None, sw=1, opacity=1):
    ax, ay = at(p, x, y)
    n = {"type": "rectangle", "parentId": p, "id": nid(p), "name": name, "x": ax, "y": ay, "width": w, "height": h,
         "fill": fill, "radius": radius, "opacity": opacity}
    if stroke:
        n.update({"stroke": stroke, "strokeWidth": sw, "strokeEnabled": True})
    nodes.append(n)


def ellipse(p, cx, cy, r, fill, name="Repère"):
    ax, ay = at(p, cx - r, cy - r)
    nodes.append({"type": "ellipse", "parentId": p, "id": nid(p), "name": name, "x": ax, "y": ay, "width": 2 * r,
                  "height": 2 * r, "fill": fill})


def path(p, d, color, sw=2, name="Trait"):
    import re
    nums = [float(v) for v in re.findall(r"-?\d+(?:\.\d+)?", d)]
    xs, ys = nums[0::2], nums[1::2]
    pad = max(2, sw)
    x0, y0 = min(xs) - pad, min(ys) - pad
    w, h = max(xs) - x0 + pad, max(ys) - y0 + pad
    ax, ay = at(p, x0, y0)
    nodes.append({"type": "path", "parentId": p, "id": nid(p), "name": name, "x": ax, "y": ay, "width": w,
                  "height": h, "fill": color, "fillEnabled": False, "stroke": color, "strokeWidth": sw,
                  "strokeEnabled": True, "pathGeometry": d, "pathViewBox": [x0, y0, w, h]})


def arrow(p, x1, y1, x2, y2, color=SOFT):
    path(p, f"M {x1} {y1} L {x2} {y2}", color, 2, "Flèche")
    d = 1 if x2 > x1 else -1
    path(p, f"M {x2 - 9 * d} {y2 - 6} L {x2} {y2} L {x2 - 9 * d} {y2 + 6}", color, 2, "Pointe")


def text(p, x, y, w, h, t, size=18, color=INK, weight="400", font=FONT, target=None, name="Texte", align=None):
    ax, ay = at(p, x, y)
    n = {"type": "text", "parentId": p, "id": nid(p), "name": name, "text": fr(t), "x": ax, "y": ay, "width": w,
         "height": h, "fontSize": size, "fontFamily": font, "fontWeight": weight, "fill": color, "textWrap": True}
    if align:
        n["textAlign"] = align
    if target:
        n["interactions"] = [{"trigger": "click", "action": "navigate", "target": target}]
    nodes.append(n)


def image(p, x, y, w, h, asset, name):
    ax, ay = at(p, x, y)
    nodes.append({"type": "image", "parentId": p, "id": nid(p), "name": name, "x": ax, "y": ay, "width": w,
                  "height": h, "fill": CARD, "assetPath": f"{ASSETS}/{asset}",
                  "crop": {"fit": "contain", "x": .5, "y": .5, "zoom": 1}})


def link(p, x, y, label, target, w=None):
    w = w or round(len(label) * 8.6 + 32)
    rect(p, x, y, w, 36, CARD, 8, "Lien " + label, stroke=LINE)
    text(p, x + 16, y + 9, w - 20, 22, label, 15, INK, "500", target=target, name="Lien " + label)
    return w


def lines_for(t, w, size):
    return max(1, -(-int(len(t) * size * .53) // int(w)))


def section(p, x, y, w, title, items, size=15, color=INK):
    text(p, x, y, w, 24, title, 13, FAINT, "600", name="Rubrique " + title)
    y += 30
    for t in items:
        n = lines_for(t, w - 16, size)
        h = round(n * size * 1.42)
        ellipse(p, x + 4, y + size * .72, 2.5, SOFT)
        text(p, x + 16, y, w - 16, h, t, size, color)
        y += h + 9
    return y + 14


# ---------------------------------------------------------------- the pages of the views
VIEWS = [
    ("home", "Vue d'ensemble du projet",
     "Où en est chaque lieu, qui travaille, ce qui m'attend.",
     ["L'arbre du projet à gauche : zones, lieux assemblés, études, bibliothèque, avec leurs compteurs.",
      "Une carte par lieu : dernière image, archétype, dernier changement, état en un mot.",
      "À droite, les agents en cours, ce qui attend ton avis et la journée."],
     "Réelles : images, noms, compteurs, historique du jour. Mises en scène : l'état de chaque carte et ce que font "
     "les agents.",
     ["Les cartes suffisent-elles, ou veux-tu une vue en plan des zones ?",
      "Quels filtres comptent pour toi : archétype, état, zone ?"]),
    ("deliverables", "Livrables : le dernier travail des agents",
     "Voir ce qu'un agent vient de livrer, le lancer, et donner ton verdict.",
     ["À gauche, les livrables du plus récent au plus ancien ; par défaut ceux qui attendent ton avis.",
      "Le livrable ouvert : ce qui a changé en deux phrases, l'avant et l'après à une station, toutes les stations "
      "en vignettes.",
      "« Play in Live » lance la scène livrée dans la fenêtre de Levelsmith ; « Open the place » ouvre le lieu, "
      "« Watch the walk » ses marches filmées.",
      "Ton verdict : Keep, Rework, Reject et une note pour Main. Le tiroir garde la trace de son travail, fichier "
      "par fichier.",
      "À droite, ce que contient le livrable et les vérifications que Main a faites."],
     "Réelles : les quatre remises du 17 décembre, leurs images, la scène du Creux des Verriers, ses six stations "
     "et la trace de ses fichiers de 8 h 49 à 11 h 51. Proposée : la forme du livrable ; aucun agent n'en écrit "
     "encore, et la checklist de réception n'y est pas reliée.",
     ["Un livrable par remise d'agent, ou un seul par lieu qui se met à jour ?",
      "Veux-tu une notification Windows quand un livrable arrive ?"]),
    ("board", "Board : la planche d'un lieu",
     "Regarder le dernier rendu et savoir s'il est à jour.",
     ["Le rendu prend toute la place ; vue, lumière et version se choisissent par-dessus.",
      "Un fait signale que la scène a 3 changements d'avance sur le rendu (vrai le 17 décembre), avec « Render now ».",
      "L'entité choisie dans l'Outliner est encadrée dans l'image.",
      "La zone de saisie de Hideout pour demander un changement à Main, avec @entité."],
     "Réelles : run 13, les 22 entités, c5, l'activité. L'encadré du noyer est placé à la main ; il demandera que le "
     "rendu écrive la position de chaque entité.",
     ["Le tiroir du bas ouvert par défaut, ou replié ?",
      "Modifier une valeur dans l'inspecteur crée un changement nommé : oui ou non ?"]),
    ("changes", "Changes : comparer avant et après",
     "Comprendre ce qu'un changement a fait, et le défaire.",
     ["c6 ouvert : ses trois opérations, valeurs avant en rouge, après en vert.",
      "Le Board compare le run d'avant et celui d'après, même vue et même lumière, avec un curseur à glisser.",
      "Les trois entités touchées sont marquées dans l'Outliner."],
     "Réelles : c6 et ses trois opérations, les deux runs du 16 décembre à 22 h 06 et 22 h 07.",
     ["Comparer côte à côte, ou en glissant un rideau sur une seule image ?"]),
    ("map", "Map : le plan du lieu",
     "Voir où est chaque chose, d'où regardent les vues et où passent les trouées.",
     ["Le plan dessiné depuis les données de la scène : sol en bandes, butte, chemin, haies et leurs trouées, "
      "bâtiments, arbres, mare.",
      "Les quatre vues avec leur champ de 62° ; La ferme est choisie, l'inspecteur donne son œil et sa cible.",
      "La trouée ajoutée par c6 est signalée."],
     "Réelles : positions, haies, trouées et vues de la scène V06.",
     ["Déplacer une vue ou une entité à la souris sur le plan (chaque geste devient un changement nommé) ?"]),
    ("live", "Live : jouer la scène dans Levelsmith",
     "Lancer un lieu du jeu dans l'éditeur et y marcher comme le joueur.",
     ["Godot tourne dans la fenêtre de Levelsmith, à la taille exacte de la vue ; « Eject » le rend à une fenêtre "
      "à part.",
      "Rien n'est dessiné sur le jeu : sa fenêtre passe au-dessus de celle de l'éditeur. Les commandes sont dans "
      "la bande du haut, l'aide dans celle du bas.",
      "Le plan du joueur est passé de l'image à l'inspecteur.",
      "En bas, les trois marches filmées du moulin, avec leur bande d'images et un curseur."],
     "Réelle : l'image du jeu vient de l'essai du 17 décembre, le moulin lancé avec --wid dans une fenêtre hôte, "
     "capturé à 1 926 × 1 144. Fenêtre trouvée en 0,3 s, première image en 4 à 6 s, elle suit l'hôte au pixel, "
     "se cache et revient, se ferme en moins d'une seconde. Pas encore essayés : le clavier et la souris.",
     ["Essaie « Essayer Live.cmd » : le jeu répond-il au clavier et à la souris, et rend-il la main ?",
      "Board, Live et Map dans la même zone centrale, ou Live à part ?"]),
    ("style", "Style : la chaîne des styles",
     "Voir d'où vient le rendu d'un lieu et comparer deux styles.",
     ["La chaîne jeu → doux → doux_sols → doux_pre → doux_fleurs, chacun avec son titre.",
      "Le style choisi montre ses réglages et sa raison, c'est-à-dire ta phrase qui l'a fait naître.",
      "Le Board compare le style du jeu et le style doux sur la même vue."],
     "Réelles : les cinq styles, les réglages de doux, ta phrase du 17 décembre, les runs 20261216-233510 et 13.",
     ["Régler un style au curseur et voir le résultat dans le Board : utile, ou réservé aux agents ?"]),
    ("cost", "Cost : ce que coûte le lieu",
     "Savoir ce qui ralentit le lieu, en une phrase.",
     ["La phrase d'abord : l'herbe fait 60 % du temps GPU à Du moulin.",
      "Puis chaque famille de shader aux deux stations, avec le nombre d'instances.",
      "À droite, le budget : 16,7 ms pour 60 images par seconde."],
     "Réelles : la mesure profil-actuel.json du lieu Moulin de la Basse-Vive.",
     ["Afficher le coût en permanence dans la barre d'état ?"]),
    ("agent", "Main au travail",
     "Demander un changement et suivre Main pendant qu'il le fait.",
     ["Ta demande, puis chaque étape de Main : lecture, changement c12, critiques, rendu en cours.",
      "Le changement apparaît avec son Diff et son Revert dès qu'il est fait.",
      "« Following Main » : l'éditeur ouvre ce que Main touche ; un clic de ta part arrête le suivi."],
     "Scénario : c12 et le run 14 n'existent pas. Le reste de l'écran est réel.",
     ["La conversation dans le tiroir du bas, ou dans un panneau à droite ?"]),
    ("review", "Review : paires à l'aveugle et verdicts",
     "Donner ton avis vite, sans savoir quel style tu regardes.",
     ["Deux images de la même vue, côtés tirés au hasard ; trois touches pour répondre.",
      "À droite, le verdict sur un run entier ou sur une vue : Keep, Rework, Reject et une note.",
      "En bas, la file des quatre paires et, plus tard, l'historique de tes verdicts."],
     "Réelles : les images des runs 13 (doux) et 20261216-233510 (jeu). Aucune paire n'a encore été jugée.",
     ["Les paires à l'aveugle te servent-elles, ou préfères-tu juger directement ?"]),
]


def main():
    if DOC.exists() and "--force" not in sys.argv:
        sys.exit(f"{DOC} exists: refresh its images with views.py and edit it in Hideout, or pass --force.")
    # empty the folder without removing it: Hideout keeps a handle on it while the document is open
    OUT.mkdir(parents=True, exist_ok=True)
    for old in OUT.iterdir():
        shutil.rmtree(old) if old.is_dir() else old.unlink()
    for name, *_ in VIEWS:
        shutil.copy(HERE / "views" / f"{name}.png", OUT / f"{name}.png")

    # ------------------------------------------------------------ 0 · the schema
    W, Hh = 2040, 1320
    frame("p-schema", "0 · Schéma de l'éditeur", 0, 0, W, Hh)
    p = "p-schema"
    text(p, 60, 44, 1900, 52, "Levelsmith, un éditeur de lieux", 40, INK, "600", name="Titre")
    text(p, 60, 104, 1900, 56,
         "Tour 2, 17 décembre 2026. Le lieu au centre, le projet à gauche, ses entités à droite, le travail des "
         "agents en bas, les faits tout en bas. Chaque zone du schéma mène à sa maquette.", 19, SOFT, name="Résumé")
    # the window, at 0.75 of 1600 x 1000
    X, Y, s = 60, 190, .75

    def area(x, y, w, h, fill, label, sub, target, num):
        rect(p, X + x * s, Y + y * s, w * s, h * s, fill, 6, "Zone " + label, stroke=LINE)
        thin = h * s < 40
        text(p, X + x * s + 14, Y + y * s + (h * s - 18) / 2 if thin else Y + y * s + 12, w * s - 28, 20 if thin else 24,
             f"{num}  {label}", 13 if thin else 17, INK, "600", target=target, name="Zone " + label)
        text(p, X + x * s + 14, Y + y * s + 40, w * s - 28, 60, sub, 13.5, SOFT, target=target)

    rect(p, X, Y, 1600 * s, 1000 * s, "#0E0E10", 10, "Fenêtre", stroke=LINE, sw=2)
    area(0, 0, 1600, 44, "#1A1A1E", "Barre d'outils", "", "p-board", "1")
    text(p, X + 600 * s, Y + 12, 560, 24, "Render · Walk · Stop · style · titre", 13.5, SOFT)
    area(0, 44, 268, 928, "#18181C", "Projet", "Livrables, zones, lieux, études, bibliothèque", "p-home", "2")
    area(268, 44, 964, 592, "#121A22", "Lieu", "Board · Live · Map, la saisie pour Main", "p-board", "3")
    area(1232, 44, 368, 470, "#18181C", "Outliner", "Entités par type, #id, auteur", "p-changes", "4")
    area(1232, 514, 368, 458, "#18181C", "Inspecteur", "Details · Style · Place", "p-style", "5")
    area(268, 636, 964, 336, "#16161A", "Tiroir", "Activity · Changes · Runs · Walks · Jobs · Verdicts · Cost · Log",
         "p-changes", "6")
    area(0, 972, 1600, 28, "#1A1A1E", "Faits", "", "p-board", "7")
    text(p, X + 600 * s, Y + 972 * s + 4, 600, 18, "service · Godot · rendu en retard · agents · suivre", 12.5, SOFT)
    # legend
    LX, LW = 1300, 680
    y = 190
    legend = [
        ("1  Barre d'outils", "Rendre, marcher, arrêter ; le style du lieu ouvert.", "p-board"),
        ("2  Projet", "Les livrables des agents, puis tout le projet : zones, lieux, études, bibliothèque.",
         "p-deliverables"),
        ("3  Lieu", "Le rendu, le jeu lancé dans Live, ou le plan ; demander à Main.", "p-live"),
        ("4  Outliner", "Les entités de la scène, qui les a changées, ce que disent les critiques.", "p-changes"),
        ("5  Inspecteur", "Les paramètres de l'entité, la chaîne des styles, la fiche du lieu.", "p-style"),
        ("6  Tiroir", "Le travail des agents, les changements, les runs, les marches, les verdicts, le coût.",
         "p-changes"),
        ("7  Faits", "Ce qui est vrai maintenant, jamais une promesse.", "p-board"),
    ]
    for title, sub, target in legend:
        text(p, LX, y, LW, 26, title, 18, INK, "600", target=target)
        text(p, LX, y + 30, LW, 24, sub, 15, SOFT, target=target)
        y += 70
    # the work loop
    y = 980
    text(p, 60, y, 1900, 30, "La boucle de travail", 22, INK, "600")
    steps = [("Demander", "à Main, avec @entité", "p-agent"), ("Changement nommé", "annulable, avec son Diff", "p-changes"),
             ("Critiques", "vue obstruée, encombrée", "p-changes"), ("Rendu", "vues × lumières", "p-board"),
             ("Comparer", "avant et après", "p-changes"), ("Verdict", "toi, à l'aveugle ou non", "p-review")]
    bx, bw, gap = 60, 270, 52
    for i, (t, sub, target) in enumerate(steps):
        x = bx + i * (bw + gap)
        rect(p, x, y + 46, bw, 84, CARD, 10, "Étape " + t, stroke=LINE)
        text(p, x + 18, y + 60, bw - 36, 26, t, 18, INK, "600", target=target)
        text(p, x + 18, y + 90, bw - 36, 24, sub, 14, SOFT, target=target)
        if i < len(steps) - 1:
            arrow(p, x + bw + 6, y + 88, x + bw + gap - 6, y + 88)
    text(p, 60, y + 150, 1900, 24, "Les maquettes, dans l'ordre :", 15, FAINT, "600")
    x, ly = 60, y + 180
    for i, (name, title, *_) in enumerate(VIEWS):
        label = f"{i + 1} · {title.split(' :')[0]}"
        if x + round(len(label) * 8.6 + 32) > W - 60:
            x, ly = 60, ly + 46
        x += link(p, x, ly, label, f"p-{name}") + 10

    # ------------------------------------------------------------ 1..n · one page per view
    for i, (name, title, question, shows, data, ask) in enumerate(VIEWS):
        fid = f"p-{name}"
        frame(fid, f"{i + 1} · {title}", (i % 3) * (W + 100), (i // 3 + 1) * (Hh + 100), W, 1240)
        text(fid, 60, 40, 1600, 48, f"{i + 1} · {title}", 34, INK, "600", name="Titre")
        text(fid, 60, 94, 1600, 30, question, 19, SOFT, name="Question")
        image(fid, 60, 150, 1600, 1000, f"{name}.png", "Maquette " + title)
        scenario = data.startswith("Scénario")
        text(fid, 60, 1160, 1600, 22,
             ("Maquette de conception, " + ("scénario mis en scène" if scenario else "données du jeu au 17 décembre 2026")
              + ". Ce n'est pas l'application. Zoome dans l'image : elle est en double résolution."), 14, FAINT,
             name="Légende")
        y = 150
        y = section(fid, 1700, y, 300, "CE QUE MONTRE LA VUE", shows)
        y = section(fid, 1700, y, 300, "DONNÉES", [data], color=WAIT if scenario else INK)
        y = section(fid, 1700, y, 300, "À DÉCIDER", ask)
        link(fid, 1700, 1100, "Retour au schéma", "p-schema", 300)
        if i < len(VIEWS) - 1:
            link(fid, 1700, 1150, "Vue suivante", f"p-{VIEWS[i + 1][0]}", 300)

    # ------------------------------------------------------------ decisions and log
    fid = "p-decisions"
    frame(fid, "Décisions et journal", 0, ((len(VIEWS) - 1) // 3 + 2) * (Hh + 100), W, 1240)
    text(fid, 60, 40, 1900, 48, "Décisions et journal des tours", 34, INK, "600", name="Titre")
    y = section(fid, 60, 120, 900, "DÉJÀ DÉCIDÉ PAR MAIN, À RENVERSER SI TU VEUX", [
        "Le système de design de Hideout tel quel : couleurs neutres, la couleur ne sert qu'aux états.",
        "Textes de l'interface en anglais, comme Hideout.",
        "Pas de poignées pour déplacer à la souris dans le rendu : tout passe par un changement nommé, pour que les "
        "critiques le voient et qu'il s'annule.",
        "Pas de barre de menus : la palette Ctrl+K la remplace.",
        "Live : rien par-dessus le jeu, les commandes l'entourent (la fenêtre de Godot passe devant celle de "
        "l'éditeur, comme dans l'éditeur Godot).",
        "Ce que lance un agent dans Live reste muet et sur le bureau privé ; ton Play a le son."], 16)
    section(fid, 60, y, 900, "QUESTIONS OUVERTES", [q for v in VIEWS for q in v[5]], 16)
    section(fid, 1060, 120, 900, "JOURNAL", [
        "Tour 1, 17 décembre 2026 : schéma et neuf vues, d'après l'étude de l'éditeur de Talos "
        "(levelsmith/docs/talos-study.md).",
        "Tour 2, 17 décembre 2026 : la vue Livrables, et Live refaite après l'essai réel de Godot dans une fenêtre "
        "hôte (levelsmith/spikes/live-embed). En attente de tes annotations."], 16)
    link(fid, 1060, 1160, "Retour au schéma", "p-schema", 300)

    doc = {"format": "design-document", "version": 2, "name": "Levelsmith, l'éditeur", "nodes": nodes,
           "system": {"tokens": [], "modeGroups": [], "modes": {}, "families": [], "references": [
               {"id": "r-levelsmith", "name": "Levelsmith, la méthode et ses outils", "role": "structure",
                "path": "experiences/levelsmith/README.md", "nodeId": "p-schema"}]}}
    DOC.write_text(json.dumps(doc, ensure_ascii=False, indent=2), "utf8")
    print(len(frames), "pages", len(nodes), "nodes ->", DOC)


if __name__ == "__main__":
    main()
