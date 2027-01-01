#!/usr/bin/env python3
"""Dépose un livrable pour Calque.

    python3 deposer.py <dossier>            vérifie le dossier et le range parmi les livrables
    python3 deposer.py --verifier <dossier> vérifie seulement
    python3 deposer.py --reste              prépare ce qui n'est pas encore sur l'ordinateur de
                                            Kévin, prêt à donner à device_commit_files
    python3 deposer.py --fait <dépôt>…      ces dépôts y sont

Le dossier contient un `depot.json` et ses fichiers. Le format est dans skill/depot.md, à côté de ce
programme ; comment s'en servir ici, dans DEPOSER.md.
"""

import concurrent.futures
import datetime
import json
import os
import pathlib
import posixpath
import re
import shutil
import sys
import tempfile
import unicodedata
import zipfile

LIVRABLES = pathlib.Path(os.environ.get("CALQUE_LIVRABLES", "/mnt/project-files/calque/livrables"))
# Les paquets prêts à partir, à côté des livrables.
ENVOIS = LIVRABLES.with_name("envois")
# Les chantiers rangés dans Calque, que les dépôts ne disent pas toujours. Facultatif :
# { "chantiers": [ { "nom": "…", "dossier": "…", "sujets": ["nom-du-dossier-du-sujet"] } ] }
CHANTIERS = LIVRABLES.with_name("chantiers.json")
SUR_LE_PC = "C:\\Users\\kbarf\\Documents\\GitHub\\calque\\livrables"
VUES = ("jouer", "carte", "dessins", "fiche", "page", "film", "musique", "programme")
IMAGES = (".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp")
SORTES = {
    "carte": IMAGES,
    "dessins": IMAGES,
    "fiche": (".md", ".txt"),
    "page": (".html", ".htm"),
    "film": (".mp4", ".webm"),
    "musique": (".mp3", ".ogg", ".wav", ".m4a", ".flac"),
}
# Déjà compressés : les compresser encore ne ferait que perdre du temps.
SERRES = (".jpg", ".jpeg", ".png", ".webp", ".gif", ".mp3", ".ogg", ".m4a", ".flac", ".mp4", ".webm", ".zip", ".woff2")
# Le chemin vers l'ordinateur de Kévin refuse les fichiers de plus de 25 Mo.
MORCEAU = 24_000_000
# Le dossier partagé des fils refuse un fichier de plus de 524 Mo : un gros programme s'y range en parts,
# « jeu.exe.part-001 », « jeu.exe.part-002 »… `emballer` les recolle : sur l'ordinateur de Kévin, il n'y a qu'un fichier.
PART = 400_000_000
PARTS = re.compile(r"(.+)\.part-(\d{3})")
# Ce qu'un seul envoi accepte.
FICHIERS_PAR_ENVOI, OCTETS_PAR_ENVOI = 50, 1_000_000_000
MARQUE = ".copie"
# Le style des documents, dans le dossier partagé des fils ou dans le dépôt de Calque.
ICI = pathlib.Path(__file__).absolute().parent
STYLE = next((d for d in (ICI / "skill/document", ICI.parent / "skill/document") if d.is_dir()), None)
# Ce qu'une page écrit pour le demander.
DEMANDE = re.compile(r"""["'=]((?:\.{1,2}/)*calque)/document\.css""")


# Un nom tient dans la liste jusque-là.
LONGUEUR = 40
# Combien de chantiers se proposent à la fois.
PROPOSES = 8
# Des mots qui ne disent rien du but.
MOTS_VIDES = {"les", "des", "une", "aux", "sur", "par", "pour", "dans", "avec", "qui", "que", "the", "and", "for", "with", "from", "into", "our"}


def cle(texte):
    """« Le Port des Barques » devient « le-port-des-barques »."""
    sans_accent = unicodedata.normalize("NFKD", texte.replace("œ", "oe").replace("æ", "ae"))
    sans_accent = "".join(c for c in sans_accent if not unicodedata.combining(c))
    return re.sub(r"[^a-z0-9]+", "-", sans_accent.lower()).strip("-")


