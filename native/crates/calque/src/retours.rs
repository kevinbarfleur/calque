//! Les notes : un dossier par note, avec son texte et ses photos.
//!
//! Calque les écrit à côté du sujet, dans `retours/<date>/retour.json`, pendant qu'on les tape. Rien ne
//! part nulle part : une note reste accrochée à la vue qu'on regardait, et un agent vient la lire quand
//! on le lui demande. Elle retient toute seule d'où chaque ligne et chaque photo ont été prises.
//!
//! Avant la version 1.0, c'étaient des avis, envoyés un par un. Leur fichier est le même : ils se
//! relisent, et le dernier donné sur une vue devient sa note.

use crate::depot::Genre;
use crate::temps;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::fs::File;
use std::io::{ErrorKind, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};

const FICHIER: &str = "retour.json";
/// Son nom, le temps de s'écrire.
const PROVISOIRE: &str = "retour.tmp";
/// Ce que le jeu a écrit pendant qu'on y jouait.
const JOURNAL: &str = "niveau.txt";

/// Ce que la note dit de ce qu'elle regarde.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Avis {
    /// Il y a quelque chose à reprendre, ou une question.
    #[default]
    AReprendre,
    Bon,
}

/// Un endroit du niveau, là où était le joueur. En mètres, dans les axes du niveau.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Endroit {
    pub x: f64,
    pub y: f64,
    /// Absent d'un jeu en 2D, comme le regard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<f64>,
    /// La direction de son regard, en degrés comme sur une boussole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap: Option<f64>,
    /// Le lieu de la carte à côté de lui, s'il y en a un.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pres_de: String,
    /// Où il en était, si le jeu le dit aussi dans ses mots.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ici: String,
}

impl fmt::Display for Endroit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const VENTS: [&str; 8] = [
            "north",
            "north-east",
            "east",
            "south-east",
            "south",
            "south-west",
            "west",
            "north-west",
        ];
        if !self.pres_de.is_empty() {
            write!(f, "near “{}”, ", self.pres_de)?;
        }
        // Un point, pas une virgule : ces nombres se recopient dans le niveau.
        write!(f, "x {:.1}, y {:.1}", self.x, self.y)?;
        if let Some(z) = self.z {
            write!(f, ", z {z:.1}")?;
        }
        if let Some(cap) = self.cap {
            let vent = VENTS[(cap.rem_euclid(360.) / 45.).round() as usize % 8];
            write!(f, ", facing {vent}")?;
        }
        if !self.ici.is_empty() {
            write!(f, ", “{}”", self.ici)?;
        }
        Ok(())
    }
}

/// Où en était un jeu sans joueur à suivre, dans ses mots : « combat 2, graine 42 ».
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Etape {
    pub ici: String,
}

impl fmt::Display for Etape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "“{}”", self.ici)
    }
}

/// Ce qui était montré, quand ce n'est pas le jeu.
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
        let titre = format!("“{}”", self.titre);
        match (self.secondes.map(temps::moment), self.titre.is_empty()) {
            (Some(moment), true) => write!(f, "at {moment}"),
            (Some(moment), false) => write!(f, "at {moment} of {titre}"),
            (None, _) => f.write_str(&titre),
        }
    }
}

/// D'où une ligne est écrite, ou une photo prise. Rien ne les distingue dans le fichier que leurs champs :
/// un endroit a toujours ses x et y, une étape toujours ses mots.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Ou {
    Niveau(Endroit),
    Jeu(Etape),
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
            jeu => Some(jeu),
        }
    }

    /// Le même endroit, à un pas et un coup d'œil près : ce qu'on y écrit se lit d'un bloc.
    fn est_le_meme(&self, autre: &Self) -> bool {
        let (Self::Niveau(un), Self::Niveau(deux)) = (self, autre) else {
            return self == autre;
        };
        // En mètres dans un niveau, en pixels dans un jeu en 2D.
        let (ecart, pas) = match (un.z, deux.z) {
            (Some(z), Some(autre)) => (z - autre, 2.),
            (None, None) => (0., 48.),
            _ => return false,
        };
        let regard = match (un.cap, deux.cap) {
            (Some(cap), Some(autre)) => (cap - autre + 180.).rem_euclid(360.) - 180.,
            _ => 0.,
        };
        (un.x - deux.x).hypot(un.y - deux.y).hypot(ecart) < pas
            && regard.abs() < 45.
            && (&un.pres_de, &un.ici) == (&deux.pres_de, &deux.ici)
    }

    /// Ce qui annonce les lignes écrites là.
    fn en_tete(&self) -> String {
        match self {
            Self::Niveau(endroit) if endroit.pres_de.is_empty() => format!("At {endroit}:"),
            Self::Niveau(endroit) => format!("N{}:", &endroit.to_string()[1..]),
            Self::Jeu(etape) => format!("The game said {etape}:"),
            Self::Devant(devant) => format!("{devant}:"),
        }
    }
}

