#!/usr/bin/env python3
"""Prend un seul fichier dans une grosse archive en ligne, sans la télécharger entière.

    python3 modele.py <adresse de l'archive> <fichier dans l'archive> <sortie>

Les modèles d'export de Godot pèsent 1,3 Go, pour toutes les machines. L'essai n'a besoin que de celui
de Windows.
"""
import io
import shutil
import sys
import urllib.request
import zipfile


class EnLigne(io.RawIOBase):
    """Un fichier en ligne, lu par morceaux aux seuls endroits demandés."""

    def __init__(self, adresse):
        with urllib.request.urlopen(urllib.request.Request(adresse, method="HEAD")) as reponse:
            self.adresse, self.taille = reponse.url, int(reponse.headers["Content-Length"])
        self.place = 0

    def seekable(self):
        return True

    def readable(self):
        return True

    def tell(self):
        return self.place

    def seek(self, ecart, depuis=io.SEEK_SET):
        self.place = {io.SEEK_SET: 0, io.SEEK_CUR: self.place, io.SEEK_END: self.taille}[depuis] + ecart
        return self.place

    def readinto(self, tampon):
        fin = min(self.place + len(tampon), self.taille)
        if fin <= self.place:
            return 0
        demande = urllib.request.Request(self.adresse, headers={"Range": f"bytes={self.place}-{fin - 1}"})
        with urllib.request.urlopen(demande) as reponse:
            if reponse.status != 206:
                raise OSError("le serveur ne sait pas envoyer un morceau")
            morceau = reponse.read()
        tampon[: len(morceau)] = morceau
        self.place += len(morceau)
        return len(morceau)


adresse, fichier, sortie = sys.argv[1:4]
archive = zipfile.ZipFile(io.BufferedReader(EnLigne(adresse), 8 << 20))
with archive.open(fichier) as source, open(sortie, "wb") as but:
    shutil.copyfileobj(source, but, 1 << 20)
print(f"{sortie} : {archive.getinfo(fichier).file_size} octets")