def cle_du_nom(nom):
    """Deux noms qui ne diffèrent que par un accent, une majuscule ou un pluriel sont le même. Comme Calque."""
    mots_ = [mot[:-1] if len(mot) > 3 and mot[-1] in "sx" else mot for mot in cle(nom).split("-")]
    return "-".join(mots_) or nom.strip().lower()


def mots(nom):
    """Les mots d'un nom qui disent son but. Un numéro n'en dit rien : « Essai 11 » va avec les autres essais."""
    return {mot for mot in cle_du_nom(nom).split("-") if len(mot) > 2 and mot not in MOTS_VIDES and not mot.isdigit()}


def meme_mot(un, autre):
    court, long = sorted((un, autre), key=len)
    return un == autre or (len(court) > 4 and long.startswith(court))


def se_ressemblent(un, autre):
    """Deux noms de chantiers qui disent sans doute le même but : trois mots sur quatre en commun."""
    un, autre = mots(un), mots(autre)
    communs = sum(any(meme_mot(mot, la) for la in autre) for mot in un)
    return communs > 0 and 2 * communs >= 0.75 * (len(un) + len(autre))


def fichiers_de(dossier):
    return sorted(
        chemin.relative_to(dossier).as_posix()
        for chemin in dossier.rglob("*")
        if chemin.is_file() and not any(part.startswith(".") for part in chemin.relative_to(dossier).parts)
    )


def raccourcis_perdus(dossier):
    """Les raccourcis qui ne mènent pas à un fichier : ce qu'il y a derrière ne serait pas copié."""
    return sorted(
        chemin.relative_to(dossier).as_posix()
        for chemin in dossier.rglob("*")
        if chemin.is_symlink() and not chemin.is_file() and not any(part.startswith(".") for part in chemin.relative_to(dossier).parts)
    )


def dossier_du_style(dossier, page):
    """Où cette page cherche le style des documents, dans le dossier du dépôt. Rien si elle ne le demande pas."""
    demande = DEMANDE.search((dossier / page).read_text(encoding="utf-8", errors="replace"))
    ou = demande and posixpath.normpath(posixpath.join(posixpath.dirname(page), demande[1]))
    return None if not ou or ou.startswith("..") else ou


def pages(depot):
    """Les pages d'un dépôt."""
    elements = [e for vue in depot.get("vues") or [] if vue.get("vue") == "page" for e in vue.get("elements", [vue])]
    return [e["fichier"] for e in elements if e.get("fichier")]