impl fmt::Display for Ou {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Niveau(endroit) => endroit.fmt(f),
            Self::Jeu(etape) => etape.fmt(f),
            Self::Devant(devant) => devant.fmt(f),
        }
    }
}

/// Une question posée dans une page, et ce qu'on y a répondu : mot pour mot ce qu'on a lu et touché.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Reponse {
    pub question: String,
    /// Une ligne par chose choisie.
    pub reponse: String,
    /// Le fichier de la page, dans le dépôt.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub page: String,
    /// Le nom de la page, si la vue en montre plusieurs.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub titre: String,
}

impl Reponse {
    /// La question, et dans quelle page si ça ne se devine pas.
    pub fn intitule(&self) -> String {
        if self.titre.is_empty() {
            self.question.clone()
        } else {
            format!("{} ({})", self.question, self.titre)
        }
    }
}

/// Ce qu'on a écrit sur un bloc d'une page : un paragraphe, une image, une ligne de tableau.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bloc {
    /// Mot pour mot ce qui a été tapé.
    #[serde(default)]
    pub texte: String,
    /// Le début de ce que dit le bloc.
    #[serde(default)]
    pub extrait: String,
    /// Le titre sous lequel il est.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub section: String,
    /// Le fichier de la page, dans le dépôt.
    #[serde(default)]
    pub page: String,
    /// Le nom de la page, si la vue en montre plusieurs.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub titre: String,
    /// Où il est dans la page, comme l'écrit une feuille de style.
    #[serde(default)]
    pub ancre: String,
    /// Sa place dans la page, pour garder les notes dans l'ordre où on la lit.
    #[serde(default)]
    pub rang: usize,
}

impl Bloc {
    pub fn est_le_meme(&self, autre: &Self) -> bool {
        self.page == autre.page && self.ancre == autre.ancre
    }

    /// « On “Le début du bloc”, in “La section” (Le bilan): »
    fn en_tete(&self) -> String {
        let section = if self.section.is_empty() || self.section == self.extrait {
            String::new()
        } else {
            format!(", in “{}”", self.section)
        };
        let page = if self.titre.is_empty() {
            String::new()
        } else {
            format!(" ({})", self.titre)
        };
        format!("On “{}”{section}{page}:", self.extrait)
    }
}

/// Une note, comme elle est écrite sur le disque.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Retour {
    /// Le nom de son dossier. Vide tant qu'elle n'en a pas.
    #[serde(skip)]
    pub cle: String,
    #[serde(skip)]
    pub dossier: PathBuf,
    /// Le dépôt dont elle parle.
    pub depot: String,
    pub fil: String,
    pub avis: Avis,
    /// Mot pour mot ce qui a été tapé.
    #[serde(default)]
    pub texte: String,
    /// Ce qu'on a répondu dans les pages du dépôt.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reponses: Vec<Reponse>,
    /// Ce qu'on a écrit sur des blocs de ces pages, dans l'ordre où on les lit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocs: Vec<Bloc>,
    /// La vue à laquelle elle est accrochée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vue: Option<Genre>,
    #[serde(default)]
    pub photos: Vec<String>,
    /// D'où toutes ses lignes ont été écrites, si c'est du même endroit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ou: Option<Ou>,
    /// Sinon, d'où chacune l'a été. La première ligne a le numéro 1.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ou_des_lignes: BTreeMap<usize, Ou>,
    /// D'où chaque photo a été prise.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ou_des_photos: BTreeMap<String, Ou>,
    /// Combien d'images par seconde le jeu montrait alors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub images_par_seconde: Option<u32>,
    /// Le nom du fichier où est ce que le jeu a écrit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub journal: Option<String>,
    /// Son dernier changement.
    #[serde(default)]
    pub date: String,
}

impl Retour {
    /// Une note vide, sur la vue d'un dépôt. Elle n'est pas encore sur le disque.
    pub fn nouveau(depot: &str, fil: &str, vue: Genre) -> Self {
        Self {
            depot: depot.into(),
            fil: fil.into(),
            vue: Some(vue),
            ..Self::default()
        }
    }

    pub fn quand(&self) -> Option<Timestamp> {
        temps::lire(&self.date)
    }

