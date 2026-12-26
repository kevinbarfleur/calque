//! Les avis commencés, gardés d'une fois sur l'autre.
//!
//! Un dossier par avis, à côté des réglages : `brouillons/<sujet>/<dépôt>/`, avec son texte, ses photos,
//! et ce qu'on a répondu dans les pages. Fermer Calque, ou une panne, ne fait donc rien perdre. L'envoyer
//! efface le dossier.

use crate::retours::{Ou, Reponse};
use std::io::Write as _;
use std::path::{Path, PathBuf};

const TEXTE: &str = "avis.txt";
const REPONSES: &str = "reponses.json";

/// Un avis commencé, comme on l'a retrouvé.
#[derive(Clone, Debug, PartialEq)]
pub struct Garde {
    /// Le sujet et le dépôt, séparés par une barre.
    pub cle: String,
    pub texte: String,
    pub reponses: Vec<Reponse>,
    /// Chaque photo, et l'endroit où elle a été prise.
    pub photos: Vec<(PathBuf, Option<Ou>)>,
}

pub fn racine() -> PathBuf {
    crate::reglages::dossier().join("brouillons")
}

/// Écrit le texte. Un texte vide s'efface, et le dossier avec lui s'il n'y reste rien.
pub fn ecrire(racine: &Path, cle: &str, texte: &str) -> std::io::Result<()> {
    remplacer(&racine.join(cle), TEXTE, texte)
}

/// Écrit ce qu'on a répondu dans les pages.
pub fn ecrire_les_reponses(racine: &Path, cle: &str, reponses: &[Reponse]) -> std::io::Result<()> {
    let json = if reponses.is_empty() {
        String::new()
    } else {
        serde_json::to_string_pretty(reponses)?
    };
    remplacer(&racine.join(cle), REPONSES, &json)
}

fn remplacer(dossier: &Path, nom: &str, contenu: &str) -> std::io::Result<()> {
    if contenu.is_empty() {
        let _ = std::fs::remove_file(dossier.join(nom));
        ranger(dossier);
        return Ok(());
    }
    std::fs::create_dir_all(dossier)?;
    let provisoire = dossier.join(nom).with_extension("tmp");
    std::fs::write(&provisoire, contenu)?;
    std::fs::rename(provisoire, dossier.join(nom))
}

/// Écrit une photo à la première place libre, et rend son chemin. L'endroit où elle a été prise
/// s'écrit à côté, sous le même nom.
pub fn ajouter_une_photo(
    racine: &Path,
    cle: &str,
    png: &[u8],
    ou: Option<&Ou>,
) -> std::io::Result<PathBuf> {
    let dossier = racine.join(cle);
    std::fs::create_dir_all(&dossier)?;
    let mut rang = 1;
    loop {
        let chemin = dossier.join(format!("photo-{rang:02}.png"));
        match std::fs::File::create_new(&chemin) {
            Ok(mut fichier) => {
                fichier.write_all(png)?;
                if let Some(ou) = ou {
                    std::fs::write(chemin.with_extension("json"), serde_json::to_vec(ou)?)?;
                }
                return Ok(chemin);
            }
            Err(erreur) if erreur.kind() == std::io::ErrorKind::AlreadyExists => rang += 1,
            Err(erreur) => return Err(erreur),
        }
    }
}

pub fn retirer_une_photo(chemin: &Path) {
    let _ = std::fs::remove_file(chemin);
    let _ = std::fs::remove_file(chemin.with_extension("json"));
    if let Some(dossier) = chemin.parent() {
        ranger(dossier);
    }
}

/// L'avis est parti : il n'y a plus rien à garder.
pub fn oublier(racine: &Path, cle: &str) {
    let dossier = racine.join(cle);
    let _ = std::fs::remove_dir_all(&dossier);
    ranger(&dossier);
}

/// Enlève un dossier vide, et celui de son sujet. Un dossier qui contient quelque chose reste.
fn ranger(dossier: &Path) {
    let _ = std::fs::remove_dir(dossier);
    if let Some(sujet) = dossier.parent() {
        let _ = std::fs::remove_dir(sujet);
    }
}

/// Tous les avis commencés.
pub fn relire(racine: &Path) -> Vec<Garde> {
    let mut gardes = Vec::new();
    for sujet in dans(racine) {
        for depot in dans(&sujet) {
            let texte = std::fs::read_to_string(depot.join(TEXTE)).unwrap_or_default();
            let reponses: Vec<Reponse> = std::fs::read(depot.join(REPONSES))
                .ok()
                .and_then(|lu| serde_json::from_slice(&lu).ok())
                .unwrap_or_default();
            let photos: Vec<_> = dans(&depot)
                .into_iter()
                .filter(|chemin| chemin.extension().is_some_and(|fin| fin == "png"))
                .map(|chemin| {
                    let ou = std::fs::read(chemin.with_extension("json"))
                        .ok()
                        .and_then(|lu| serde_json::from_slice(&lu).ok());
                    (chemin, ou)
                })
                .collect();
            if texte.is_empty() && photos.is_empty() && reponses.is_empty() {
                continue;
            }
            gardes.push(Garde {
                cle: format!(
                    "{}/{}",
                    crate::bibliotheque::nom_de(&sujet),
                    crate::bibliotheque::nom_de(&depot)
                ),
                texte,
                reponses,
                photos,
            });
        }
    }
    gardes
}

