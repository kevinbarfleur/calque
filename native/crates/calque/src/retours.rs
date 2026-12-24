//! Les avis de Kévin : un dossier par avis, avec son texte et ses photos.
//!
//! Calque les écrit à côté du sujet, dans `retours/<date>/retour.json`. Le texte à envoyer au fil dit
//! de quel dépôt il parle, et où sont les photos : le fil sait les lire sur l'ordinateur.

use crate::depot::Genre;
use crate::temps;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const FICHIER: &str = "retour.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Avis {
    /// Il y a quelque chose à reprendre, ou une question.
    AReprendre,
    Bon,
}

/// Un avis, comme il est écrit sur le disque.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Retour {
    /// Le nom de son dossier.
    #[serde(skip)]
    pub cle: String,
    #[serde(skip)]
    pub dossier: PathBuf,
    /// Le dépôt dont il parle.
    pub depot: String,
    pub fil: String,
    pub avis: Avis,
    #[serde(default)]
    pub texte: String,
    /// La vue ouverte quand il a été écrit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vue: Option<Genre>,
    #[serde(default)]
    pub photos: Vec<String>,
    #[serde(default)]
    pub date: String,
}

impl Retour {
    pub fn quand(&self) -> Option<Timestamp> {
        temps::lire(&self.date)
    }
}

/// Un avis à écrire. Les photos sont des images PNG déjà prêtes.
#[derive(Clone, Debug)]
pub struct Nouveau {
    pub depot: String,
    pub fil: String,
    pub avis: Avis,
    pub texte: String,
    pub vue: Option<Genre>,
    pub photos: Vec<Vec<u8>>,
}

/// Lit un avis. `None` : le dossier n'en contient pas, ou il est en train de s'écrire.
pub fn lire(dossier: &Path) -> Result<Option<Retour>, String> {
    let Ok(texte) = std::fs::read_to_string(dossier.join(FICHIER)) else {
        return Ok(None);
    };
    let mut retour: Retour = serde_json::from_str(texte.trim_start_matches('\u{feff}'))
        .map_err(|erreur| erreur.to_string())?;
    retour.cle = crate::bibliotheque::nom_de(dossier);
    retour.dossier = dossier.to_path_buf();
    Ok(Some(retour))
}

/// Écrit un avis dans le dossier du sujet. Le `retour.json` vient en dernier : tant qu'il n'est pas
/// là, l'avis n'existe pas.
pub fn enregistrer(
    sujet: &Path,
    nouveau: &Nouveau,
    maintenant: Timestamp,
) -> std::io::Result<Retour> {
    let racine = sujet.join(crate::bibliotheque::RETOURS);
    std::fs::create_dir_all(&racine)?;
    let base = temps::pour_un_nom(maintenant);
    let (cle, dossier) = (0..100)
        .map(|essai| match essai {
            0 => base.clone(),
            n => format!("{base}-{n:02}"),
        })
        .find_map(|cle| {
            let dossier = racine.join(&cle);
            std::fs::create_dir(&dossier).ok().map(|()| (cle, dossier))
        })
        .ok_or_else(|| std::io::Error::other("impossible de créer le dossier de l'avis"))?;
    let mut photos = Vec::new();
    for (index, image) in nouveau.photos.iter().enumerate() {
        let nom = format!("photo-{}.png", index + 1);
        std::fs::write(dossier.join(&nom), image)?;
        photos.push(nom);
    }
    let retour = Retour {
        cle,
        dossier: dossier.clone(),
        depot: nouveau.depot.clone(),
        fil: nouveau.fil.clone(),
        avis: nouveau.avis,
        texte: nouveau.texte.trim().to_string(),
        vue: nouveau.vue,
        photos,
        date: maintenant.to_string(),
    };
    let json = serde_json::to_string_pretty(&retour)?;
    let provisoire = dossier.join("retour.tmp");
    std::fs::write(&provisoire, json)?;
    std::fs::rename(provisoire, dossier.join(FICHIER))?;
    Ok(retour)
}

