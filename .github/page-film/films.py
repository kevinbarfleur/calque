"""Des films et un son de plusieurs poids, faits à partir des petits de l'essai : films.py <source> <cible>."""
import pathlib
import struct
import sys

source, cible = map(pathlib.Path, sys.argv[1:3])
film = (source / "film.mp4").read_bytes()


def atomes(octets):
    i = 0
    while i < len(octets):
        taille, nom = struct.unpack(">I4s", octets[i : i + 8])
        yield nom, octets[i : i + taille]
        i += taille


def vide(mega):
    """De la place perdue, que les lecteurs sautent."""
    taille = int(mega * 1_000_000)
    return struct.pack(">I4s", taille, b"free") + bytes(taille - 8)


def decaler(moov, de):
    """Le sommaire dit où sont les images : il suit quand elles se déplacent."""
    moov = bytearray(moov)
    i = moov.find(b"stco")
    while i >= 0:
        nombre = struct.unpack(">I", moov[i + 8 : i + 12])[0]
        for k in range(nombre):
            ou = i + 12 + 4 * k
            moov[ou : ou + 4] = struct.pack(">I", struct.unpack(">I", moov[ou : ou + 4])[0] + de)
        i = moov.find(b"stco", i + 4)
    return bytes(moov)


a = dict(atomes(film))
tete, images, sommaire = a[b"ftyp"] + a[b"free"], a[b"mdat"], a[b"moov"]
(cible / "petit-fin.mp4").write_bytes(film)
for mega in (1.4, 20):
    nom = int(mega)
    # Le sommaire à la fin : il faut aller le chercher avant de montrer la première image.
    (cible / f"fin-{nom}.mp4").write_bytes(tete + images + vide(mega) + sommaire)
    (cible / f"debut-{nom}.mp4").write_bytes(tete + decaler(sommaire, len(sommaire)) + images + vide(mega))
son = (source / "chanson.wav").read_bytes()
(cible / "petit.wav").write_bytes(son)
donnees = son[44:] * (20_000_000 // len(son[44:]))
(cible / "gros.wav").write_bytes(son[:4] + struct.pack("<I", 36 + len(donnees)) + son[8:40] + struct.pack("<I", len(donnees)) + donnees)