def verifier(dossier):
    """Rend le dépôt, ce qui empêche de le déposer, et ce qui mérite un coup d'œil."""
    erreurs, remarques = [], []
    fichier = dossier / "depot.json"
    if not fichier.is_file():
        return None, [f"il manque {fichier}"], []
    try:
        depot = json.loads(fichier.read_text(encoding="utf-8-sig"))
    except ValueError as erreur:
        return None, [f"depot.json ne se lit pas : {erreur}"], []
    for champ in ("sujet", "fil"):
        if not str(depot.get(champ, "")).strip():
            erreurs.append(f"depot.json ne dit pas « {champ} »")
    for raccourci in raccourcis_perdus(dossier):
        erreurs.append(f"« {raccourci} » est un raccourci, et ce qu'il montre ne serait pas copié : mets le vrai dossier à la place")
    if depot.get("date"):
        try:
            lire_date(depot["date"])
        except ValueError:
            erreurs.append(f"la date « {depot['date']} » ne se lit pas : écrire 2026-12-24T22:10:00Z")
    if not depot.get("change"):
        remarques.append("« change » est vide : Kévin ne saura pas ce qui est nouveau")
    elif not erreurs and (avant := deja_deposes(depot, dossier)):
        remarques.append(f"« change » : tu as déjà déposé {', '.join(avant)} depuis un jour. Kévin ne lira que ce dépôt-ci : "
                         "s'il n'a pas regardé les autres, dis aussi ce qu'ils apportaient")
    if not depot.get("a_regarder"):
        remarques.append("« a_regarder » est vide : Kévin ne saura pas sur quoi te répondre")
    rayon = depot.get("dossier")
    if rayon is not None and not (isinstance(rayon, str) and 0 < len(rayon.strip()) <= 40):
        erreurs.append("« dossier » : le nom d'un dossier de la liste, 40 lettres au plus")
    elif rayon is None and not erreurs and not (LIVRABLES / cle(depot["sujet"])).is_dir():
        remarques.append("« dossier » manque : ce nouveau sujet arrivera en dehors des dossiers de la liste. "
                         "Ceux du projet sont dans DEPOSER.md")

    if not erreurs:
        comparer(depot, erreurs, remarques)

    presents = set(fichiers_de(dossier))
    cites = {"depot.json"}

    def citer(nom, ou, sortes=None):
        chemin = pathlib.PurePosixPath(nom)
        if "\\" in nom or chemin.is_absolute() or ".." in chemin.parts:
            erreurs.append(f"{ou} : « {nom} » doit être un chemin du dossier, avec des barres /")
        elif nom not in presents:
            erreurs.append(f"{ou} : il manque « {nom} »")
        elif sortes and chemin.suffix.lower() not in sortes:
            erreurs.append(f"{ou} : « {nom} » n'est pas dans un format que Calque montre ({', '.join(sortes)})")
        cites.add(nom)

    # L'image de la livraison sur l'accueil de Calque.
    if depot.get("image"):
        citer(str(depot["image"]), "image", IMAGES)
    elif not any(pathlib.PurePosixPath(nom).suffix.lower() in IMAGES for nom in presents):
        remarques.append("aucune image à montrer sur l'accueil de Calque : en ajouter une, et la nommer dans « image »")

    vues = depot.get("vues") or []
    if not vues:
        erreurs.append("aucune vue : il n'y aurait rien à montrer")
    for vue in vues:
        genre = vue.get("vue")
        if genre not in VUES:
            erreurs.append(f"la vue « {genre} » n'existe pas : {', '.join(VUES)}")
            continue
        elements = vue.get("elements", [vue])
        if not elements:
            erreurs.append(f"{genre} : la liste « elements » est vide")
        if genre == "page" and any(e.get("fichier") for e in elements):
            outil = pathlib.Path(__file__).absolute().with_name("regarder.cjs")
            remarques.append(f"page : si ce n'est pas fait, regarde-la comme Calque la montre, avec « node {outil} <dossier> »")
            libres = [e["fichier"] for e in elements if e.get("fichier") in presents and not dossier_du_style(dossier, e["fichier"])]
            if libres:
                remarques.append(f"page : « {' », « '.join(libres)} » n'a pas le style des documents. C'est normal pour une scène du jeu ; "
                                 f"pour un document, lis {(STYLE or ICI).parent / 'document.md'}")
        if genre == "jouer":
            outil = pathlib.Path(__file__).absolute().with_name("ecouter.py")
            remarques.append(f"jouer : si le niveau a du son, écoute-le sans haut-parleur, avec « python3 {outil} <dossier> »")
        for rang, element in enumerate(elements, 1):
            ou = f"{genre} {rang}" if len(elements) > 1 else genre
            if element.get("fichier"):
                citer(element["fichier"], ou, SORTES.get(genre))
            elif genre in ("carte", "dessins", "film", "musique"):
                erreurs.append(f"{ou} : il manque « fichier »")
            elif genre == "page" and not str(element.get("adresse", "")).startswith("https://"):
                erreurs.append(f"{ou} : il faut un « fichier », ou une « adresse » en https")
            elif genre == "fiche" and not element.get("texte"):
                erreurs.append(f"{ou} : il faut un « fichier » ou un « texte »")
            if element.get("affiche"):
                citer(element["affiche"], f"{ou}, affiche", IMAGES)
            if genre in ("jouer", "programme"):
                verifier_programme(element, ou, presents, cites, erreurs, remarques)
            if genre == "carte":
                verifier_plan(element, ou, erreurs, remarques)

    for nom in presents:
        parties = pathlib.PurePosixPath(nom).parts
        if re.search(r'[<>:"|?*\\]', nom) or any(p.endswith((".", " ")) for p in parties):
            erreurs.append(f"Windows refuse le nom « {nom} »")
        if len(nom) > 120:
            erreurs.append(f"le nom « {nom} » est trop long pour Windows")
    # Une page ou un niveau ont des fichiers que depot.json ne cite pas : c'est normal.
    if not any(v.get("vue") in ("page", "jouer", "programme") for v in vues):
        inutiles = sorted(presents - cites)
        if inutiles:
            remarques.append(f"{len(inutiles)} fichiers ne servent à aucune vue, dont « {inutiles[0]} »")
    return depot, erreurs, remarques


