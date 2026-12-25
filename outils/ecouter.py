#!/usr/bin/env python3
"""Écoute un niveau, sans image ni haut-parleur, et dit ce qu'on y entend.

    python3 ecouter.py <dossier du dépôt, ou programme du niveau> [dossier des sons]

Il ouvre le niveau dans Godot pour Linux, l'enregistre au départ puis à chacun de ses points de vue, et
donne pour chaque endroit la force du son, son bruit le plus fort, et les fichiers qui jouent. Il
prévient si un endroit est muet ou si le son sature. C'est une mesure : que ce soit beau reste à juger
à l'oreille. Compter une demi-minute pour l'ouverture, puis douze secondes par point de vue.

    --godot <programme>   Godot pour Linux, dans la version du niveau (sinon la variable GODOT)
    --secondes 8          combien de temps écouter chaque endroit
    --vues 1,5,8          seulement ces points de vue, dans l'ordre du niveau

Les points de vue sont ceux des niveaux de Levels : une scène qui a « fiche.vues » et « _regarder(rang) ».
Pour un autre niveau, seul le départ est écouté.
"""

import argparse
import array
import json
import math
import operator
import os
import pathlib
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import wave

# Godot charge ce script avec le niveau, sans y toucher : un « override.cfg » posé à côté l'ajoute.
OREILLE = """extends Node

var _micro := AudioEffectRecord.new()
var _ou := OS.get_environment("ECOUTER_OU")
var _secondes := float(OS.get_environment("ECOUTER_SECONDES"))


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	AudioServer.add_bus_effect(0, _micro)
	var lieu: Node = null
	while lieu == null or _se_charge(lieu):
		await _attendre(0.25)
		lieu = get_tree().current_scene
	await _ecouter(0, "Le départ")
	var choix := OS.get_environment("ECOUTER_VUES").split_floats(",", false)
	var vues: Array = lieu.get("fiche").get("vues", []) if lieu.has_method("_regarder") and lieu.get("fiche") is Dictionary else []
	for i in vues.size():
		if choix.is_empty() or choix.has(i + 1.0):
			lieu.call("_regarder", i)
			await _attendre(4.0)  # le temps que les fondus finissent
			await _ecouter(i + 1, vues[i].get("nom", "Sans nom"))
	FileAccess.open(_ou.path_join("fini"), FileAccess.WRITE).close()
	get_tree().quit()


func _se_charge(lieu: Node) -> bool:
	return get_viewport().get_camera_3d() == null or lieu.get("occupe") == true or ("moi" in lieu and lieu.get("moi") == null)


func _attendre(secondes: float) -> void:
	await get_tree().create_timer(secondes, true, false, true).timeout


func _ecouter(rang: int, nom: String) -> void:
	var sons := {}
	_micro.set_recording_active(true)
	for i in maxi(1, roundi(_secondes * 4.0)):
		await _attendre(0.25)
		_qui_joue(sons)
	_micro.set_recording_active(false)
	var fichier := _ou.path_join("%02d" % rang)
	_micro.get_recording().save_to_wav(fichier + ".wav")
	var f := FileAccess.open(fichier + ".tmp", FileAccess.WRITE)
	f.store_string(JSON.stringify({"nom": nom, "sons": sons, "general": _force_du_bus(0)}))
	f.close()
	DirAccess.rename_absolute(fichier + ".tmp", fichier + ".json")


## Les fichiers qui jouent, et de combien le niveau les baisse, en décibels : le plus fort de l'écoute.
func _qui_joue(sons: Dictionary) -> void:
	for n: Node in get_tree().root.find_children("*", "", true, false):
		if (n is AudioStreamPlayer or n is AudioStreamPlayer2D or n is AudioStreamPlayer3D) and n.playing and n.stream:
			var nom := _nom(n.stream) + ("" if n is AudioStreamPlayer else " (selon la distance)")
			sons[nom] = maxf(sons.get(nom, -200.0), maxf(-200.0, n.volume_db + _force_du_bus(AudioServer.get_bus_index(n.bus))))


func _nom(flux: AudioStream) -> String:
	if flux is AudioStreamSynchronized:
		return " + ".join(range(flux.stream_count).map(func(i: int) -> String: return _nom(flux.get_sync_stream(i))))
	return flux.resource_path.get_file().get_basename() if flux.resource_path else flux.get_class()


func _force_du_bus(bus: int) -> float:
	var force := 0.0
	while bus >= 0:
		force += -200.0 if AudioServer.is_bus_mute(bus) else AudioServer.get_bus_volume_db(bus)
		bus = AudioServer.get_bus_index(AudioServer.get_bus_send(bus)) if bus > 0 else -1
	return maxf(-200.0, force)
"""

