//! La bibliothèque : le dossier où les agents déposent ce qu'ils livrent, lu tel qu'il est.
//!
//! ```text
//! livrables/
//!   fils.json                          le lien de chaque fil
//!   dossiers.json                      les dossiers de la liste (`rayons`)
//!   aubepine/                          un sujet
//!     2026-12-24-2210-world/           un dépôt : depot.json et ses fichiers
//!     retours/2026-12-24-223015/       une note : retour.json et ses photos
//! ```
//!
//! Un sujet reçoit les dépôts de plusieurs fils : World y met la carte, Levels le niveau. Ce que le
//! sujet montre est, pour chaque genre de vue, le dépôt le plus récent qui l'apporte. Remplacer un
//! niveau ne fait donc pas disparaître sa carte.
//!
//! Rien n'est gardé ailleurs : ce qui est à voir, ce qui a reçu une note et ce qui est bon se déduit des
//! dossiers. Aucune lecture ne s'arrête sur un fichier abîmé : il est signalé, et le reste se lit.

use crate::depot::{self, Depot, Element, Genre};
use crate::paquet;
use crate::rayons::{self, Rayons};
use crate::retours::{self, Avis, Retour};
use crate::sortes;
use crate::temps;
use jiff::Timestamp;
use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Component, Path, PathBuf};

/// Le dossier des notes, dans celui du sujet.
pub const RETOURS: &str = "retours";
/// Le lien de chaque fil, à la racine.
const FILS: &str = "fils.json";

/// Un dépôt et son dossier.
#[derive(Clone, Debug, PartialEq)]
pub struct DepotLu {
    /// Le nom de son dossier : il le désigne partout.
    pub cle: String,
    pub dossier: PathBuf,
    pub date: Timestamp,
    pub depot: Depot,
    /// Ce qui manque ou n'a pas pu être lu.
    pub problemes: Vec<String>,
}

impl DepotLu {
    /// Le chemin d'un fichier du dépôt.
    pub fn chemin(&self, fichier: &str) -> PathBuf {
        self.dossier.join(fichier)
    }
}

/// Où en est un sujet, ou un dépôt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Etat {
    /// Quelque chose attend d'être regardé.
    AVoir,
    /// Une note y attend celui qui l'a livré.
    Note,
    Bon,
}

impl Etat {
    pub const TOUS: [Self; 3] = [Self::AVoir, Self::Note, Self::Bon];

    pub fn titre(self) -> &'static str {
        match self {
            Self::AVoir => "To see",
            Self::Note => "With your notes",
            Self::Bon => "All good",
        }
    }
}

/// Une vue montrée par un sujet : d'où elle vient et ce qu'elle contient.
#[derive(Clone, Copy, Debug)]
pub struct VueMontree<'a> {
    pub genre: Genre,
    pub depot: &'a DepotLu,
    pub elements: &'a [Element],
}

impl VueMontree<'_> {
    /// Le titre d'un élément, ou son rang s'il n'en a pas : « Musique 2 ».
    pub fn nom_de_l_element(&self, rang: usize) -> String {
        match self.elements.get(rang) {
            Some(element) if !element.titre.is_empty() => element.titre.clone(),
            _ => format!("{} {}", self.genre.nom(), rang + 1),
        }
    }
}

/// Un sujet : un lieu, un film, une musique, un programme…
#[derive(Clone, Debug, PartialEq)]
pub struct Sujet {
    /// Le nom de son dossier.
    pub cle: String,
    pub nom: String,
    pub dossier: PathBuf,
    /// Du plus récent au plus ancien.
    pub depots: Vec<DepotLu>,
    /// Du plus récent au plus ancien.
    pub retours: Vec<Retour>,
    /// La page qu'il montre pose une question.
    pub demande: bool,
}

