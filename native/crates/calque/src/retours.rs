//! Les avis de Kévin : un dossier par avis, avec son texte et ses photos.
//!
//! Calque les écrit à côté du sujet, dans `retours/<date>/retour.json`. Le texte à envoyer au fil dit
//! de quel dépôt il parle, où Kévin était dans le niveau ou ce qu'il regardait, et où sont les photos :
//! le fil sait les lire sur l'ordinateur.

use crate::depot::Genre;
use crate::temps;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::fs::File;
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};

const FICHIER: &str = "retour.json";
/// Ce que le niveau a écrit pendant la visite.
const JOURNAL: &str = "niveau.txt";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Avis {
    /// Il y a quelque chose à reprendre, ou une question.
    AReprendre,
    Bon,
}

/// Un endroit du niveau, là où était le joueur. En mètres, dans les axes du niveau.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Endroit {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// La direction de son regard, en degrés comme sur une boussole.
    pub cap: f64,
    /// Le lieu de la carte à côté de lui, s'il y en a un.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pres_de: String,
}

impl fmt::Display for Endroit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const VENTS: [&str; 8] = [
            "au nord",
            "au nord-est",
            "à l'est",
            "au sud-est",
            "au sud",
            "au sud-ouest",
            "à l'ouest",
            "au nord-ouest",
        ];
        if !self.pres_de.is_empty() {
            write!(f, "près de « {} », ", self.pres_de)?;
        }
        let vent = VENTS[(self.cap.rem_euclid(360.) / 45.).round() as usize % 8];
        // Un point, pas une virgule : ces nombres se recopient dans le niveau.
        write!(
            f,
            "x {:.1}, y {:.1}, z {:.1}, face {vent}",
            self.x, self.y, self.z
        )
    }
}

/// Ce qui était montré, quand ce n'est pas le niveau.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Devant {
    /// Son nom, si la vue montre plusieurs choses.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub titre: String,
    /// Où en était le film ou le morceau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondes: Option<f64>,
}

impl fmt::Display for Devant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let titre = format!("« {} »", self.titre);
        match (self.secondes.map(temps::moment), self.titre.is_empty()) {
            (Some(moment), true) => write!(f, "à {moment}"),
            (Some(moment), false) => write!(f, "à {moment} de {titre}"),
            (None, _) => f.write_str(&titre),
        }
    }
}

/// D'où un avis est donné, ou une photo prise. Les deux s'écrivent sans rien pour les distinguer : un
/// endroit du niveau a toujours ses mètres.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Ou {
    Niveau(Endroit),
    Devant(Devant),
}

impl Ou {
    /// Le même, sans le moment du film ou du morceau. `None` s'il ne reste rien à dire.
    pub fn sans_moment(self) -> Option<Self> {
        match self {
            Self::Devant(Devant { titre, .. }) => {
                (!titre.is_empty()).then_some(Self::Devant(Devant {
                    titre,
                    secondes: None,
                }))
            }
            niveau => Some(niveau),
        }
    }
}

impl fmt::Display for Ou {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Niveau(endroit) => endroit.fmt(f),
            Self::Devant(devant) => devant.fmt(f),
        }
    }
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
    /// Où il était en l'envoyant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ou: Option<Ou>,
    /// Où il était en prenant chaque photo.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ou_des_photos: BTreeMap<String, Ou>,
    /// Combien d'images par seconde le niveau montrait alors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub images_par_seconde: Option<u32>,
    /// Le nom du fichier où est ce que le niveau a écrit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub journal: Option<String>,
    #[serde(default)]
    pub date: String,
}

impl Retour {
    pub fn quand(&self) -> Option<Timestamp> {
        temps::lire(&self.date)
    }
}