def comparer(depot, erreurs, remarques):
    """Ce que Kévin a déjà : ce que la livraison remplace, et ce qu'il y a dans le même dossier."""
    sujets = {}
    for ici in sorted(LIVRABLES.glob("*/")):
        depots = sorted((json.loads(f.read_text(encoding="utf-8")) for f in ici.glob("*/depot.json")), key=lambda d: d["date"])
        if depots:
            sujets[ici.name] = depots
    remplace = depot.get("remplace", [])
    remplace = [remplace] if isinstance(remplace, str) else remplace
    if not (isinstance(remplace, list) and all(isinstance(nom, str) for nom in remplace)):
        erreurs.append("« remplace » : une liste de noms de sujets")
        return
    ici = cle(depot["sujet"])
    verifier_le_chantier(depot, sujets, erreurs, remarques)
    for nom in remplace:
        if cle(nom) == ici:
            erreurs.append(f"« remplace » : « {nom} » est le sujet de cette livraison, elle remplace déjà ses vues")
        elif cle(nom) not in sujets:
            erreurs.append(f"« remplace » : « {nom} » n'est pas un sujet déjà déposé")

    ou = depot.get("dossier") or rayon(sujets.get(ici, []))
    partis = {cle(nom) for nom in remplace} | archives(sujets)
    voisins = [f"\n  - {d[-1]['sujet']} ({d[-1]['date'][:10]}) : {d[-1].get('titre', '')}" for c, d in sujets.items()
               if ou and c != ici and c not in partis and cle(rayon(d)) == cle(ou)]
    if voisins:
        remarques.append(f"dans « {ou} », Kévin a aussi ceci. Ce que ton travail rend périmé se nomme dans « remplace », "
                         f"et part dans les archives :{''.join(voisins)}")


def rayon(depots):
    """Le dossier de la liste que demandent les dépôts d'un sujet : le dernier à en nommer un."""
    return next((d["dossier"] for d in reversed(depots) if d.get("dossier")), "")


def archives(sujets):
    """Les sujets déjà dans les archives : ceux qu'une livraison plus récente remplace, ou qui le demandent."""
    partis = {c for c, depots in sujets.items() if cle_du_nom(depots[-1].get("dossier") or "") in ("archive", "archived")}
    for autres in sujets.values():
        for d in autres:
            vises = d.get("remplace", [])
            partis |= {c for c in map(cle, [vises] if isinstance(vises, str) else vises)
                       if c in sujets and sujets[c][-1]["date"] < d["date"]}
    return partis