    /// Il y a quelque chose à y lire, à part « C'est bon ».
    pub fn dit_quelque_chose(&self) -> bool {
        !self.texte.trim().is_empty()
            || !self.photos.is_empty()
            || !self.reponses.is_empty()
            || !self.blocs.is_empty()
    }

    /// Elle ne dit rien : elle ne compte pour personne.
    pub fn est_vide(&self) -> bool {
        self.avis != Avis::Bon && !self.dit_quelque_chose()
    }

    /// Écrit sur un bloc. Sans texte, il n'y a plus rien à en dire. `rang_de` donne la place d'une page.
    pub fn annoter(&mut self, bloc: &Bloc, texte: &str, rang_de: impl Fn(&str) -> usize) {
        let vide = texte.trim().is_empty();
        match self.blocs.iter().position(|autre| autre.est_le_meme(bloc)) {
            Some(rang) if vide => {
                self.blocs.remove(rang);
            }
            Some(rang) => self.blocs[rang].texte = texte.to_string(),
            None if vide => {}
            None => self.blocs.push(Bloc {
                texte: texte.to_string(),
                ..bloc.clone()
            }),
        }
        ranger_les_blocs(&mut self.blocs, rang_de);
    }

    /// Ses lignes, et d'où chacune a été écrite.
    fn lignes(&self) -> Vec<(&str, Option<&Ou>)> {
        let partout = self.ou.as_ref().filter(|_| self.ou_des_lignes.is_empty());
        self.texte
            .split('\n')
            .enumerate()
            .map(|(rang, ligne)| (ligne, self.ou_des_lignes.get(&(rang + 1)).or(partout)))
            .collect()
    }

    /// Change son texte. Une ligne commencée maintenant retient qu'on était `ici` ; une ligne qu'on
    /// corrige garde l'endroit où elle a été écrite.
    pub fn ecrire_le_texte(&mut self, texte: &str, ici: Option<&Ou>) {
        let avant = self.lignes();
        let apres: Vec<&str> = texte.split('\n').collect();
        let pareilles =
            |(ancienne, nouvelle): &(&(&str, Option<&Ou>), &&str)| ancienne.0 == **nouvelle;
        let debut = avant.iter().zip(&apres).take_while(pareilles).count();
        let fin = (avant[debut..].iter().rev().zip(apres[debut..].iter().rev()))
            .take_while(pareilles)
            .count();
        let changees = &avant[debut..avant.len() - fin];
        let mut ou: Vec<Option<Ou>> = Vec::with_capacity(apres.len());
        for (rang, ligne) in apres.iter().enumerate() {
            let endroit = if ligne.trim().is_empty() {
                None
            } else if rang < debut {
                avant[rang].1.cloned()
            } else if rang >= apres.len() - fin {
                avant[avant.len() - (apres.len() - rang)].1.cloned()
            } else if let Some((_, endroit)) = changees
                .iter()
                .find(|(ancienne, _)| vient_de(ligne, ancienne))
            {
                endroit.cloned()
            } else {
                // À un pas de la ligne du dessus, c'est encore là.
                let dessus = ou.iter().rev().flatten().next();
                match (dessus, ici) {
                    (Some(dessus), Some(ici)) if dessus.est_le_meme(ici) => Some(dessus.clone()),
                    _ => ici.cloned(),
                }
            };
            ou.push(endroit);
        }
        let ecrites: Vec<(usize, Option<Ou>)> = (ou.into_iter().enumerate())
            .filter(|(rang, _)| !apres[*rang].trim().is_empty())
            .collect();
        let un_seul = ecrites.windows(2).all(|deux| deux[0].1 == deux[1].1);
        (self.ou, self.ou_des_lignes) = if un_seul {
            let premier = ecrites.into_iter().next();
            (premier.and_then(|(_, ou)| ou), BTreeMap::new())
        } else {
            let lignes = ecrites
                .into_iter()
                .filter_map(|(rang, ou)| Some((rang + 1, ou?)));
            (None, lignes.collect())
        };
        self.texte = texte.to_string();
    }

    /// Lui donne son dossier, à côté du sujet, si elle n'en a pas.
    pub fn poser(&mut self, sujet: &Path, maintenant: Timestamp) -> std::io::Result<()> {
        if !self.cle.is_empty() && self.dossier.is_dir() {
            return Ok(());
        }
        let racine = sujet.join(crate::bibliotheque::RETOURS);
        std::fs::create_dir_all(&racine)?;
        let base = temps::pour_un_nom(maintenant);
        (self.cle, self.dossier) = (0..100)
            .map(|essai| match essai {
                0 => base.clone(),
                n => format!("{base}-{n:02}"),
            })
            .find_map(|cle| {
                let dossier = racine.join(&cle);
                std::fs::create_dir(&dossier).ok().map(|()| (cle, dossier))
            })
            .ok_or_else(|| std::io::Error::other("could not create the note's folder"))?;
        Ok(())
    }