/// Un avis à écrire. Les photos sont des images PNG déjà prêtes, chacune avec l'endroit où elle a été
/// prise.
#[derive(Clone, Debug)]
pub struct Nouveau {
    pub depot: String,
    pub fil: String,
    pub avis: Avis,
    pub texte: String,
    pub vue: Option<Genre>,
    pub photos: Vec<(Vec<u8>, Option<Ou>)>,
    pub ou: Option<Ou>,
    pub images_par_seconde: Option<u32>,
    /// Le journal du niveau dont il parle.
    pub journal: Option<PathBuf>,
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
    let mut ou_des_photos = BTreeMap::new();
    for (index, (image, ou)) in nouveau.photos.iter().enumerate() {
        let nom = format!("photo-{}.png", index + 1);
        std::fs::write(dossier.join(&nom), image)?;
        if let Some(ou) = ou {
            ou_des_photos.insert(nom.clone(), ou.clone());
        }
        photos.push(nom);
    }
    // Sans son journal, l'avis part quand même.
    let journal = nouveau.journal.as_ref().and_then(|journal| {
        copier_le_journal(journal, &dossier.join(JOURNAL))
            .inspect_err(|erreur| log::warn!("journal du niveau non joint : {erreur}"))
            .ok()?;
        Some(JOURNAL.to_string())
    });
    let retour = Retour {
        cle,
        dossier: dossier.clone(),
        depot: nouveau.depot.clone(),
        fil: nouveau.fil.clone(),
        avis: nouveau.avis,
        texte: nouveau.texte.trim().to_string(),
        vue: nouveau.vue,
        photos,
        ou: nouveau.ou.clone(),
        ou_des_photos,
        images_par_seconde: nouveau.images_par_seconde,
        journal,
        date: maintenant.to_string(),
    };
    let json = serde_json::to_string_pretty(&retour)?;
    let provisoire = dossier.join("retour.tmp");
    std::fs::write(&provisoire, json)?;
    std::fs::rename(provisoire, dossier.join(FICHIER))?;
    Ok(retour)
}

