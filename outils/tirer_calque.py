#!/usr/bin/env python3
"""Sort Calque.exe de son installeur, sans l'ouvrir ni passer par Windows.

    python3 tirer_calque.py Calque-Setup-1.3.1.exe Calque.exe

L'installeur garde l'empreinte SHA-256 de chaque fichier : ce qui sort d'ici est comparé à elle, et rien n'est
écrit si elles diffèrent. Fait pour Inno Setup 6.7, celui de la machine Windows de GitHub.
"""

import hashlib
import lzma
import re
import struct
import sys


def lire_brut(octets, filtre):
    return lzma.LZMADecompressor(lzma.FORMAT_RAW, filters=[filtre]).decompress(octets)


def fichiers(installeur):
    """Le contenu des fichiers, bout à bout : un seul bloc LZMA2, après la marque « zlb »."""
    plus_long = b""
    for marque in re.finditer(b"zlb\x1a", installeur):
        p = installeur[marque.end()]
        if p > 40:
            continue
        taille = 0xFFFFFFFF if p == 40 else (2 | (p & 1)) << (p // 2 + 11)
        try:
            contenu = lire_brut(installeur[marque.end() + 1 :], {"id": lzma.FILTER_LZMA2, "dict_size": taille})
        except lzma.LZMAError:
            continue
        plus_long = max(plus_long, contenu, key=len)
    return plus_long


def bloc_de_l_entete(installeur, debut):
    """Un bloc LZMA de l'en-tête, coupé en morceaux de 4 Ko précédés de leur somme. Rend le bloc et sa fin."""
    for forme, entete in (("<Q", 13), ("<I", 9)):
        taille = struct.unpack_from(forme, installeur, debut + 4)[0]
        if not 20 < taille < 3_000_000:
            continue
        ou = debut + entete
        brut = b"".join(installeur[ou + k + 4 : ou + min(k + 4100, taille)] for k in range(0, taille, 4100))
        if brut[:1] != b"\x5d":
            continue
        filtre = {"id": lzma.FILTER_LZMA1, "dict_size": struct.unpack_from("<I", brut, 1)[0], "lc": 3, "lp": 0, "pb": 2}
        try:
            return lire_brut(brut[5:], filtre), ou + taille
        except lzma.LZMAError:
            continue
    return None


def entete(installeur):
    """L'en-tête, puis la liste des fichiers avec leurs empreintes."""
    depart = installeur.rfind(b"Inno Setup Setup Data")
    if depart < 0:
        sys.exit("Ce fichier n'est pas un installeur Inno Setup.")
    trouve, debut, fin = b"", depart + 64, depart + 160
    for _ in range(2):
        for ou in range(debut, fin):
            bloc = bloc_de_l_entete(installeur, ou)
            if bloc:
                trouve += bloc[0]
                debut, fin = bloc[1], bloc[1] + 40
                break
    return trouve


def taille_du_programme(octets):
    pe = struct.unpack_from("<I", octets, 0x3C)[0]
    symboles, combien = struct.unpack_from("<II", octets, pe + 12)
    if symboles:
        noms = symboles + 18 * combien
        return noms + struct.unpack_from("<I", octets, noms)[0]
    sections, options = struct.unpack_from("<H", octets, pe + 6)[0], struct.unpack_from("<H", octets, pe + 20)[0]
    return max(sum(struct.unpack_from("<II", octets, pe + 24 + options + 40 * k + 16)) for k in range(sections))


def remettre_les_appels(octets):
    """Inno récrit l'adresse des appels d'un programme pour mieux le compresser : on fait l'inverse."""
    octets, i = bytearray(octets), 0
    while i < len(octets):
        if octets[i] not in (0xE8, 0xE9):
            i += 1
        elif 0x10000 - i % 0x10000 < 5 or i + 5 > len(octets):
            i += 1
        else:
            if octets[i + 4] in (0, 255):
                adresse = (int.from_bytes(octets[i + 1 : i + 4], "little") - (i + 5)) & 0xFFFFFF
                octets[i + 1 : i + 4] = adresse.to_bytes(3, "little")
                if adresse & 0x800000:
                    octets[i + 4] ^= 255
            i += 5
    return bytes(octets)


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    installeur = open(sys.argv[1], "rb").read()
    contenu = fichiers(installeur)
    if contenu[:2] != b"MZ":
        sys.exit("Calque.exe n'est pas le premier fichier de cet installeur.")
    programme = remettre_les_appels(contenu[: taille_du_programme(contenu)])
    empreinte = hashlib.sha256(programme)
    if empreinte.digest() not in entete(installeur):
        sys.exit("L'empreinte ne correspond pas à celle de l'installeur : rien n'est écrit.")
    open(sys.argv[2], "wb").write(programme)
    print(f"{sys.argv[2]} : {len(programme)} octets, SHA-256 {empreinte.hexdigest()}")


if __name__ == "__main__":
    main()
