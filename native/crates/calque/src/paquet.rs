//! Un dépôt venu d'ailleurs arrive en un seul paquet : un zip coupé en morceaux, parce que
//! le chemin depuis un fil refuse les fichiers de plus de 25 Mo et les longues listes de fichiers.
//! Calque le déplie à sa place, puis efface les morceaux.

use crate::depot::{self, Paquet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Présent dans un dépôt déplié jusqu'au bout.
const DEPLIE: &str = ".deplie";

/// Où en est le paquet d'un dépôt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Etat {
    /// Tous les fichiers du dépôt sont à leur place.
    Deplie,
    /// Tous les morceaux sont là : il n'y a plus qu'à déplier.
    ADeplier,
    /// Des morceaux sont encore en route.
    EnRoute { arrives: u32 },
}

pub fn etat(depot: &Path, paquet: &Paquet) -> Etat {
    if depot.join(DEPLIE).exists() {
        return Etat::Deplie;
    }
    let arrives = (1..=paquet.morceaux)
        .filter(|rang| morceau(depot, *rang).is_file())
        .count() as u32;
    if arrives == paquet.morceaux {
        Etat::ADeplier
    } else {
        Etat::EnRoute { arrives }
    }
}

fn morceau(depot: &Path, rang: u32) -> PathBuf {
    depot.join(format!("paquet.zip.{rang:03}"))
}

/// Déplie un paquet. `fait` compte les octets lus, pour montrer l'avancement.
pub fn deplier(depot: &Path, paquet: &Paquet, fait: &AtomicU64) -> Result<(), String> {
    ouvrir_et_ranger(depot, paquet, fait).map_err(|erreur| match erreur.kind() {
        std::io::ErrorKind::StorageFull => {
            "There is not enough room left on the disk to unpack this deliverable.".to_string()
        }
        _ => format!("This deliverable arrived damaged, it has to be sent again. ({erreur})"),
    })?;
    std::fs::write(depot.join(DEPLIE), "").map_err(|erreur| erreur.to_string())?;
    for rang in 1..=paquet.morceaux {
        let _ = std::fs::remove_file(morceau(depot, rang));
    }
    Ok(())
}

fn ouvrir_et_ranger(depot: &Path, paquet: &Paquet, fait: &AtomicU64) -> std::io::Result<()> {
    let mut zip = zip::ZipArchive::new(Morceaux::ouvrir(depot, paquet)?)?;
    fait.store(0, Ordering::Relaxed);
    for rang in 0..zip.len() {
        let mut entree = zip.by_index(rang)?;
        // Un nom qui sortirait du dépôt n'est pas suivi.
        let Some(nom) = entree.enclosed_name() else {
            continue;
        };
        if entree.is_dir() || nom == Path::new(depot::FICHIER) {
            continue;
        }
        let cible = depot.join(nom);
        if let Some(dossier) = cible.parent() {
            std::fs::create_dir_all(dossier)?;
        }
        // La lecture jusqu'au bout vérifie l'empreinte du fichier.
        let mut suivi = Suivi {
            lecture: &mut entree,
            fait,
        };
        std::io::copy(&mut suivi, &mut File::create(cible)?)?;
    }
    Ok(())
}

/// Compte ce qui est déplié.
struct Suivi<'a, R> {
    lecture: R,
    fait: &'a AtomicU64,
}

impl<R: Read> Read for Suivi<'_, R> {
    fn read(&mut self, tampon: &mut [u8]) -> std::io::Result<usize> {
        let lus = self.lecture.read(tampon)?;
        self.fait.fetch_add(lus as u64, Ordering::Relaxed);
        Ok(lus)
    }
}

/// Les morceaux, lus comme un seul fichier : rien n'est écrit deux fois sur le disque.
struct Morceaux {
    /// Chaque morceau, et la place où il commence dans l'ensemble.
    fichiers: Vec<(File, u64)>,
    total: u64,
    place: u64,
}

impl Morceaux {
    fn ouvrir(depot: &Path, paquet: &Paquet) -> std::io::Result<Self> {
        let mut fichiers = Vec::new();
        let mut total = 0;
        for rang in 1..=paquet.morceaux {
            let fichier = File::open(morceau(depot, rang))?;
            let octets = fichier.metadata()?.len();
            fichiers.push((fichier, total));
            total += octets;
        }
        if total != paquet.octets {
            return Err(std::io::Error::other(format!(
                "{total} bytes out of {}",
                paquet.octets
            )));
        }
        Ok(Self {
            fichiers,
            total,
            place: 0,
        })
    }
}