def chantiers_en_cours(sujets, remarques):
    """Les chantiers qu'on voit d'ici, du plus récent au plus ancien. `chantiers.json` dit comment ils sont rangés
    dans Calque, et passe avant les dépôts. Un sujet qui n'a pas de chantier compte sous son nom."""
    ranges = []
    if CHANTIERS.is_file():
        try:
            ranges = json.loads(CHANTIERS.read_text(encoding="utf-8-sig"))["chantiers"]
            ranges = [{"nom": str(c["nom"]), "dossier": str(c.get("dossier") or ""), "sujets": list(map(str, c.get("sujets") or []))}
                      for c in ranges]
        except (ValueError, KeyError, TypeError, AttributeError) as erreur:
            ranges = []
            remarques.append(f"{CHANTIERS} ne se lit pas, dis-le à Tools : {erreur!r}")
    choisi = {sujet: c for c in ranges for sujet in c["sujets"]}
    partis = archives(sujets)
    en_cours = {}
    for c, depots in sorted(sujets.items(), key=lambda sujet: sujet[1][-1]["date"], reverse=True):
        if c in partis:
            continue
        donnes = [(d["date"], d["chantier"]) for d in depots if d.get("chantier")]
        nom = choisi[c]["nom"] if c in choisi else donnes[-1][1] if donnes else depots[-1]["sujet"]
        # Le premier à l'avoir écrit donne le nom : une livraison qui l'écrit autrement ne le change pas.
        quand, nom = ("", nom) if c in choisi else min((d for d in donnes if cle_du_nom(d[1]) == cle_du_nom(nom)), default=(depots[0]["date"], nom))
        dossier = choisi[c]["dossier"] if c in choisi else ""
        ici = en_cours.setdefault(cle_du_nom(nom), {"nom": nom, "quand": quand, "dossier": dossier or rayon(depots), "sujets": [], "fils": set()})
        if quand < ici["quand"]:
            ici["nom"], ici["quand"] = nom, quand
        ici["sujets"].append(depots[-1]["sujet"])
        ici["fils"] |= {cle_du_nom(d["fil"]) for d in depots}
    # Ceux dont les dépôts ne sont pas ici.
    for c in ranges:
        ici = en_cours.setdefault(cle_du_nom(c["nom"]), {**c, "sujets": [], "fils": set()})
        ici["sujets"] += [sujet for sujet in c["sujets"] if sujet not in sujets]
    return [c for c in en_cours.values() if c["sujets"]], set(choisi)


def verifier_le_chantier(depot, sujets, erreurs, remarques):
    """Un nouveau sujet dit quel but il sert. Déjà rangé, il n'a rien à redire. La même règle que `Calque.exe --verifier`."""
    chantier = depot.get("chantier")
    en_cours, ranges = chantiers_en_cours(sujets, remarques)
    if chantier is None or chantier == "":
        if cle(depot["sujet"]) not in set(sujets) | ranges:
            erreurs.append(lequel(depot, en_cours))
        return
    if not (isinstance(chantier, str) and 0 < len(chantier.strip()) <= LONGUEUR):
        erreurs.append(f"« chantier » : le nom d'un but, {LONGUEUR} lettres au plus")
        return
    ici = cle_du_nom(chantier)
    if ici in ("none", "aucun", "archive", "archived"):
        erreurs.append(f"« chantier » : « {chantier} » n'est pas un but")
    elif ici not in {cle_du_nom(c["nom"]) for c in en_cours}:
        sosie = next((c["nom"] for c in en_cours if se_ressemblent(chantier, c["nom"])), None)
        if sosie:
            remarques.append(f"« {chantier} » est un nouveau chantier, et ressemble beaucoup à « {sosie} ». Le même but ? Écris « {sosie} »")