/// Ce qu'il y a dans un dossier, dans l'ordre des noms.
fn dans(dossier: &Path) -> Vec<PathBuf> {
    let mut chemins: Vec<PathBuf> = std::fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entree| entree.path())
        .collect();
    chemins.sort();
    chemins
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::retours::Endroit;

    const CLE: &str = "aubepine/2026-12-24-2000-world";

    #[test]
    fn un_avis_commence_se_retrouve_avec_ses_photos() {
        let dossier = tempfile::tempdir().unwrap();
        let racine = dossier.path().join("brouillons");
        assert_eq!(relire(&racine), []);
        ecrire(&racine, CLE, "Trop b").unwrap();
        ecrire(&racine, CLE, "Trop bas.").unwrap();
        let ou = Ou::Niveau(Endroit {
            x: 63.2,
            y: 25.,
            z: Some(-44.),
            cap: Some(90.),
            pres_de: "Le phare".into(),
            ici: String::new(),
        });
        let premiere = ajouter_une_photo(&racine, CLE, b"un", Some(&ou)).unwrap();
        let seconde = ajouter_une_photo(&racine, CLE, b"deux", None).unwrap();
        assert_eq!(std::fs::read(&seconde).unwrap(), b"deux");
        let garde = Garde {
            cle: CLE.into(),
            texte: "Trop bas.".into(),
            reponses: Vec::new(),
            photos: vec![(premiere.clone(), Some(ou)), (seconde.clone(), None)],
        };
        assert_eq!(relire(&racine), [garde]);
        // La place d'une photo retirée resservira, sans écraser l'autre.
        retirer_une_photo(&premiere);
        assert_eq!(relire(&racine)[0].photos, [(seconde.clone(), None)]);
        let troisieme = ajouter_une_photo(&racine, CLE, b"trois", None).unwrap();
        assert_eq!(troisieme, premiere);
        assert_eq!(relire(&racine)[0].photos[0], (troisieme, None));
        assert_eq!(std::fs::read(&seconde).unwrap(), b"deux");
    }

    #[test]
    fn ce_qu_on_a_repondu_se_retrouve_aussi() {
        let dossier = tempfile::tempdir().unwrap();
        let racine = dossier.path().join("brouillons");
        let reponses = [Reponse {
            question: "Quel camp refaire ?".into(),
            reponse: "Les archers\nLe géant".into(),
            page: "bilan/été.html".into(),
            titre: String::new(),
        }];
        ecrire_les_reponses(&racine, CLE, &reponses).unwrap();
        // Sans texte ni photo, une réponse suffit à garder l'avis.
        ecrire(&racine, CLE, "").unwrap();
        let garde = Garde {
            cle: CLE.into(),
            texte: String::new(),
            reponses: reponses.to_vec(),
            photos: Vec::new(),
        };
        assert_eq!(relire(&racine), [garde]);
        ecrire(&racine, CLE, "Bien.").unwrap();
        ecrire_les_reponses(&racine, CLE, &[]).unwrap();
        assert_eq!(relire(&racine)[0].reponses, []);
        ecrire(&racine, CLE, "").unwrap();
        assert!(!racine.join("aubepine").exists());
    }

    #[test]
    fn un_avis_efface_ou_envoye_ne_laisse_rien() {
        let dossier = tempfile::tempdir().unwrap();
        let racine = dossier.path().join("brouillons");
        ecrire(&racine, CLE, "Trop bas.").unwrap();
        ecrire(&racine, CLE, "").unwrap();
        assert!(!racine.join("aubepine").exists());
        // Sans texte, une photo suffit à garder l'avis.
        let photo = ajouter_une_photo(&racine, CLE, b"un", None).unwrap();
        ecrire(&racine, CLE, "").unwrap();
        assert_eq!(relire(&racine).len(), 1);
        retirer_une_photo(&photo);
        assert!(!racine.join("aubepine").exists());
        ecrire(&racine, CLE, "Trop bas.").unwrap();
        ecrire(&racine, "aubepine/autre", "Bien.").unwrap();
        ajouter_une_photo(&racine, CLE, b"un", None).unwrap();
        oublier(&racine, CLE);
        assert_eq!(relire(&racine).len(), 1, "l'autre avis du sujet reste");
        oublier(&racine, "aubepine/autre");
        assert!(!racine.join("aubepine").exists());
    }
}