impl Sujet {
    /// Ce que le sujet montre : pour chaque genre, le dépôt le plus récent qui l'apporte. Avec
    /// `jusqu_a`, comme il était quand ce dépôt est arrivé.
    pub fn vues(&self, jusqu_a: Option<&str>) -> Vec<VueMontree<'_>> {
        let debut = jusqu_a
            .and_then(|cle| self.depots.iter().position(|depot| depot.cle == cle))
            .unwrap_or(0);
        let mut vues: BTreeMap<Genre, VueMontree> = BTreeMap::new();
        for depot in &self.depots[debut..] {
            for vue in &depot.depot.vues {
                vues.entry(vue.genre).or_insert(VueMontree {
                    genre: vue.genre,
                    depot,
                    elements: &vue.elements,
                });
            }
        }
        vues.into_values().collect()
    }

    /// La vue vient toujours du même dépôt.
    pub fn montre_encore(&self, vue: &VueMontree) -> bool {
        self.vues(None)
            .iter()
            .any(|autre| autre.genre == vue.genre && autre.depot.cle == vue.depot.cle)
    }

    /// La note d'une vue : la dernière écrite sur elle. Avant la version 1.0, il pouvait y en avoir plusieurs.
    pub fn note(&self, depot: &str, vue: Genre) -> Option<&Retour> {
        (self.retours.iter()).find(|note| note.depot == depot && note.vue == Some(vue))
    }

    /// La même, à changer. Une vue qui n'en a pas encore en reçoit une, vide.
    pub fn note_a_ecrire(&mut self, depot: &str, vue: Genre) -> Option<&mut Retour> {
        let rang =
            (self.retours.iter()).position(|note| note.depot == depot && note.vue == Some(vue));
        let rang = match rang {
            Some(rang) => rang,
            None => {
                let lu = self.depots.iter().find(|autre| autre.cle == depot)?;
                let note = Retour::nouveau(depot, &lu.depot.fil, vue);
                self.retours.insert(0, note);
                0
            }
        };
        self.retours.get_mut(rang)
    }

    /// Les notes qui disent quelque chose d'un dépôt, une par vue.
    pub fn notes(&self, depot: &str) -> Vec<&Retour> {
        let mut vues = Vec::new();
        let mut notes = Vec::new();
        for note in self.retours.iter().filter(|note| note.depot == depot) {
            // Une plus ancienne sur la même vue ne compte plus.
            if !vues.contains(&note.vue) {
                vues.push(note.vue);
                notes.extend(Some(note).filter(|note| !note.est_vide()));
            }
        }
        notes
    }

    /// Une note qui demande quelque chose passe avant un « C'est bon » donné sur une autre vue.
    pub fn etat_du_depot(&self, depot: &str) -> Etat {
        let notes = self.notes(depot);
        if notes.is_empty() {
            Etat::AVoir
        } else if notes.iter().all(|note| note.avis == Avis::Bon) {
            Etat::Bon
        } else {
            Etat::Note
        }
    }

    /// L'état du sujet : le plus pressé de ce qu'il montre. Un dépôt remplacé ne compte plus.
    pub fn etat(&self) -> Etat {
        self.vues(None)
            .iter()
            .map(|vue| self.etat_du_depot(&vue.depot.cle))
            .min()
            // Un dépôt sans vue lisible reste à voir : son problème doit se montrer.
            .unwrap_or(Etat::AVoir)
    }

    /// La date du dernier dépôt.
    pub fn date(&self) -> Timestamp {
        self.depots
            .first()
            .map_or(Timestamp::UNIX_EPOCH, |depot| depot.date)
    }

    /// Le genre qui résume le sujet dans la liste.
    pub fn genre(&self) -> Option<Genre> {
        a_ouvrir(&self.vues(None)).map(|vue| vue.genre)
    }
}

/// La vue à ouvrir d'abord : la nouveauté, et dedans ce que le fil a écrit en premier.
pub fn a_ouvrir<'a>(vues: &[VueMontree<'a>]) -> Option<VueMontree<'a>> {
    let recent = vues
        .iter()
        .map(|vue| vue.depot)
        .max_by_key(|depot| depot.date)?;
    vues.iter()
        .find(|vue| vue.depot.cle == recent.cle && Some(vue.genre) == recent.depot.premiere)
        .or(vues.first())
        .copied()
}