    /// L'écrit sur le disque. `retour.json` arrive d'un coup : personne n'en lit la moitié.
    pub fn enregistrer(&mut self, sujet: &Path, maintenant: Timestamp) -> std::io::Result<()> {
        self.poser(sujet, maintenant)?;
        self.date = maintenant.to_string();
        let provisoire = self.dossier.join(PROVISOIRE);
        std::fs::write(&provisoire, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(provisoire, self.dossier.join(FICHIER))
    }

    /// Enlève son dossier du disque. Un fichier que Calque n'y a pas mis reste, et le dossier avec lui.
    pub fn effacer(&self) -> std::io::Result<()> {
        if self.cle.is_empty() {
            return Ok(());
        }
        let ici = |nom: &str| self.dossier.join(nom);
        for nom in [FICHIER, JOURNAL, PROVISOIRE] {
            match std::fs::remove_file(ici(nom)) {
                Err(erreur) if erreur.kind() != ErrorKind::NotFound => return Err(erreur),
                _ => {}
            }
        }
        let _ = std::fs::remove_dir(&self.dossier);
        Ok(())
    }

    /// Ajoute une photo déjà rangée dans son dossier.
    pub fn joindre(&mut self, photo: String, ou: Option<Ou>) {
        if let Some(ou) = ou {
            self.ou_des_photos.insert(photo.clone(), ou);
        }
        self.photos.push(photo);
    }

    pub fn retirer_la_photo(&mut self, photo: &str) {
        self.photos.retain(|autre| autre != photo);
        self.ou_des_photos.remove(photo);
        if let Err(erreur) = std::fs::remove_file(self.dossier.join(photo)) {
            log::warn!("{photo} stays in {}: {erreur}", self.dossier.display());
        }
    }

    /// Joint ce que le jeu a écrit. Sans lui, la note vaut quand même.
    pub fn joindre_le_journal(&mut self, journal: &Path) {
        match copier_le_journal(journal, &self.dossier.join(JOURNAL)) {
            Ok(()) => self.journal = Some(JOURNAL.into()),
            Err(erreur) => log::warn!("game log not attached: {erreur}"),
        }
    }

    /// Ce qu'un agent en lit : « C'est bon », les réponses données dans les pages, ce qui est écrit et
    /// d'où, puis les fichiers.
    pub fn en_clair(&self) -> String {
        let bon = (self.avis == Avis::Bon).then(|| "All good for me.".to_string());
        let reponses = self.reponses.iter().map(|dite| {
            let reponse = dite.reponse.replace('\n', "\n→ ");
            format!("{}\n→ {reponse}", dite.intitule())
        });
        let blocs =
            (self.blocs.iter()).map(|bloc| format!("{}\n{}", bloc.en_tete(), bloc.texte.trim()));
        let cadence = (self.images_par_seconde)
            .map(|images| format!("The game was running at {images} frames per second."));
        let parts: Vec<String> = bon
            .into_iter()
            .chain(reponses)
            .chain(blocs)
            .chain(self.paragraphes())
            .chain(cadence)
            .chain(self.fichiers())
            .collect();
        parts.join("\n\n")
    }

    /// Le texte, un paragraphe par endroit.
    fn paragraphes(&self) -> Vec<String> {
        let mut parts: Vec<(Option<&Ou>, Vec<&str>)> = Vec::new();
        for (ligne, ou) in self.lignes() {
            match parts.last_mut() {
                // Une ligne vide ne change pas d'endroit.
                Some((dernier, lignes)) if *dernier == ou || ligne.trim().is_empty() => {
                    lignes.push(ligne);
                }
                _ => parts.push((ou, vec![ligne])),
            }
        }
        let mut dans_le_jeu = false;
        (parts.into_iter())
            .filter_map(|(ou, lignes)| {
                let texte = lignes.join("\n").trim().to_string();
                if texte.is_empty() {
                    return None;
                }
                let en_tete = match ou {
                    Some(ou) => ou.en_tete(),
                    // Après un endroit du jeu, il faut dire qu'on n'y est plus.
                    None if dans_le_jeu => "Outside the game:".into(),
                    None => return Some(texte),
                };
                dans_le_jeu = true;
                Some(format!("{en_tete}\n{texte}"))
            })
            .collect()
    }

    fn fichiers(&self) -> Option<String> {
        let photos = self
            .photos
            .iter()
            .map(|photo| match self.ou_des_photos.get(photo) {
                Some(ou) => format!("- {photo}, {ou}"),
                None => format!("- {photo}"),
            });
        let journal = (self.journal.iter()).map(|nom| format!("- {nom}, what the game wrote"));
        let fichiers: Vec<String> = photos.chain(journal).collect();
        (!fichiers.is_empty())
            .then(|| format!("In {}:\n{}", self.dossier.display(), fichiers.join("\n")))
    }
}

/// Les blocs dans l'ordre où on les lit : page après page, de haut en bas.
pub fn ranger_les_blocs(blocs: &mut [Bloc], rang_de: impl Fn(&str) -> usize) {
    blocs.sort_by_key(|bloc| (rang_de(&bloc.page), bloc.rang));
}

/// La ligne vient d'une ancienne, corrigée ou coupée : au moins la moitié de ses lettres y étaient déjà,
/// au début ou à la fin.
fn vient_de(ligne: &str, ancienne: &str) -> bool {
    let [ligne, ancienne] = [ligne, ancienne].map(|texte| texte.chars().collect::<Vec<char>>());
    let debut = ligne
        .iter()
        .zip(&ancienne)
        .take_while(|(a, b)| a == b)
        .count();
    let fin = (ligne[debut..]
        .iter()
        .rev()
        .zip(ancienne[debut..].iter().rev()))
    .take_while(|(a, b)| a == b)
    .count();
    2 * (debut + fin) >= ligne.len()
}

/// Lit une note. `None` : le dossier n'en contient pas, ou elle est en train de s'écrire.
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

/// Range une photo PNG dans le dossier d'une note, sous le premier nom libre, et rend ce nom.
pub fn ranger_une_photo(dossier: &Path, image: &[u8]) -> std::io::Result<String> {
    for rang in 1.. {
        let nom = format!("photo-{rang}.png");
        match File::create_new(dossier.join(&nom)) {
            Ok(mut fichier) => return fichier.write_all(image).map(|()| nom),
            Err(erreur) if erreur.kind() == ErrorKind::AlreadyExists => {}
            Err(erreur) => return Err(erreur),
        }
    }
    unreachable!("il y a toujours un nom libre")
}

/// Copie ce que le jeu a écrit. D'un journal énorme, seulement le début, qui nomme la carte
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

/// Une note déjà écrite, pour les essais.
#[cfg(test)]
pub fn d_essai(
    sujet: &Path,
    depot: &str,
    vue: Genre,
    avis: Avis,
    texte: &str,
    quand: &str,
) -> Retour {
    let mut note = Retour::nouveau(depot, "World", vue);
    note.avis = avis;
    note.ecrire_le_texte(texte, None);
    note.enregistrer(sujet, temps::lire(quand).unwrap())
        .unwrap();
    note
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEPOT: &str = "2026-12-24-2000-world";
    const QUAND: &str = "2026-12-24T22:30:15Z";

    fn quand(texte: &str) -> Timestamp {
        temps::lire(texte).unwrap()
    }

    fn note(vue: Genre, texte: &str) -> Retour {
        let mut note = Retour::nouveau(DEPOT, "World", vue);
        note.ecrire_le_texte(texte, None);
        note
    }

    fn endroit(cap: f64, pres_de: &str) -> Ou {
        Ou::Niveau(Endroit {
            x: 63.2,
            y: 25.,
            z: Some(-44.04),
            cap: Some(cap),
            pres_de: pres_de.into(),
            ici: String::new(),
        })
    }

    fn devant(titre: &str, secondes: Option<f64>) -> Ou {
        Ou::Devant(Devant {
            titre: titre.into(),
            secondes,
        })
    }

    #[test]
    fn une_note_se_recrit_au_meme_endroit() {
        let dossier = tempfile::tempdir().unwrap();
        let mut ecrite = note(Genre::Carte, "Trop bas. ");
        ecrite.enregistrer(dossier.path(), quand(QUAND)).unwrap();
        assert_eq!(ecrite.cle, "2026-12-24-223015");
        for image in ["un", "deux"] {
            let nom = ranger_une_photo(&ecrite.dossier, image.as_bytes()).unwrap();
            ecrite.joindre(nom, None);
        }
        assert_eq!(ecrite.photos, ["photo-1.png", "photo-2.png"]);
        ecrite.ecrire_le_texte("Trop bas. Et loin.", None);
        ecrite
            .enregistrer(dossier.path(), quand("2026-12-24T23:00:00Z"))
            .unwrap();
        let relue = lire(&ecrite.dossier).unwrap().unwrap();
        assert_eq!(relue, ecrite);
        assert_eq!(relue.cle, "2026-12-24-223015", "son dossier garde son nom");
        assert_eq!(relue.quand(), Some(quand("2026-12-24T23:00:00Z")));
        // Ce qu'on tape se garde tel quel : l'espace de la fin est peut-être celui de la suite.
        let espace = note(Genre::Carte, "Trop bas. ");
        assert_eq!(espace.texte, "Trop bas. ");

        // Une photo retirée libère son nom, sans déranger l'autre.
        ecrite.retirer_la_photo("photo-1.png");
        assert_eq!(ecrite.photos, ["photo-2.png"]);
        assert!(!ecrite.dossier.join("photo-1.png").exists());
        assert_eq!(
            ranger_une_photo(&ecrite.dossier, b"trois").unwrap(),
            "photo-1.png"
        );

        // Une seconde note, dans la même seconde, a son dossier à elle.
        let mut seconde = note(Genre::Fiche, "Et trop long.");
        seconde.enregistrer(dossier.path(), quand(QUAND)).unwrap();
        assert_eq!(seconde.cle, "2026-12-24-223015-01");
    }

    #[test]
    fn un_dossier_sans_note_ne_dit_rien() {
        let dossier = tempfile::tempdir().unwrap();
        assert_eq!(lire(dossier.path()).unwrap(), None);
        std::fs::write(dossier.path().join(FICHIER), "{").unwrap();
        assert!(lire(dossier.path()).is_err());
    }

    #[test]
    fn une_note_vide_ne_compte_pas() {
        let mut note = note(Genre::Carte, " \n ");
        assert!(note.est_vide());
        note.avis = Avis::Bon;
        assert!(!note.est_vide() && !note.dit_quelque_chose());
        note.avis = Avis::AReprendre;
        note.joindre("photo-1.png".into(), None);
        assert!(!note.est_vide() && note.dit_quelque_chose());
    }

    #[test]
    fn un_avis_d_avant_se_relit_comme_une_note() {
        let dossier = tempfile::tempdir().unwrap();
        let ecrit = r#"{ "depot": "2026-12-24-2000-world", "fil": "World", "avis": "a-reprendre",
            "texte": "Trop rond.\nEt trop petit.", "vue": "dessins", "photos": ["photo-1.png"],
            "ou": { "titre": "Le crabe" }, "date": "2026-12-24T22:30:15Z" }"#;
        std::fs::write(dossier.path().join(FICHIER), ecrit).unwrap();
        let mut note = lire(dossier.path()).unwrap().unwrap();
        assert!(
            note.en_clair()
                .starts_with("“Le crabe”:\nTrop rond.\nEt trop petit.\n\nIn ")
        );
        // On la continue devant un autre dessin : ce qui était écrit garde le sien.
        note.ecrire_le_texte(
            "Trop rond.\nEt trop petit.\nMieux.",
            Some(&devant("La taupe", None)),
        );
        assert_eq!(note.ou, None);
        let lignes: Vec<(usize, String)> = (note.ou_des_lignes.iter())
            .map(|(ligne, ou)| (*ligne, ou.to_string()))
            .collect();
        let crabe = "“Le crabe”".to_string();
        assert_eq!(
            lignes,
            [(1, crabe.clone()), (2, crabe), (3, "“La taupe”".into())]
        );
    }