impl Read for Morceaux {
    fn read(&mut self, tampon: &mut [u8]) -> std::io::Result<usize> {
        let Some((fichier, debut)) = self
            .fichiers
            .iter_mut()
            .rfind(|(_, debut)| *debut <= self.place)
        else {
            return Ok(0);
        };
        fichier.seek(SeekFrom::Start(self.place - *debut))?;
        let lus = fichier.read(tampon)?;
        self.place += lus as u64;
        Ok(lus)
    }
}

impl Seek for Morceaux {
    fn seek(&mut self, vers: SeekFrom) -> std::io::Result<u64> {
        let place = match vers {
            SeekFrom::Start(place) => i128::from(place),
            SeekFrom::End(ecart) => i128::from(self.total) + i128::from(ecart),
            SeekFrom::Current(ecart) => i128::from(self.place) + i128::from(ecart),
        };
        self.place = u64::try_from(place)
            .map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
        Ok(self.place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write as _};

    /// Un paquet de trois fichiers, coupé en morceaux de quarante octets.
    fn envoyer(depot: &Path) -> Paquet {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let brut = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (nom, texte) in [
            ("index.html", "<h1>Aubépine</h1>"),
            ("images/le puits.txt", "le puits"),
            ("depot.json", "jamais lu"),
        ] {
            zip.start_file(nom, brut).unwrap();
            zip.write_all(texte.as_bytes()).unwrap();
        }
        let octets = zip.finish().unwrap().into_inner();
        for (rang, bloc) in octets.chunks(40).enumerate() {
            std::fs::write(morceau(depot, rang as u32 + 1), bloc).unwrap();
        }
        Paquet {
            morceaux: octets.len().div_ceil(40) as u32,
            octets: octets.len() as u64,
            deplie: 34,
        }
    }

    #[test]
    fn un_paquet_se_deplie_a_sa_place() {
        let dossier = tempfile::tempdir().unwrap();
        let depot = dossier.path();
        let paquet = envoyer(depot);
        assert!(paquet.morceaux > 3);
        assert_eq!(etat(depot, &paquet), Etat::ADeplier);
        let fait = AtomicU64::new(0);
        deplier(depot, &paquet, &fait).unwrap();
        assert_eq!(etat(depot, &paquet), Etat::Deplie);
        assert_eq!(
            std::fs::read_to_string(depot.join("index.html")).unwrap(),
            "<h1>Aubépine</h1>"
        );
        assert_eq!(
            std::fs::read_to_string(depot.join("images/le puits.txt")).unwrap(),
            "le puits"
        );
        assert!(
            !depot.join("depot.json").exists(),
            "la description du dépôt ne vient jamais du paquet"
        );
        assert!(!morceau(depot, 1).exists(), "les morceaux s'en vont");
        assert_eq!(fait.load(Ordering::Relaxed), 26);
    }

    #[test]
    fn un_paquet_incomplet_attend() {
        let dossier = tempfile::tempdir().unwrap();
        let depot = dossier.path();
        let paquet = envoyer(depot);
        std::fs::remove_file(morceau(depot, 2)).unwrap();
        let arrives = paquet.morceaux - 1;
        assert_eq!(etat(depot, &paquet), Etat::EnRoute { arrives });
    }

    #[test]
    fn un_paquet_abime_n_est_jamais_montre() {
        let dossier = tempfile::tempdir().unwrap();
        let depot = dossier.path();
        let paquet = envoyer(depot);
        // Un octet changé dans le texte de la page.
        let mut octets = std::fs::read(morceau(depot, 2)).unwrap();
        octets[2] ^= 1;
        std::fs::write(morceau(depot, 2), octets).unwrap();
        let erreur = deplier(depot, &paquet, &AtomicU64::new(0)).unwrap_err();
        assert!(erreur.contains("damaged"), "{erreur}");
        assert_eq!(etat(depot, &paquet), Etat::ADeplier);
        assert!(morceau(depot, 1).exists(), "les morceaux restent");
    }
}