/// Tout ce qui a été lu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bibliotheque {
    pub racine: PathBuf,
    /// Du plus récent au plus ancien.
    pub sujets: Vec<Sujet>,
    pub fils: HashMap<String, String>,
    pub rayons: Rayons,
    /// Ce qu'on n'a pas pu lire, et pourquoi.
    pub problemes: Vec<String>,
}

impl Bibliotheque {
    pub fn sujet(&self, cle: &str) -> Option<&Sujet> {
        self.sujets.iter().find(|sujet| sujet.cle == cle)
    }

    /// Le sujet qu'un agent nomme. Son dossier porte d'ordinaire le même nom ; sinon, celui qu'on lit dans
    /// la liste suffit.
    pub fn nomme(&self, nom: &str) -> Option<&Sujet> {
        let voulu = cle(nom);
        (self.sujet(&voulu)).or_else(|| (self.sujets.iter()).find(|sujet| cle(&sujet.nom) == voulu))
    }

    pub fn sujet_a_changer(&mut self, cle: &str) -> Option<&mut Sujet> {
        self.sujets.iter_mut().find(|sujet| sujet.cle == cle)
    }

    /// Le dépôt rangé dans ce dossier, et son sujet.
    pub fn depot(&self, dossier: &Path) -> Option<(&Sujet, &DepotLu)> {
        self.sujets.iter().find_map(|sujet| {
            let depot = sujet.depots.iter().find(|depot| depot.dossier == dossier)?;
            Some((sujet, depot))
        })
    }

    pub fn lien_du_fil(&self, fil: &str) -> Option<&str> {
        self.fils.get(fil).map(String::as_str)
    }
}

/// Lit toute la bibliothèque.
pub fn lire(racine: &Path) -> Bibliotheque {
    let mut biblio = Bibliotheque {
        racine: racine.to_path_buf(),
        ..Bibliotheque::default()
    };
    if let Ok(texte) = std::fs::read_to_string(racine.join(FILS)) {
        match serde_json::from_str(texte.trim_start_matches('\u{feff}')) {
            Ok(fils) => biblio.fils = fils,
            Err(erreur) => biblio.problemes.push(format!("{FILS}: {erreur}")),
        }
    }
    match Rayons::lire(racine) {
        Ok(rayons) => biblio.rayons = rayons,
        Err(erreur) => biblio.problemes.push(erreur),
    }
    for dossier in sous_dossiers(racine) {
        if let Some(sujet) = lire_sujet(&dossier, &mut biblio.problemes) {
            biblio.sujets.push(sujet);
        }
    }
    biblio
        .sujets
        .sort_by(|a, b| b.date().cmp(&a.date()).then_with(|| a.nom.cmp(&b.nom)));
    biblio
}

fn lire_sujet(dossier: &Path, problemes: &mut Vec<String>) -> Option<Sujet> {
    let cle = nom_de(dossier);
    let mut depots = Vec::new();
    for dossier in sous_dossiers(dossier) {
        let fichier = dossier.join(depot::FICHIER);
        // Un dossier sans `depot.json` n'est pas un dépôt, ou il est encore en train d'arriver.
        let Ok(texte) = std::fs::read_to_string(&fichier) else {
            continue;
        };
        match lire_depot(&dossier, &fichier, &texte) {
            Ok(depot) => depots.push(depot),
            Err(erreur) => problemes.push(format!("{cle}/{}: {erreur}", nom_de(&dossier))),
        }
    }
    depots.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.cle.cmp(&a.cle)));
    let nom = depots.first()?.depot.sujet.clone();
    let mut retours: Vec<Retour> = sous_dossiers(&dossier.join(RETOURS))
        .iter()
        .filter_map(|dossier| match retours::lire(dossier) {
            Ok(retour) => retour,
            Err(erreur) => {
                problemes.push(format!("{cle}/{RETOURS}/{}: {erreur}", nom_de(dossier)));
                None
            }
        })
        .collect();
    retours.sort_by(|a, b| b.cle.cmp(&a.cle));
    let page = (depots.iter()).find_map(|lu| {
        Some((
            lu,
            lu.depot.vues.iter().find(|vue| vue.genre == Genre::Page)?,
        ))
    });
    let demande = page.is_some_and(|(lu, vue)| {
        let pages = vue.elements.iter().filter_map(|page| page.fichier.clone());
        sortes::demandent(&lu.dossier, pages)
    });
    Some(Sujet {
        cle,
        nom,
        dossier: dossier.to_path_buf(),
        depots,
        retours,
        demande,
    })
}

