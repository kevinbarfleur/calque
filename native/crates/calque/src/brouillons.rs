//! Les avis commencés avant la version 0.9, à reprendre.
//!
//! Un avis pas encore envoyé attendait à côté des réglages, dans `brouillons/<sujet>/<dépôt>/` : son texte,
//! ses photos, et ce qu'on avait répondu dans les pages. Une note, elle, s'écrit tout de suite à sa place.
//! Le premier Calque qui le sait en fait donc une note, et efface le dossier.

use crate::bibliotheque::{Bibliotheque, nom_de};
use crate::depot::Genre;
use crate::retours::{self, Ou, Reponse, Retour};
use jiff::Timestamp;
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

impl Garde {
    /// En fait une note : sur la page du dépôt si on y avait répondu, sinon sur sa première vue. `None` : ce
    /// dépôt n'est plus là.
    pub fn en_note(&self, biblio: &mut Bibliotheque) -> Option<std::io::Result<()>> {
        let (sujet, depot) = self.cle.split_once('/')?;
        let sujet = biblio.sujet_a_changer(sujet)?;
        let lu = sujet.depots.iter().find(|autre| autre.cle == depot)?;
        let vue = if self.reponses.is_empty() {
            lu.depot.premiere?
        } else {
            Genre::Page
        };
        let mut note = Retour::nouveau(depot, &lu.depot.fil, vue);
        note.ecrire_le_texte(&self.texte, None);
        note.reponses.clone_from(&self.reponses);
        let maintenant = Timestamp::now();
        let photos = |note: &mut Retour| -> std::io::Result<()> {
            for (chemin, ou) in &self.photos {
                let photo = retours::ranger_une_photo(&note.dossier, &std::fs::read(chemin)?)?;
                note.joindre(photo, ou.clone());
            }
            Ok(())
        };
        let faite = (note.poser(&sujet.dossier, maintenant))
            .and_then(|()| photos(&mut note))
            .and_then(|()| note.enregistrer(&sujet.dossier, maintenant));
        if faite.is_ok() {
            // Devant un avis déjà donné sur cette vue, qui reste tel quel dessous.
            sujet.retours.insert(0, note);
        } else if !note.cle.is_empty() {
            let _ = std::fs::remove_dir_all(&note.dossier);
        }
        Some(faite)
    }
}

pub fn racine() -> PathBuf {
    crate::reglages::dossier().join("brouillons")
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
                cle: format!("{}/{}", nom_de(&sujet), nom_de(&depot)),
                texte,
                reponses,
                photos,
            });
        }
    }
    gardes
}

/// Celui-ci est repris : il n'y a plus rien à garder. Le dossier de son sujet s'en va avec le dernier.
pub fn oublier(racine: &Path, cle: &str) {
    let dossier = racine.join(cle);
    let _ = std::fs::remove_dir_all(&dossier);
    for vide in dossier.ancestors().skip(1).take(2) {
        let _ = std::fs::remove_dir(vide);
    }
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
    use crate::bibliotheque;

    #[test]
    fn un_avis_commence_devient_une_note() {
        let ici = tempfile::tempdir().unwrap();
        let ecrire = |chemin: &str, contenu: &str| {
            let chemin = ici.path().join(chemin);
            std::fs::create_dir_all(chemin.parent().unwrap()).unwrap();
            std::fs::write(chemin, contenu).unwrap();
        };
        let depot = r#"{"sujet":"Aubépine","fil":"World","vues":[{"vue":"dessins","fichier":"a.png"},
            {"vue":"page","fichier":"a.html"}]}"#;
        for un in ["un", "deux"] {
            ecrire(&format!("livrables/aubepine/{un}/depot.json"), depot);
        }
        ecrire("brouillons/aubepine/un/avis.txt", "Trop bas.");
        ecrire("brouillons/aubepine/un/photo-01.png", "une image");
        ecrire(
            "brouillons/aubepine/un/photo-01.json",
            r#"{"titre":"Le crabe"}"#,
        );
        ecrire(
            "brouillons/aubepine/deux/reponses.json",
            r#"[{"question":"Quel camp ?","reponse":"Les archers","page":"a.html"}]"#,
        );
        ecrire(
            "brouillons/aubepine/parti/avis.txt",
            "Son dépôt n'est plus là.",
        );
        ecrire("brouillons/aubepine/vide/avis.txt", "");

        let racine = ici.path().join("brouillons");
        let mut biblio = bibliotheque::lire(&ici.path().join("livrables"));
        let gardes = relire(&racine);
        let cles: Vec<&str> = gardes.iter().map(|garde| garde.cle.as_str()).collect();
        assert_eq!(cles, ["aubepine/deux", "aubepine/parti", "aubepine/un"]);
        for garde in &gardes {
            match garde.en_note(&mut biblio) {
                Some(faite) => {
                    faite.unwrap();
                    oublier(&racine, &garde.cle);
                }
                None => assert_eq!(garde.cle, "aubepine/parti"),
            }
        }
        // Elles sont sur le disque, chacune sur sa vue.
        let relue = bibliotheque::lire(&ici.path().join("livrables"));
        assert_eq!(relue.sujets[0].retours, biblio.sujets[0].retours);
        let dessins = relue.sujets[0].note("un", Genre::Dessins).unwrap();
        assert_eq!(
            (dessins.texte.as_str(), dessins.photos.len()),
            ("Trop bas.", 1)
        );
        assert_eq!(
            dessins.ou_des_photos["photo-1.png"].to_string(),
            "« Le crabe »"
        );
        let page = relue.sujets[0].note("deux", Genre::Page).unwrap();
        assert_eq!(page.reponses[0].reponse, "Les archers");
        // Ce qui n'a pas pu être repris attend encore.
        assert_eq!(relire(&racine).len(), 1);
        assert!(!racine.join("aubepine/un").exists());
    }
}