    #[test]
    fn chaque_ligne_garde_l_endroit_ou_elle_a_ete_ecrite() {
        let [crabe, taupe] = ["Le crabe", "La taupe"].map(|titre| devant(titre, None));
        let mut note = note(Genre::Dessins, "");
        let ou = |note: &Retour| -> Vec<String> {
            (note.lignes().iter())
                .map(|(ligne, ou)| match ou {
                    Some(Ou::Devant(devant)) => format!("{ligne}|{}", devant.titre),
                    _ => format!("{ligne}|"),
                })
                .collect()
        };
        // Tapée lettre à lettre, la première ligne reste celle du crabe.
        for texte in ["T", "Tr", "Trop", "Trop rond"] {
            note.ecrire_le_texte(texte, Some(&crabe));
        }
        assert_eq!(
            (note.ou.as_ref(), note.ou_des_lignes.len()),
            (Some(&crabe), 0)
        );
        for texte in ["Trop rond\n", "Trop rond\nO", "Trop rond\nOn la garde"] {
            note.ecrire_le_texte(texte, Some(&taupe));
        }
        assert_eq!(ou(&note), ["Trop rond|Le crabe", "On la garde|La taupe"]);
        // Corriger la première depuis la taupe ne la déplace pas, la couper en deux non plus.
        note.ecrire_le_texte("Bien trop rond\nOn la garde", Some(&taupe));
        note.ecrire_le_texte("Bien trop\n rond\nOn la garde", Some(&taupe));
        assert_eq!(
            ou(&note),
            [
                "Bien trop|Le crabe",
                " rond|Le crabe",
                "On la garde|La taupe"
            ]
        );
        // Une ligne glissée entre deux autres est d'ici.
        note.ecrire_le_texte("Bien trop\n rond\nEt vert\nOn la garde", Some(&taupe));
        assert_eq!(ou(&note)[2], "Et vert|La taupe");
        // Tout effacer puis récrire repart de zéro.
        note.ecrire_le_texte("", Some(&taupe));
        assert_eq!((note.ou.clone(), note.ou_des_lignes.len()), (None, 0));
        note.ecrire_le_texte("Rien à dire", Some(&taupe));
        assert_eq!(note.ou, Some(taupe));
    }