/// Le message à coller dans le fil : l'avis, puis de quoi il parle et où sont les photos.
pub fn en_message(sujet: &str, titre_du_depot: &str, retour: &Retour) -> String {
    let mut message = String::new();
    let texte = retour.texte.trim();
    match (retour.avis, texte.is_empty()) {
        (Avis::Bon, true) => message.push_str("C'est bon pour moi."),
        (Avis::Bon, false) => {
            message.push_str("C'est bon pour moi. ");
            message.push_str(texte);
        }
        (Avis::AReprendre, _) => message.push_str(texte),
    }
    message.push_str("\n\n(Depuis Calque : ");
    message.push_str(sujet);
    if let Some(vue) = retour.vue {
        message.push_str(", ");
        message.push_str(vue.nom());
    }
    if !titre_du_depot.is_empty() {
        message.push_str(&format!(", « {titre_du_depot} »"));
    }
    message.push_str(&format!(", dépôt {}.", retour.depot));
    match retour.photos.len() {
        0 => {}
        1 => message.push_str(&format!(
            " Une photo : {}",
            retour.dossier.join(&retour.photos[0]).display()
        )),
        n => message.push_str(&format!(" {n} photos dans {}", retour.dossier.display())),
    }
    message.push(')');
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nouveau(texte: &str, avis: Avis, photos: usize) -> Nouveau {
        Nouveau {
            depot: "2026-12-24-2000-world".into(),
            fil: "World".into(),
            avis,
            texte: texte.into(),
            vue: Some(Genre::Carte),
            photos: vec![b"png".to_vec(); photos],
        }
    }

    #[test]
    fn un_avis_s_ecrit_puis_se_relit() {
        let dossier = tempfile::tempdir().unwrap();
        let quand = temps::lire("2026-12-24T22:30:15Z").unwrap();
        let ecrit = enregistrer(
            dossier.path(),
            &nouveau(" Trop bas. ", Avis::AReprendre, 2),
            quand,
        )
        .unwrap();
        assert_eq!(ecrit.cle, "2026-12-24-223015");
        assert_eq!(ecrit.photos, ["photo-1.png", "photo-2.png"]);
        assert!(ecrit.dossier.join("photo-2.png").is_file());
        let relu = lire(&ecrit.dossier).unwrap().unwrap();
        assert_eq!(relu, ecrit);
        assert_eq!(relu.texte, "Trop bas.");
        // Un second avis dans la même seconde garde sa place.
        let second = enregistrer(
            dossier.path(),
            &nouveau("Et trop loin.", Avis::Bon, 0),
            quand,
        );
        assert_eq!(second.unwrap().cle, "2026-12-24-223015-01");
    }

    #[test]
    fn un_dossier_sans_avis_ne_dit_rien() {
        let dossier = tempfile::tempdir().unwrap();
        assert_eq!(lire(dossier.path()).unwrap(), None);
        std::fs::write(dossier.path().join(FICHIER), "{").unwrap();
        assert!(lire(dossier.path()).is_err());
    }

    #[test]
    fn le_message_dit_de_quoi_il_parle() {
        let dossier = tempfile::tempdir().unwrap();
        let quand = temps::lire("2026-12-24T22:30:15Z").unwrap();
        let retour = enregistrer(
            dossier.path(),
            &nouveau("Trop bas.", Avis::AReprendre, 1),
            quand,
        )
        .unwrap();
        let message = en_message("Aubépine", "Le plan", &retour);
        assert!(message.starts_with("Trop bas.\n\n(Depuis Calque : Aubépine, Carte, « Le plan »"));
        assert!(message.contains("dépôt 2026-12-24-2000-world."));
        assert!(message.contains("photo-1.png"));
        let bon = enregistrer(dossier.path(), &nouveau("", Avis::Bon, 0), quand).unwrap();
        assert!(en_message("Aubépine", "", &bon).starts_with("C'est bon pour moi.\n\n"));
    }
}