# Sans rien de nouveau pendant ce temps, le niveau est planté : on le ferme.
PATIENCE = 180
MUET = -60.0


def decibels(force):
    return 20 * math.log10(max(force, 1e-6))


def nombre(valeur, chiffres=0):
    return f"{round(valeur, chiffres) + 0.0:.{chiffres}f}".replace(".", ",").replace("-", "−")


def programme_de(chemin):
    """Le niveau à ouvrir, et les arguments que Calque lui donnerait. Ceux d'avant « -- » disent à Godot
    comment dessiner sous Windows : ils ne servent pas ici."""
    if chemin.is_file():
        return chemin, []
    depot = json.loads((chemin / "depot.json").read_text(encoding="utf-8"))
    for vue in depot.get("vues", []):
        if vue.get("vue") == "jouer":
            element = (vue.get("elements") or [vue])[0]
            programmes = element.get("programme", [])
            for nom in [programmes] if isinstance(programmes, str) else programmes:
                if (chemin / nom).is_file():
                    arguments = element.get("arguments", [])
                    return chemin / nom, arguments[arguments.index("--"):] if "--" in arguments else []
    sys.exit(f"Aucun niveau à écouter dans {chemin}.")


def mesurer(fichier, general):
    """La force moyenne, la plus faible et la plus forte des demi-secondes, le bruit le plus fort, et
    combien de fois le son touche le maximum."""
    with wave.open(str(fichier)) as w:
        demi = w.getframerate() // 2 * w.getnchannels()
        sons = array.array("h", w.readframes(w.getnframes()))
    if sys.byteorder == "big":
        sons.byteswap()
    if not sons:
        return -120.0, -120.0, -120.0, 0.0, 0
    # L'enregistrement est pris juste avant le volume général du niveau.
    echelle = 10 ** (general / 20) / 32768
    # Le dernier morceau, trop court, tromperait.
    morceaux = [sons[i:i + demi] for i in range(0, len(sons), demi)]
    morceaux = morceaux[:-1] or morceaux
    carres = [sum(map(operator.mul, m, m)) / len(m) for m in morceaux]
    forces = [decibels(math.sqrt(c) * echelle) for c in carres]
    pic = max(max(sons), -min(sons))
    au_maximum = sum(1 for s in sons if abs(s) >= 32766) if pic >= 32766 else 0
    return decibels(math.sqrt(sum(carres) / len(carres)) * echelle), min(forces), max(forces), pic * echelle, au_maximum


def raconter(ecoute, ou, defauts):
    """Range l'enregistrement d'un endroit, et écrit sa ligne."""
    note = json.loads(ecoute.read_text(encoding="utf-8"))
    ecoute.unlink()
    enregistre = ou / f"{ecoute.stem} {note['nom'].replace('/', '-')}.wav"
    shutil.move(ecoute.with_suffix(".wav"), enregistre)
    moyenne, bas, haut, pic, au_maximum = mesurer(enregistre, note["general"])
    if moyenne < MUET:
        defauts.append(f"{note['nom']} : on n'entend rien")
    if au_maximum > 3 or pic > 1:
        defauts.append(f"{note['nom']} : le son sature")
    joues = sorted(((force, nom) for nom, force in note["sons"].items() if force > MUET), reverse=True)
    print(f"{int(ecoute.stem):2} {note['nom'][:32]:32} {nombre(moyenne):>4} dB, de {nombre(bas)} à {nombre(haut)}   le plus fort {nombre(pic, 2)}   "
          + (", ".join(f"{nom} {nombre(force)}" for force, nom in joues) or "aucun son ne joue"), flush=True)


