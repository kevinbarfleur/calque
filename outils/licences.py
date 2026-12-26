#!/usr/bin/env python3
"""Écrit les licences de ce que Calque.exe contient et que nous n'avons pas écrit.

    python3 outils/licences.py LICENCES.txt

Elles accompagnent le programme quand on le donne à quelqu'un. À lancer après une fabrication : les textes
sont lus dans les paquets que cargo a téléchargés.
"""

import json
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

DEPOT = Path(__file__).resolve().parent.parent
CIBLE = "x86_64-pc-windows-gnu"
FICHIER = re.compile(r"(licen[cs]e|copying|copyright|notice|unlicense)[^.]*(\.(txt|md|mit|apache.*))?$", re.I)
AILLEURS = {"tests", "test", "benches", "examples", "fixtures"}
DROITS = re.compile(r"^\W*(copyright\b|©|\(c\)\s)(?!.*[\[{<]).*\d{4}|^\W*copyright \(c\)", re.I)

MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit
persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the
Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""

# Ce qui entre dans le programme sans passer par cargo.
A_PART = [
    ("Geist et Geist Mono, les polices", "OFL-1.1", "native/crates/ui/assets/fonts/OFL.txt"),
    ("WebView2Loader, de Microsoft", "BSD-3-Clause", "native/webview2/LICENSE.txt"),
]


def paquets():
    """Les paquets qui finissent dans le programme : ni ceux des essais, ni ceux qui servent à le fabriquer."""
    dit = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", CIBLE],
        cwd=DEPOT / "native", check=True, capture_output=True).stdout
    tout = json.loads(dit)
    connus = {paquet["id"]: paquet for paquet in tout["packages"]}
    liens = {noeud["id"]: noeud["deps"] for noeud in tout["resolve"]["nodes"]}
    a_voir, vus = [i for i, paquet in connus.items() if paquet["name"] == "calque"], set()
    while a_voir:
        ici = a_voir.pop()
        if ici not in vus:
            vus.add(ici)
            a_voir += [lien["pkg"] for lien in liens[ici] if any(sorte["kind"] is None for sorte in lien["dep_kinds"])]
    return sorted((connus[i] for i in vus if connus[i]["source"]), key=lambda paquet: (paquet["name"], paquet["version"]))


def textes(paquet):
    """Les textes de licence d'un paquet. S'il se donne sous MIT ou Apache au choix, c'est MIT."""
    dossier = Path(paquet["manifest_path"]).parent
    fichiers = [f for f in sorted(dossier.rglob("*"))
                if f.is_file() and FICHIER.match(f.name) and not AILLEURS & set(f.relative_to(dossier).parts)]
    if paquet["license_file"]:
        fichiers.append(dossier / paquet["license_file"])
    choix = re.search(r"\bOR\b|/", paquet["license"] or "") and "AND" not in paquet["license"]
    if choix and any("mit" in f.name.lower() for f in fichiers):
        fichiers = [f for f in fichiers if not re.search("apache|zlib|bsl|boost|unlicense", f.name, re.I)]
    lus = [f.read_text(encoding="utf-8", errors="replace") for f in dict.fromkeys(fichiers)]
    lus = [texte for texte in lus if len(texte) > 100]  # Parfois, seulement le nom de la licence ou d'un autre fichier.
    if lus:
        return lus
    qui = ", ".join(re.sub(r"\s*<.*?>", "", nom) for nom in paquet["authors"]) or f"les auteurs de {paquet['repository']}"
    return [f"Copyright (c) {qui}\n\n{MIT if 'MIT' in paquet['license'] else apache()}"]


def apache():
    """Le texte d'Apache 2.0, pris dans un paquet qui l'apporte."""
    for paquet in TOUS:
        for fichier in Path(paquet["manifest_path"]).parent.glob("LICENSE-APACHE*"):
            texte = fichier.read_text(encoding="utf-8")
            if "TERMS AND CONDITIONS" in texte:
                return texte
    raise SystemExit("Aucun paquet n'apporte le texte de la licence Apache 2.0.")


def separer(texte):
    """Les lignes qui disent qui a écrit, et le reste : beaucoup de licences ne diffèrent que par elles."""
    lignes = texte.replace("\r", "").strip().split("\n")
    droits = [" ".join(ligne.split()) for ligne in lignes if DROITS.match(ligne)]
    corps = "\n".join(ligne.rstrip() for ligne in lignes if not DROITS.match(ligne)).strip()
    return droits, re.sub(r"\n{3,}", "\n\n", corps)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    TOUS = paquets()
    corps, qui = {}, defaultdict(dict)
    entrees = [(f"{p['name']} {p['version']}", textes(p)) for p in TOUS]
    entrees += [(nom, [(DEPOT / fichier).read_text(encoding="utf-8")]) for nom, _, fichier in A_PART]
    entrees += [("La bibliothèque standard de Rust", ["Copyright (c) The Rust Project Contributors\n\n" + MIT])]
    for nom, lus in entrees:
        for texte in lus:
            droits, reste = separer(texte)
            cle = re.sub(r"\W+", "", reste).lower()
            corps.setdefault(cle, reste)
            qui[cle].setdefault(nom, [])
            qui[cle][nom] += [ligne for ligne in droits if ligne not in qui[cle][nom]]
    trait = "=" * 100
    dit = ["LICENCES", "", "Calque.exe contient du code, des icônes et des polices écrits par d'autres. Voici la liste,",
           "puis chaque licence avec les noms de ceux qui les ont écrits.", "", trait, ""]
    dit += [f"{nom} : {licence}" for nom, licence, _ in A_PART] + ["La bibliothèque standard de Rust : MIT OR Apache-2.0"]
    dit += [f"{p['name']} {p['version']} : {p['license'] or 'voir son texte'}, {p['repository'] or 'https://crates.io/crates/' + p['name']}" for p in TOUS]
    for cle, noms in sorted(qui.items(), key=lambda entree: -len(entree[1])):
        dit += ["", trait, ""]
        for nom, droits in noms.items():
            dit += [nom] + [f"    {ligne}" for ligne in droits]
        dit += ["", corps[cle]]
    Path(sys.argv[1]).write_text("\n".join(dit) + "\n", encoding="utf-8")
    print(f"{len(TOUS)} paquets, {len(corps)} textes, {Path(sys.argv[1]).stat().st_size // 1024} Ko")