fn lire_depot(dossier: &Path, fichier: &Path, texte: &str) -> Result<DepotLu, String> {
    let (depot, mut problemes) = Depot::lire(texte)?;
    let cle = nom_de(dossier);
    // Ce qui est encore dans son paquet ne manque pas.
    let arrive = depot
        .paquet
        .as_ref()
        .is_none_or(|paquet| paquet::etat(dossier, paquet) == paquet::Etat::Deplie);
    for vue in &depot.vues {
        for element in &vue.elements {
            for fichier in [&element.fichier, &element.affiche].into_iter().flatten() {
                if !reste_dans_le_depot(fichier) {
                    problemes.push(format!("“{fichier}” leads outside the delivery folder"));
                } else if arrive && !dossier.join(fichier).is_file() {
                    problemes.push(format!("“{fichier}” is missing"));
                }
            }
        }
    }
    let date = depot
        .date
        .as_deref()
        .and_then(temps::lire)
        .or_else(|| temps::dans_un_nom(&cle))
        .or_else(|| {
            let modifie = fichier.metadata().ok()?.modified().ok()?;
            Timestamp::try_from(modifie).ok()
        })
        .unwrap_or(Timestamp::UNIX_EPOCH);
    Ok(DepotLu {
        cle,
        dossier: dossier.to_path_buf(),
        date,
        depot,
        problemes,
    })
}

/// Un chemin écrit dans un dépôt ne désigne que ses propres fichiers.
pub fn reste_dans_le_depot(fichier: &str) -> bool {
    let chemin = Path::new(fichier);
    // Un disque ou une racine de Windows, quel que soit le système qui lit.
    !fichier.contains(':')
        && !fichier.starts_with(['/', '\\'])
        && chemin
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
        && !fichier.split(['/', '\\']).any(|part| part == "..")
}

/// Des nombres qui changent dès que quelque chose change dans la bibliothèque : les noms, les tailles et
/// les dates de tous les fichiers. Un pour ce que les agents déposent, un pour les notes et les dossiers de
/// la liste : y toucher ne doit pas faire relire toutes les images.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Empreinte {
    pub depots: u64,
    pub notes: u64,
}

pub fn empreinte(racine: &Path) -> Empreinte {
    fn ajouter(chemin: &Path, resume: &mut DefaultHasher) {
        chemin.hash(resume);
        if let Ok(infos) = chemin.metadata() {
            infos.len().hash(resume);
            infos.modified().ok().hash(resume);
        }
    }
    let [mut depots, mut notes] = [DefaultHasher::new(), DefaultHasher::new()];
    ajouter(&racine.join(FILS), &mut depots);
    ajouter(&racine.join(rayons::FICHIER), &mut notes);
    for sujet in sous_dossiers(racine) {
        for dossier in sous_dossiers(&sujet) {
            let (dossiers, resume) = if nom_de(&dossier) == RETOURS {
                (sous_dossiers(&dossier), &mut notes)
            } else {
                (vec![dossier], &mut depots)
            };
            for dossier in dossiers {
                dossier.hash(resume);
                for fichier in contenu(&dossier) {
                    ajouter(&fichier, resume);
                }
            }
        }
    }
    Empreinte {
        depots: depots.finish(),
        notes: notes.finish(),
    }
}