def lequel(depot, en_cours):
    """Ce qu'on répond à un nouveau sujet sans chantier : ceux en cours, le plus ressemblant d'abord."""
    def points(chantier):
        def porteurs(mot):
            dedans = sum(any(meme_mot(mot, autre) for autre in mots(sujet)) for sujet in chantier["sujets"])
            return max(dedans, int(any(meme_mot(mot, autre) for autre in mots(chantier["nom"]))))
        # Un mot que portent plusieurs de ses sujets compte plus.
        communs = sum(min(porteurs(mot) + 1, 3) for mot in mots(depot["sujet"]) if porteurs(mot))
        meme_dossier = bool(depot.get("dossier")) and cle_du_nom(depot["dossier"]) == cle_du_nom(chantier["dossier"])
        return communs + 2 * meme_dossier + (cle_du_nom(depot["fil"]) in chantier["fils"])
    debut = f"« chantier » manque : « {depot['sujet']} » est un nouveau sujet, et un nouveau sujet dit quel but il sert."
    nouveau = f'"chantier": "<le but>", {LONGUEUR} lettres au plus'
    if not en_cours:
        return f"{debut} Il n'y en a pas encore, nomme-le : {nouveau}"
    proches = sorted(en_cours, key=points, reverse=True)
    lignes = "".join(f"\n  - « {c['nom']} »" + (f", dans « {c['dossier']} »" if c["dossier"] else "")
                     + f", {len(c['sujets'])} sujet{'s' if len(c['sujets']) > 1 else ''}" for c in proches[:PROPOSES])
    reste = f"\n  Et {len(proches) - PROPOSES} autres." if len(proches) > PROPOSES else ""
    return (f"{debut} En cours, le plus ressemblant d'abord :{lignes}{reste}\n  Le même but ? Reprends son nom, "
            f'"chantier": {json.dumps(proches[0]["nom"], ensure_ascii=False)}. Un nouveau but ? Nomme-le, {nouveau}')


def deja_deposes(depot, dossier):
    """Les titres des dépôts du même fil, dans le même sujet, arrivés depuis un jour."""
    date = lire_date(depot["date"]) if depot.get("date") else datetime.datetime.now(datetime.timezone.utc)
    titres = []
    for fichier in sorted((LIVRABLES / cle(depot["sujet"])).glob("*/depot.json")):
        autre = json.loads(fichier.read_text(encoding="utf-8"))
        meme = fichier.parent.resolve() == dossier.resolve()
        if not meme and autre["fil"] == depot["fil"] and datetime.timedelta() <= date - lire_date(autre["date"]) < datetime.timedelta(days=1):
            titres.append(f"« {autre.get('titre') or fichier.parent.name} »")
    return list(dict.fromkeys(titres))


def verifier_programme(element, ou, presents, cites, erreurs, remarques):
    programmes = element.get("programme") or []
    programmes = [programmes] if isinstance(programmes, str) else programmes
    if not programmes:
        erreurs.append(f"{ou} : il manque « programme »")
    entiers = {part[1] for nom in presents if (part := PARTS.fullmatch(nom))}
    ici = [p for p in programmes if p in presents or p in entiers]
    cites.update(ici)
    cites.update(nom for nom in presents if (part := PARTS.fullmatch(nom)) and part[1] in ici)
    if programmes and not ici:
        remarques.append(f"{ou} : le programme n'est pas dans le dossier. Il doit déjà être sur l'ordinateur de Kévin")
    if not all(isinstance(a, str) for a in element.get("arguments", [])):
        erreurs.append(f"{ou} : les « arguments » sont des textes")


def verifier_plan(element, ou, erreurs, remarques):
    repere = element.get("repere")
    if repere is None:
        remarques.append(f"{ou} : sans « repere », on perd l'endroit regardé en changeant d'étage")
    else:
        for champ in ("pixel", "metres", "pas"):
            valeur = repere.get(champ)
            if not (isinstance(valeur, list) and len(valeur) == 2 and all(isinstance(v, (int, float)) for v in valeur)):
                erreurs.append(f"{ou} : dans « repere », « {champ} » est une liste de deux nombres")
            elif champ == "pas" and 0 in valeur:
                erreurs.append(f"{ou} : dans « repere », « pas » ne peut pas être nul")
    for lieu in element.get("lieux", []):
        # En 2D, un lieu n'a que x et y ; en 3D, y est la hauteur du sol, et c'est z qui place.
        en_metres = repere is not None and all(isinstance(v, (int, float)) for v in (lieu.get("x"), lieu.get("z", lieu.get("y"))))
        if not lieu.get("pixel") and not en_metres:
            erreurs.append(f"{ou} : « {lieu.get('nom')} » ne se place pas : donner x et z (x et y en 2D) avec un « repere », ou « pixel »")
    for sorte in element.get("sortes", []):
        if sorte.get("couleur") and not re.fullmatch(r"#[0-9a-fA-F]{6}", sorte["couleur"]):
            erreurs.append(f"{ou} : la couleur « {sorte['couleur']} » s'écrit #rrggbb")