    #[test]
    fn a_un_pas_pres_c_est_le_meme_endroit() {
        let ici = |x: f64, cap: f64| {
            Ou::Niveau(Endroit {
                x,
                y: 25.,
                z: Some(3.),
                cap: Some(cap),
                ..Endroit::default()
            })
        };
        let mut note = note(Genre::Jouer, "");
        note.ecrire_le_texte("Un", Some(&ici(10., 350.)));
        note.ecrire_le_texte("Un\nDeux", Some(&ici(11.2, 10.)));
        assert_eq!(
            note.ou,
            Some(ici(10., 350.)),
            "un pas et un coup d'œil plus loin"
        );
        note.ecrire_le_texte("Un\nDeux\nTrois", Some(&ici(11.2, 120.)));
        assert_eq!(note.ou_des_lignes.len(), 3, "il regarde ailleurs");
        note.ecrire_le_texte("Un\nDeux\nTrois\nQuatre", None);
        let clair = note.en_clair();
        let attendu = "At x 10.0, y 25.0, z 3.0, facing north:\nUn\nDeux\n\n\
                       At x 11.2, y 25.0, z 3.0, facing south-east:\nTrois\n\n\
                       Outside the game:\nQuatre";
        assert_eq!(clair, attendu);
    }

    #[test]
    fn un_agent_lit_les_reponses_mot_pour_mot() {
        let dite = |question: &str, reponse: &str, titre: &str| Reponse {
            question: question.into(),
            reponse: reponse.into(),
            page: "bilan.html".into(),
            titre: titre.into(),
        };
        let mut note = note(Genre::Page, "");
        note.reponses = vec![
            dite("Comment calmer les archers ?", "Renforcer le bouclier", ""),
            dite(
                "Le bruit de chaque unité",
                "Ça va : L'archer\nÀ changer : Le géant",
                "Les sons",
            ),
        ];
        let reponses = "Comment calmer les archers ?\n\
                        → Renforcer le bouclier\n\n\
                        Le bruit de chaque unité (Les sons)\n\
                        → Ça va : L'archer\n\
                        → À changer : Le géant";
        assert_eq!(note.en_clair(), reponses);
        note.ecrire_le_texte("Et vite.\n", None);
        assert_eq!(note.en_clair(), format!("{reponses}\n\nEt vite."));
        note.avis = Avis::Bon;
        assert_eq!(
            note.en_clair(),
            format!("All good for me.\n\n{reponses}\n\nEt vite.")
        );
        note.reponses.clear();
        let ecrit = serde_json::to_string(&note).unwrap();
        for absent in ["reponses", "ou_des", "journal"] {
            assert!(
                !ecrit.contains(absent),
                "{absent} ne s'écrit que s'il y en a"
            );
        }
    }