fn contenu(dossier: &Path) -> Vec<PathBuf> {
    let Ok(entrees) = std::fs::read_dir(dossier) else {
        return Vec::new();
    };
    let mut chemins: Vec<PathBuf> = entrees.flatten().map(|entree| entree.path()).collect();
    chemins.sort();
    chemins
}

/// Les dossiers visibles, dans l'ordre de leurs noms.
fn sous_dossiers(dossier: &Path) -> Vec<PathBuf> {
    contenu(dossier)
        .into_iter()
        .filter(|chemin| !nom_de(chemin).starts_with('.') && chemin.is_dir())
        .collect()
}

/// Un nom de dossier : « Le Port des Barques » devient « le-port-des-barques ».
pub fn cle(texte: &str) -> String {
    let mut cle = String::new();
    for lettre in texte.chars().flat_map(char::to_lowercase) {
        let simple = match lettre {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => "a",
            'ç' => "c",
            'è' | 'é' | 'ê' | 'ë' => "e",
            'ì' | 'í' | 'î' | 'ï' => "i",
            'ñ' => "n",
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => "o",
            'ù' | 'ú' | 'û' | 'ü' => "u",
            'ý' | 'ÿ' => "y",
            'œ' => "oe",
            'æ' => "ae",
            'a'..='z' | '0'..='9' => {
                cle.push(lettre);
                continue;
            }
            // Un accent écrit à part de sa lettre.
            '\u{300}'..='\u{36f}' => continue,
            _ if cle.is_empty() || cle.ends_with('-') => continue,
            _ => "-",
        };
        cle.push_str(simple);
    }
    cle.trim_end_matches('-').to_string()
}

