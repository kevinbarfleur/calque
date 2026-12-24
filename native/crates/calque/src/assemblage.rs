//! Les gros fichiers arrivent en morceaux, parce que le chemin entre un fil et l'ordinateur de Kévin
//! refuse les fichiers de plus de 25 Mo. Calque recolle les morceaux, vérifie l'empreinte du tout,
//! puis efface les morceaux.

use crate::depot::GrosFichier;
use sha2::{Digest as _, Sha256};
use std::fs::File;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Où en est un gros fichier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Etat {
    /// Le fichier entier est là.
    Entier,
    /// Tous les morceaux sont là : il n'y a plus qu'à les recoller.
    ARecoller,
    /// Des morceaux sont encore en route.
    EnRoute { arrives: u32 },
}

pub fn etat(depot: &Path, gros: &GrosFichier) -> Etat {
    let entier = depot.join(&gros.fichier);
    if entier
        .metadata()
        .is_ok_and(|infos| infos.len() == gros.octets)
    {
        return Etat::Entier;
    }
    let arrives = (1..=gros.morceaux)
        .filter(|rang| morceau(&entier, *rang).is_file())
        .count() as u32;
    if arrives == gros.morceaux {
        Etat::ARecoller
    } else {
        Etat::EnRoute { arrives }
    }
}

fn morceau(entier: &Path, rang: u32) -> PathBuf {
    let mut nom = entier.as_os_str().to_owned();
    nom.push(format!(".{rang:03}"));
    PathBuf::from(nom)
}

/// Recolle un fichier. `fait` compte les octets écrits, pour montrer l'avancement.
pub fn recoller(depot: &Path, gros: &GrosFichier, fait: &AtomicU64) -> Result<(), String> {
    let entier = depot.join(&gros.fichier);
    let mut provisoire = entier.as_os_str().to_owned();
    provisoire.push(".partiel");
    let provisoire = PathBuf::from(provisoire);
    let resultat = ecrire(&entier, &provisoire, gros, fait)
        .map_err(|erreur| format!("« {} » n'a pas pu être recollé : {erreur}", gros.fichier))
        .and_then(|empreinte| {
            if empreinte.eq_ignore_ascii_case(gros.sha256.trim()) {
                std::fs::rename(&provisoire, &entier).map_err(|erreur| erreur.to_string())
            } else {
                Err(format!(
                    "« {} » est arrivé abîmé : il faut le redéposer",
                    gros.fichier
                ))
            }
        });
    if resultat.is_err() {
        let _ = std::fs::remove_file(&provisoire);
        return resultat;
    }
    for rang in 1..=gros.morceaux {
        let _ = std::fs::remove_file(morceau(&entier, rang));
    }
    Ok(())
}

fn ecrire(
    entier: &Path,
    provisoire: &Path,
    gros: &GrosFichier,
    fait: &AtomicU64,
) -> std::io::Result<String> {
    let mut sortie = File::create(provisoire)?;
    let mut empreinte = Sha256::new();
    let mut tampon = vec![0u8; 1 << 20];
    for rang in 1..=gros.morceaux {
        let mut entree = File::open(morceau(entier, rang))?;
        loop {
            let lus = entree.read(&mut tampon)?;
            if lus == 0 {
                break;
            }
            empreinte.update(&tampon[..lus]);
            sortie.write_all(&tampon[..lus])?;
            fait.fetch_add(lus as u64, Ordering::Relaxed);
        }
    }
    sortie.sync_all()?;
    Ok(empreinte
        .finalize()
        .iter()
        .map(|octet| format!("{octet:02x}"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L'empreinte de « bonjour ».
    const BONJOUR: &str = "2cb4b1431b84ec15d35ed83bb927e27e8967d75f4bcd9cc4b25c8d879ae23e18";

    fn gros(sha256: &str) -> GrosFichier {
        GrosFichier {
            fichier: "niveau.pck".into(),
            morceaux: 2,
            octets: 7,
            sha256: sha256.into(),
        }
    }

    #[test]
    fn deux_morceaux_font_un_fichier() {
        let dossier = tempfile::tempdir().unwrap();
        let depot = dossier.path();
        assert_eq!(etat(depot, &gros(BONJOUR)), Etat::EnRoute { arrives: 0 });
        std::fs::write(depot.join("niveau.pck.001"), "bon").unwrap();
        assert_eq!(etat(depot, &gros(BONJOUR)), Etat::EnRoute { arrives: 1 });
        std::fs::write(depot.join("niveau.pck.002"), "jour").unwrap();
        assert_eq!(etat(depot, &gros(BONJOUR)), Etat::ARecoller);
        let fait = AtomicU64::new(0);
        recoller(depot, &gros(BONJOUR), &fait).unwrap();
        assert_eq!(fait.load(Ordering::Relaxed), 7);
        assert_eq!(std::fs::read(depot.join("niveau.pck")).unwrap(), b"bonjour");
        assert!(
            !depot.join("niveau.pck.001").exists(),
            "les morceaux s'en vont"
        );
        assert_eq!(etat(depot, &gros(BONJOUR)), Etat::Entier);
    }

    #[test]
    fn un_fichier_abime_n_est_jamais_garde() {
        let dossier = tempfile::tempdir().unwrap();
        let depot = dossier.path();
        std::fs::write(depot.join("niveau.pck.001"), "bon").unwrap();
        std::fs::write(depot.join("niveau.pck.002"), "soir").unwrap();
        let erreur = recoller(depot, &gros(BONJOUR), &AtomicU64::new(0)).unwrap_err();
        assert!(erreur.contains("abîmé"));
        assert!(!depot.join("niveau.pck").exists());
        assert!(!depot.join("niveau.pck.partiel").exists());
        assert!(
            depot.join("niveau.pck.001").exists(),
            "les morceaux restent, pour comprendre"
        );
    }
}