def lire_date(texte):
    date = datetime.datetime.fromisoformat(str(texte).replace("Z", "+00:00"))
    return (date if date.tzinfo else date.replace(tzinfo=datetime.timezone.utc)).astimezone(datetime.timezone.utc)


def copier(noms, source, cible):
    """Copie des fichiers, plusieurs à la fois : le dossier partagé répond lentement à chacun."""
    for dossier in {(cible / nom).parent for nom in noms}:
        dossier.mkdir(parents=True, exist_ok=True)
    with concurrent.futures.ThreadPoolExecutor(16) as equipe:
        list(equipe.map(lambda nom: copier_un(source / nom, cible / nom), noms))


def copier_un(source, cible):
    """Copie un fichier ; en parts s'il est trop gros pour le dossier partagé."""
    if source.stat().st_size <= PART or not cible.is_relative_to(LIVRABLES):
        shutil.copyfile(source, cible)
        return
    with open(source, "rb") as entier:
        rang = 0
        while bloc := entier.read(PART):
            rang += 1
            cible.with_name(f"{cible.name}.part-{rang:03}").write_bytes(bloc)


def recoller(noms, dossier):
    """Refait les gros fichiers rangés en parts, et rend la liste des noms sans les parts."""
    entiers = {}
    for nom in sorted(noms):
        if part := PARTS.fullmatch(nom):
            entiers.setdefault(part[1], []).append(nom)
    for entier, parts in entiers.items():
        with open(dossier / entier, "wb") as sortie:
            for part in parts:
                with open(dossier / part, "rb") as morceau:
                    shutil.copyfileobj(morceau, sortie, 1 << 24)
                (dossier / part).unlink()
    return sorted({nom for nom in noms if not PARTS.fullmatch(nom)} | set(entiers))


def deposer(dossier):
    depot, erreurs, remarques = verifier(dossier)
    for remarque in remarques:
        print("À savoir :", remarque)
    if erreurs:
        sys.exit("Rien n'est déposé.\n- " + "\n- ".join(erreurs))
    date = lire_date(depot["date"]) if depot.get("date") else datetime.datetime.now(datetime.timezone.utc)
    depot["date"] = date.strftime("%Y-%m-%dT%H:%M:%SZ")
    sujet = LIVRABLES / cle(depot["sujet"])
    nom = f"{date:%Y-%m-%d-%H%M}-{cle(depot['fil'])}"
    cible, rang = sujet / nom, 2
    while cible.exists():
        cible, rang = sujet / f"{nom}-{rang}", rang + 1
    copier([nom for nom in fichiers_de(dossier) if nom != "depot.json"], dossier, cible)
    # Le style des documents voyage avec eux : ils se lisent pareil hors de Calque.
    for ou in {dossier_du_style(dossier, page) for page in pages(depot)} - {None}:
        copier([f.name for f in STYLE.iterdir() if f.suffix != ".html"], STYLE, cible / ou)
    # En dernier : tant qu'il n'est pas là, Calque ne montre pas le dépôt.
    cible.mkdir(parents=True, exist_ok=True)
    (cible / "depot.json").write_text(json.dumps(depot, ensure_ascii=False, indent=1), encoding="utf-8")
    octets = sum((cible / f).stat().st_size for f in fichiers_de(cible))
    print(f"Déposé : {cible}")
    print(f"{len(fichiers_de(cible))} fichiers, {octets / 1e6:.1f} Mo.")
    print("Préviens le fil Tools avec ce chemin : il le copie sur l'ordinateur de Kévin.")