/// Copie ce que le niveau a écrit. D'un journal énorme, seulement le début, qui nomme la carte
/// graphique, et la fin.
fn copier_le_journal(de: &Path, vers: &Path) -> std::io::Result<()> {
    const PART: u64 = 512 << 10;
    let lu = File::open(de)?;
    let mut ecrit = File::create(vers)?;
    if lu.metadata()?.len() > 2 * PART {
        std::io::copy(&mut (&lu).take(PART), &mut ecrit)?;
        ecrit.write_all("\n[…]\n".as_bytes())?;
        (&lu).seek(SeekFrom::End(-(PART as i64)))?;
    }
    std::io::copy(&mut &lu, &mut ecrit)?;
    Ok(())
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
    if let Some(ou) = &retour.ou {
        let verbe = match (ou, retour.vue) {
            (Ou::Niveau(_), _) => "J'étais",
            (_, Some(Genre::Musique)) => "J'écoutais",
            _ => "Je regardais",
        };
        message.push_str(&format!("\n{verbe} {ou}."));
    }
    if let Some(images) = retour.images_par_seconde {
        message.push_str(&format!("\n{images} images par seconde."));
    }
    let fichiers: Vec<String> = retour
        .photos
        .iter()
        .map(|photo| match retour.ou_des_photos.get(photo) {
            Some(ou) => format!("{photo}, {ou}"),
            None => photo.clone(),
        })
        .chain(
            retour
                .journal
                .iter()
                .map(|journal| format!("{journal}, ce que le niveau a écrit")),
        )
        .collect();
    if !fichiers.is_empty() {
        message.push_str(&format!(
            "\nDans {} :\n- {}",
            retour.dossier.display(),
            fichiers.join("\n- ")
        ));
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
            photos: vec![(b"png".to_vec(), None); photos],
            ou: None,
            images_par_seconde: None,
            journal: None,
        }
    }

    fn endroit(cap: f64, pres_de: &str) -> Ou {
        Ou::Niveau(Endroit {
            x: 63.2,
            y: 25.,
            z: -44.04,
            cap,
            pres_de: pres_de.into(),
        })
    }

    fn devant(titre: &str, secondes: Option<f64>) -> Ou {
        Ou::Devant(Devant {
            titre: titre.into(),
            secondes,
        })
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
        assert!(message.ends_with("\n- photo-1.png)"));
        let bon = enregistrer(dossier.path(), &nouveau("", Avis::Bon, 0), quand).unwrap();
        assert!(en_message("Aubépine", "", &bon).starts_with("C'est bon pour moi.\n\n"));
    }

    #[test]
    fn un_avis_sur_un_niveau_dit_ou_l_on_etait() {
        let dossier = tempfile::tempdir().unwrap();
        let journal = dossier.path().join("niveau-qui-tourne.txt");
        std::fs::write(&journal, "Vulkan 1.3\nUne erreur.").unwrap();
        let mut nouveau = nouveau("Trop vide.", Avis::AReprendre, 0);
        nouveau.vue = Some(Genre::Jouer);
        nouveau.photos = vec![
            (b"un".to_vec(), Some(endroit(181., "Le phare"))),
            (b"deux".to_vec(), None),
        ];
        nouveau.ou = Some(endroit(-50., ""));
        nouveau.images_par_seconde = Some(58);
        nouveau.journal = Some(journal);
        let quand = temps::lire("2026-12-24T22:30:15Z").unwrap();
        let retour = enregistrer(dossier.path(), &nouveau, quand).unwrap();
        assert_eq!(lire(&retour.dossier).unwrap().unwrap(), retour);
        let garde = std::fs::read_to_string(retour.dossier.join("niveau.txt")).unwrap();
        assert_eq!(garde, "Vulkan 1.3\nUne erreur.");
        let message = en_message("Aubépine", "", &retour);
        let (_, details) = message.split_once("-world.\n").unwrap();
        let attendu = format!(
            "J'étais x 63.2, y 25.0, z -44.0, face au nord-ouest.\n\
             58 images par seconde.\n\
             Dans {} :\n\
             - photo-1.png, près de « Le phare », x 63.2, y 25.0, z -44.0, face au sud\n\
             - photo-2.png\n\
             - niveau.txt, ce que le niveau a écrit)",
            retour.dossier.display()
        );
        assert_eq!(details, attendu);
    }

    #[test]
    fn un_avis_sur_un_morceau_dit_lequel_et_a_quel_moment() {
        let dossier = tempfile::tempdir().unwrap();
        let mut nouveau = nouveau("Trop fort.", Avis::AReprendre, 0);
        nouveau.vue = Some(Genre::Musique);
        nouveau.photos = vec![
            (b"un".to_vec(), Some(devant("Le combat", Some(47.9)))),
            (b"deux".to_vec(), Some(devant("", Some(65.)))),
            (b"trois".to_vec(), Some(devant("Le village", None))),
        ];
        nouveau.ou = devant("Le combat", Some(90.)).sans_moment();
        let quand = temps::lire("2026-12-24T22:30:15Z").unwrap();
        let retour = enregistrer(dossier.path(), &nouveau, quand).unwrap();
        assert_eq!(lire(&retour.dossier).unwrap().unwrap(), retour);
        let message = en_message("Le son", "", &retour);
        let (_, details) = message.split_once("-world.\n").unwrap();
        let attendu = format!(
            "J'écoutais « Le combat ».\n\
             Dans {} :\n\
             - photo-1.png, à 0 min 47 de « Le combat »\n\
             - photo-2.png, à 1 min 05\n\
             - photo-3.png, « Le village »)",
            retour.dossier.display()
        );
        assert_eq!(details, attendu);
        // Seul dans sa vue, un morceau est déjà nommé par le dépôt.
        assert_eq!(devant("", Some(90.)).sans_moment(), None);
    }

    #[test]
    fn un_endroit_du_niveau_se_relit_comme_avant() {
        let ecrit = r#"{"x":63.2,"y":25.0,"z":-44.04,"cap":90.0,"pres_de":"Le phare"}"#;
        let lu: Ou = serde_json::from_str(ecrit).unwrap();
        assert_eq!(lu, endroit(90., "Le phare"));
        assert_eq!(serde_json::to_string(&lu).unwrap(), ecrit);
        let morceau = devant("Le combat", Some(47.3));
        let ecrit = serde_json::to_string(&morceau).unwrap();
        assert_eq!(ecrit, r#"{"titre":"Le combat","secondes":47.3}"#);
        assert_eq!(serde_json::from_str::<Ou>(&ecrit).unwrap(), morceau);
    }

    #[test]
    fn d_un_journal_enorme_on_garde_le_debut_et_la_fin() {
        let dossier = tempfile::tempdir().unwrap();
        let [de, vers] = ["de.txt", "vers.txt"].map(|nom| dossier.path().join(nom));
        let milieu = "Une erreur à chaque image.\n".repeat(80_000);
        std::fs::write(&de, format!("Vulkan 1.3\n{milieu}La fin.")).unwrap();
        copier_le_journal(&de, &vers).unwrap();
        let copie = String::from_utf8_lossy(&std::fs::read(&vers).unwrap()).into_owned();
        assert!(copie.starts_with("Vulkan 1.3\n") && copie.ends_with("La fin."));
        assert!(copie.contains("\n[…]\n") && copie.len() < 1_100_000);
    }
}