    #[test]
    fn un_agent_lit_ce_qui_est_ecrit_sur_un_bloc() {
        let bloc = |extrait: &str, page: &str, rang| Bloc {
            extrait: extrait.into(),
            section: "Le feu".into(),
            page: page.into(),
            ancre: format!("body>p:nth-child({rang})"),
            rang,
            ..Bloc::default()
        };
        let ordre = |page: &str| usize::from(page != "a.html");
        let mut note = note(Genre::Page, "");
        note.annoter(&bloc("Rien.", "a.html", 1), " \n", ordre);
        assert!(
            note.est_vide(),
            "un bloc ouvert sans rien écrire ne compte pas"
        );
        note.annoter(
            &bloc("Il brûle trois tours.", "b.html", 2),
            "Trop long.",
            ordre,
        );
        note.annoter(&bloc("Il saute.", "a.html", 9), "Deux cases.", ordre);
        note.annoter(&bloc("Le feu", "a.html", 3), "Et la fumée ?", ordre);
        note.annoter(&bloc("Il saute.", "a.html", 9), "Trois cases.\n", ordre);
        assert!(note.dit_quelque_chose());
        assert_eq!(
            note.en_clair(),
            "On “Le feu”:\nEt la fumée ?\n\n\
             On “Il saute.”, in “Le feu”:\nTrois cases.\n\n\
             On “Il brûle trois tours.”, in “Le feu”:\nTrop long."
        );
        let relue: Retour = serde_json::from_str(&serde_json::to_string(&note).unwrap()).unwrap();
        assert_eq!(relue.blocs, note.blocs);
        for (extrait, page, rang) in [("", "b.html", 2), ("", "a.html", 9), ("", "a.html", 3)] {
            note.annoter(&bloc(extrait, page, rang), "", ordre);
        }
        assert!(note.est_vide());
        assert!(!serde_json::to_string(&note).unwrap().contains("blocs"));
    }