def emballer(depot):
    """Met un dépôt en paquet : un zip coupé en morceaux, et sa description à part. Calque le déplie
    en arrivant. Un livrable de cinq cents fichiers voyage ainsi en deux ou trois."""
    envoi = ENVOIS / depot.relative_to(LIVRABLES)
    if envoi.exists():
        shutil.rmtree(envoi)
    envoi.mkdir(parents=True)
    description = json.loads((depot / "depot.json").read_text(encoding="utf-8"))
    noms = [nom for nom in fichiers_de(depot) if nom != "depot.json"]
    morceaux = []
    if noms:
        with tempfile.TemporaryDirectory() as ici:
            ici = pathlib.Path(ici)
            copier(noms, depot, ici / "depot")
            noms = recoller(noms, ici / "depot")
            with zipfile.ZipFile(ici / "paquet.zip", "w") as paquet:
                for nom in noms:
                    serre = pathlib.PurePosixPath(nom).suffix.lower() in SERRES
                    paquet.write(ici / "depot" / nom, nom, zipfile.ZIP_STORED if serre else zipfile.ZIP_DEFLATED)
                deplie = sum(fichier.file_size for fichier in paquet.infolist())
            with open(ici / "paquet.zip", "rb") as entier:
                while bloc := entier.read(MORCEAU):
                    morceaux.append(envoi / f"paquet.zip.{len(morceaux) + 1:03}")
                    morceaux[-1].write_bytes(bloc)
                octets = entier.tell()
        description["paquet"] = {"morceaux": len(morceaux), "octets": octets, "deplie": deplie}
    (envoi / "depot.json").write_text(json.dumps(description, ensure_ascii=False, indent=1), encoding="utf-8")
    # `depot.json` part en dernier : tant qu'il n'est pas là, Calque ne montre pas le dépôt.
    return morceaux + [envoi / "depot.json"]


def reste():
    """Les dépôts pas encore copiés, en envois prêts à faire."""
    envois, total = [[]], 0
    a_envoyer = []
    for fichier in sorted(LIVRABLES.glob("*/*/depot.json")):
        if not (fichier.parent / MARQUE).exists():
            a_envoyer += [(c, c.relative_to(ENVOIS).as_posix()) for c in emballer(fichier.parent)]
    for chemin, nom in a_envoyer:
        octets = chemin.stat().st_size
        if len(envois[-1]) == FICHIERS_PAR_ENVOI or (envois[-1] and total + octets > OCTETS_PAR_ENVOI):
            envois.append([])
            total = 0
        envois[-1].append({"stagedPath": str(chemin), "devicePath": SUR_LE_PC + "\\" + nom.replace("/", "\\")})
        total += octets
    for rang, envoi in enumerate(envois, 1):
        print(f"# envoi {rang} sur {len(envois)} : {len(envoi)} fichiers")
        print(json.dumps(envoi, ensure_ascii=False))


def main():
    mots = sys.argv[1:]
    if mots == ["--reste"]:
        reste()
    elif len(mots) > 1 and mots[0] == "--fait":
        for depot in map(pathlib.Path, mots[1:]):
            maintenant = datetime.datetime.now(datetime.timezone.utc)
            (depot / MARQUE).write_text(maintenant.isoformat(), encoding="utf-8")
            shutil.rmtree(ENVOIS / depot.resolve().relative_to(LIVRABLES.resolve()), ignore_errors=True)
    elif len(mots) == 2 and mots[0] == "--verifier":
        _, erreurs, remarques = verifier(pathlib.Path(mots[1]))
        for remarque in remarques:
            print("À savoir :", remarque)
        if erreurs:
            sys.exit("À corriger :\n- " + "\n- ".join(erreurs))
        print("Tout est bon.")
    elif len(mots) == 1 and not mots[0].startswith("-"):
        deposer(pathlib.Path(mots[0]))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