pub fn nom_de(chemin: &Path) -> String {
    chemin
        .file_name()
        .map(|nom| nom.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::retours::d_essai;

    fn deposer(racine: &Path, sujet: &str, cle: &str, json: &str) -> PathBuf {
        let dossier = racine.join(sujet).join(cle);
        std::fs::create_dir_all(&dossier).unwrap();
        std::fs::write(dossier.join(depot::FICHIER), json).unwrap();
        dossier
    }

    fn aubepine(racine: &Path) {
        let world = deposer(
            racine,
            "aubepine",
            "2026-12-24-2000-world",
            r#"{"sujet":"Aubépine","fil":"World","titre":"Le plan",
                "vues":[{"vue":"carte","fichier":"plan.png"},{"vue":"fiche","fichier":"fiche.md"}]}"#,
        );
        std::fs::write(world.join("plan.png"), "").unwrap();
        std::fs::write(world.join("fiche.md"), "# Aubépine").unwrap();
        deposer(
            racine,
            "aubepine",
            "2026-12-24-2130-levels",
            r#"{"sujet":"Aubépine","fil":"Levels","titre":"Le niveau",
                "vues":[{"vue":"jouer","programme":"niveau.exe"}]}"#,
        );
    }

    #[test]
    fn un_sujet_montre_la_derniere_vue_de_chaque_genre() {
        let dossier = tempfile::tempdir().unwrap();
        aubepine(dossier.path());
        let plan = deposer(
            dossier.path(),
            "aubepine",
            "2026-12-25-0900-world",
            r#"{"sujet":"Aubépine","fil":"World","titre":"Le plan corrigé",
                "vues":[{"vue":"carte","fichier":"plan.png"}]}"#,
        );
        std::fs::write(plan.join("plan.png"), "").unwrap();
        let biblio = lire(dossier.path());
        assert_eq!(biblio.problemes, Vec::<String>::new());
        let sujet = biblio.sujet("aubepine").unwrap();
        let vues: Vec<(Genre, &str)> = sujet
            .vues(None)
            .iter()
            .map(|vue| (vue.genre, vue.depot.cle.as_str()))
            .collect();
        assert_eq!(
            vues,
            [
                (Genre::Jouer, "2026-12-24-2130-levels"),
                (Genre::Carte, "2026-12-25-0900-world"),
                (Genre::Fiche, "2026-12-24-2000-world"),
            ]
        );
        assert_eq!(
            sujet.genre(),
            Some(Genre::Carte),
            "on ouvre ce qui vient d'arriver"
        );
        // Le sujet comme il était la veille.
        let avant = sujet.vues(Some("2026-12-24-2000-world"));
        assert_eq!(avant.len(), 2);
        assert_eq!(avant[0].depot.depot.titre, "Le plan");
    }

    #[test]
    fn l_etat_suit_les_notes_et_les_nouveaux_depots() {
        let dossier = tempfile::tempdir().unwrap();
        aubepine(dossier.path());
        let sujet = dossier.path().join("aubepine");
        let [plan, niveau] = ["2026-12-24-2000-world", "2026-12-24-2130-levels"];
        let etat = || lire(dossier.path()).sujet("aubepine").unwrap().etat();
        assert_eq!(etat(), Etat::AVoir);
        d_essai(
            &sujet,
            plan,
            Genre::Carte,
            Avis::Bon,
            "",
            "2026-12-24T22:00:00Z",
        );
        assert_eq!(
            etat(),
            Etat::AVoir,
            "le niveau de Levels n'a pas encore été vu"
        );
        let mut note = d_essai(
            &sujet,
            niveau,
            Genre::Jouer,
            Avis::AReprendre,
            "Plus haut.",
            "2026-12-24T22:10:00Z",
        );
        assert_eq!(etat(), Etat::Note);
        // Vidée, elle ne compte plus. Bonne, elle ne demande plus rien.
        note.ecrire_le_texte("", None);
        note.enregistrer(&sujet, Timestamp::now()).unwrap();
        assert_eq!(etat(), Etat::AVoir);
        note.avis = Avis::Bon;
        note.enregistrer(&sujet, Timestamp::now()).unwrap();
        assert_eq!(etat(), Etat::Bon);
        // Le plan a deux vues : ce qu'on demande sur l'une passe avant l'accord donné sur l'autre.
        d_essai(
            &sujet,
            plan,
            Genre::Fiche,
            Avis::AReprendre,
            "Trop court.",
            "2026-12-24T22:20:00Z",
        );
        assert_eq!(etat(), Etat::Note);
        deposer(
            dossier.path(),
            "aubepine",
            "2099-01-01-0000-levels",
            r#"{"sujet":"Aubépine","fil":"Levels","vues":[{"vue":"jouer","programme":"b.exe"}]}"#,
        );
        assert_eq!(etat(), Etat::AVoir, "un nouveau dépôt revient à voir");
    }

    #[test]
    fn une_vue_a_une_seule_note_la_derniere() {
        let dossier = tempfile::tempdir().unwrap();
        aubepine(dossier.path());
        let sujet = dossier.path().join("aubepine");
        let plan = "2026-12-24-2000-world";
        for (texte, quand) in [
            ("Plus haut.", "2026-12-24T22:00:00Z"),
            ("Plus large.", "2026-12-24T22:05:00Z"),
        ] {
            d_essai(&sujet, plan, Genre::Carte, Avis::AReprendre, texte, quand);
        }
        let mut biblio = lire(dossier.path());
        let sujet = &mut biblio.sujets[0];
        assert_eq!(sujet.note(plan, Genre::Carte).unwrap().texte, "Plus large.");
        assert_eq!(sujet.notes(plan).len(), 1);
        assert!(sujet.note(plan, Genre::Fiche).is_none());
        // Écrire sur l'autre vue lui en donne une, au nom de celui qui a livré.
        let note = sujet.note_a_ecrire(plan, Genre::Fiche).unwrap();
        assert_eq!((note.fil.as_str(), note.est_vide()), ("World", true));
        note.ecrire_le_texte("Trop court.", None);
        assert_eq!(sujet.retours.len(), 3);
        assert_eq!(sujet.note(plan, Genre::Fiche).unwrap().texte, "Trop court.");
        assert!(sujet.note_a_ecrire("jamais-vu", Genre::Fiche).is_none());
    }

    #[test]
    fn ce_qui_manque_se_dit_sans_empecher_de_lire() {
        let dossier = tempfile::tempdir().unwrap();
        deposer(
            dossier.path(),
            "sang",
            "2026-12-24-2000-interfaces",
            r#"{"sujet":"Le sang","fil":"Interfaces",
                "vues":[{"vue":"film","fichier":"sang.mp4"},{"vue":"fiche","fichier":"../secret.md"}]}"#,
        );
        deposer(dossier.path(), "abime", "2026-12-24-2000-world", "{");
        std::fs::create_dir_all(dossier.path().join("vide")).unwrap();
        std::fs::write(
            dossier.path().join("fils.json"),
            r#"{"World":"https://exemple.fr"}"#,
        )
        .unwrap();
        let biblio = lire(dossier.path());
        assert_eq!(biblio.sujets.len(), 1);
        assert_eq!(biblio.lien_du_fil("World"), Some("https://exemple.fr"));
        assert_eq!(biblio.problemes.len(), 1);
        assert!(biblio.problemes[0].starts_with("abime/2026-12-24-2000-world"));
        assert_eq!(
            biblio.sujets[0].depots[0].problemes,
            [
                "“../secret.md” leads outside the delivery folder",
                "“sang.mp4” is missing"
            ]
        );
    }

    #[test]
    fn ce_qui_est_dans_son_paquet_ne_manque_pas() {
        let dossier = tempfile::tempdir().unwrap();
        let depot = deposer(
            dossier.path(),
            "sang",
            "2026-12-24-2000-interfaces",
            r#"{"sujet":"Le sang","fil":"Interfaces","vues":[{"vue":"film","fichier":"sang.mp4"}],
                "paquet":{"morceaux":1,"octets":3,"deplie":3}}"#,
        );
        let problemes = || lire(dossier.path()).sujets[0].depots[0].problemes.clone();
        assert_eq!(problemes(), Vec::<String>::new());
        std::fs::write(depot.join(".deplie"), "").unwrap();
        assert_eq!(problemes(), ["“sang.mp4” is missing"]);
    }

    #[test]
    fn un_depot_ne_designe_que_ses_fichiers() {
        for bon in ["plan.png", "images/plan.png", "images\\plan.png", "./a.md"] {
            assert!(reste_dans_le_depot(bon), "{bon}");
        }
        for mauvais in [
            "../a",
            "a/../../b",
            "..\\a",
            "C:\\a",
            "/etc/passwd",
            "\\\\serveur\\a",
        ] {
            assert!(!reste_dans_le_depot(mauvais), "{mauvais}");
        }
    }

    #[test]
    fn l_empreinte_change_avec_le_contenu() {
        let dossier = tempfile::tempdir().unwrap();
        aubepine(dossier.path());
        let sujet = dossier.path().join("aubepine");
        let avant = empreinte(dossier.path());
        assert_eq!(avant, empreinte(dossier.path()));
        d_essai(
            &sujet,
            "2026-12-24-2000-world",
            Genre::Carte,
            Avis::Bon,
            "",
            "2026-12-24T22:00:00Z",
        );
        let note = empreinte(dossier.path());
        assert_eq!(
            avant.depots, note.depots,
            "une note ne touche pas aux dépôts"
        );
        assert_ne!(avant.notes, note.notes);
        std::fs::write(sujet.join("2026-12-24-2130-levels/niveau.exe"), "x").unwrap();
        let arrive = empreinte(dossier.path());
        assert_ne!(note.depots, arrive.depots, "un fichier qui arrive se voit");
        assert_eq!(note.notes, arrive.notes);
    }

    #[test]
    fn un_nom_devient_un_dossier() {
        assert_eq!(cle("Le Port des Barques"), "le-port-des-barques");
        assert_eq!(cle("  L'œil, « Été » n° 2 !"), "l-oeil-ete-n-2");
        assert_eq!(cle("E\u{301}te\u{301}"), "ete");
        assert_eq!(cle("…"), "");
    }
}