    #[test]
    fn une_note_sur_un_niveau_dit_ou_l_on_etait() {
        let dossier = tempfile::tempdir().unwrap();
        let journal = dossier.path().join("niveau-qui-tourne.txt");
        std::fs::write(&journal, "Vulkan 1.3\nUne erreur.").unwrap();
        let mut note = note(Genre::Jouer, "");
        note.ecrire_le_texte("Trop vide.", Some(&endroit(-50., "Le phare")));
        note.poser(dossier.path(), quand(QUAND)).unwrap();
        for ou in [Some(endroit(181., "Le phare")), None] {
            let nom = ranger_une_photo(&note.dossier, b"png").unwrap();
            note.joindre(nom, ou);
        }
        note.images_par_seconde = Some(58);
        note.joindre_le_journal(&journal);
        note.enregistrer(dossier.path(), quand(QUAND)).unwrap();
        assert_eq!(lire(&note.dossier).unwrap().unwrap(), note);
        let garde = std::fs::read_to_string(note.dossier.join("niveau.txt")).unwrap();
        assert_eq!(garde, "Vulkan 1.3\nUne erreur.");
        let attendu = format!(
            "Near “Le phare”, x 63.2, y 25.0, z -44.0, facing north-west:\n\
             Trop vide.\n\n\
             The game was running at 58 frames per second.\n\n\
             In {}:\n\
             - photo-1.png, near “Le phare”, x 63.2, y 25.0, z -44.0, facing south\n\
             - photo-2.png\n\
             - niveau.txt, what the game wrote",
            note.dossier.display()
        );
        assert_eq!(note.en_clair(), attendu);
    }

    #[test]
    fn une_note_sur_un_jeu_sans_joueur_reprend_ses_mots() {
        let etape = |ici: &str| Ou::Jeu(Etape { ici: ici.into() });
        let mut note = note(Genre::Jouer, "");
        note.ecrire_le_texte(
            "Trop court.",
            etape("combat 2, à 9 s").sans_moment().as_ref(),
        );
        // En 2D, une place n'a que deux nombres.
        let place = Ou::Niveau(Endroit {
            x: 640.,
            y: 88.5,
            pres_de: "Le marchand".into(),
            ici: "jour 3".into(),
            ..Endroit::default()
        });
        note.joindre("photo-1.png".into(), Some(etape("combat 2, à 4 s")));
        note.joindre("photo-2.png".into(), Some(place));
        let attendu = "The game said “combat 2, à 9 s”:\n\
                       Trop court.\n\n\
                       In :\n\
                       - photo-1.png, “combat 2, à 4 s”\n\
                       - photo-2.png, near “Le marchand”, x 640.0, y 88.5, “jour 3”";
        assert_eq!(note.en_clair(), attendu);
        let ecrit = serde_json::to_string(&note.ou).unwrap();
        assert_eq!(ecrit, r#"{"ici":"combat 2, à 9 s"}"#);
    }

    #[test]
    fn une_photo_d_un_morceau_dit_lequel_et_a_quel_moment() {
        let mut note = note(Genre::Musique, "");
        note.ecrire_le_texte(
            "Trop fort.",
            devant("Le combat", Some(90.)).sans_moment().as_ref(),
        );
        for (nom, ou) in [
            ("photo-1.png", devant("Le combat", Some(47.9))),
            ("photo-2.png", devant("", Some(65.))),
            ("photo-3.png", devant("Le village", None)),
        ] {
            note.joindre(nom.into(), Some(ou));
        }
        let attendu = "“Le combat”:\n\
                       Trop fort.\n\n\
                       In :\n\
                       - photo-1.png, at 0 min 47 of “Le combat”\n\
                       - photo-2.png, at 1 min 05\n\
                       - photo-3.png, “Le village”";
        assert_eq!(note.en_clair(), attendu);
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