def main():
    lit = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    lit.add_argument("niveau", type=pathlib.Path)
    lit.add_argument("ou", type=pathlib.Path, nargs="?")
    lit.add_argument("--godot", default=os.environ.get("GODOT") or shutil.which("godot"))
    lit.add_argument("--secondes", type=float, default=8.0)
    lit.add_argument("--vues", default="")
    choix = lit.parse_args()
    if not choix.godot:
        sys.exit("Donne-moi Godot pour Linux, dans la version du niveau : --godot <programme>.")
    niveau, arguments = programme_de(choix.niveau)
    ou = (choix.ou or pathlib.Path(tempfile.mkdtemp(prefix="ecoute-"))).resolve()
    ou.mkdir(parents=True, exist_ok=True)

    # Arrêté de l'extérieur, il ferme quand même le niveau qu'il a ouvert.
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    defauts = []
    with tempfile.TemporaryDirectory(prefix="ecouter-") as d:
        d = pathlib.Path(d)
        (d / "sons").mkdir()
        # Le niveau est dans le programme, ou dans un .pck à côté.
        a_part = niveau.with_suffix(".pck")
        (d / "niveau.pck").symlink_to((a_part if a_part.is_file() else niveau).resolve())
        (d / "oreille.gd").write_text(OREILLE, encoding="utf-8")
        (d / "override.cfg").write_text(f'[autoload]\nOreille="*{d}/oreille.gd"\n', encoding="utf-8")
        monde = os.environ | {"HOME": str(d), "XDG_DATA_HOME": str(d / "data"), "XDG_CONFIG_HOME": str(d / "config"),
                              "ECOUTER_OU": str(d / "sons"), "ECOUTER_SECONDES": str(choix.secondes), "ECOUTER_VUES": choix.vues}
        with open(ou / "niveau.txt", "wb") as journal:
            jeu = subprocess.Popen([choix.godot, "--headless", "--audio-driver", "Dummy", "--main-pack", str(d / "niveau.pck"), *arguments],
                                   env=monde, stdout=journal, stderr=subprocess.STDOUT)
            print(f"J'écoute {niveau.name}. En décibels : la force du son, et de combien le niveau change celle de chaque fichier.", flush=True)
            nouveau, vus = time.monotonic(), 0
            try:
                while True:
                    fini = jeu.poll() is not None
                    for ecoute in sorted((d / "sons").glob("*.json")):
                        raconter(ecoute, ou, defauts)
                        nouveau, vus = time.monotonic(), vus + 1
                    if fini:
                        if not (d / "sons" / "fini").exists():
                            defauts.append(f"le niveau s'est arrêté tout seul, avec le code {jeu.returncode}")
                        break
                    # Sans niveau à ouvrir, Godot ne s'arrête pas : il attend.
                    if not vus and "Cannot open resource pack" in (ou / "niveau.txt").read_text(encoding="utf-8", errors="replace"):
                        defauts.append(f"{niveau.name} ne s'ouvre pas : ce n'est pas un niveau de Godot, ou pas de cette version")
                        break
                    if time.monotonic() - nouveau > PATIENCE + choix.secondes:
                        defauts.append(f"le niveau n'avance plus depuis {PATIENCE} secondes")
                        break
                    time.sleep(0.5)
            finally:
                if jeu.poll() is None:
                    jeu.kill()
                    jeu.wait()
    lignes = (ou / "niveau.txt").read_text(encoding="utf-8", errors="replace").splitlines()
    # Celles de la toute fin (« at exit ») viennent de la fermeture, pas du niveau.
    erreurs = [l for l in lignes if l.startswith(("ERROR", "SCRIPT ERROR", "USER ERROR")) and "at exit" not in l]
    for erreur in list(dict.fromkeys(erreurs))[:5]:
        print("Le niveau a écrit :", erreur[:200])
    print("\nÀ corriger :\n- " + "\n- ".join(defauts) if defauts else "\nRien à corriger.")
    print(f"Les sons et le journal du niveau sont dans {ou}")
    return 1 if defauts else 0


if __name__ == "__main__":
    sys.exit(main())
