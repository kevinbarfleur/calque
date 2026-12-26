//! La bibliothèque : le dossier où les agents déposent ce qu'ils livrent, lu tel qu'il est.
//!
//! ```text
//! livrables/
//!   fils.json                          le lien de chaque fil
//!   aubepine/                          un sujet
//!     2026-12-24-2210-world/           un dépôt : depot.json et ses fichiers
//!     retours/2026-12-24-223015/       un avis : retour.json et ses photos
//! ```
//!
//! Un sujet reçoit les dépôts de plusieurs fils : World y met la carte, Levels le niveau. Ce que le
//! sujet montre est, pour chaque genre de vue, le dépôt le plus récent qui l'apporte. Remplacer un
//! niveau ne fait donc pas disparaître sa carte.
//!
//! Rien n'est gardé ailleurs : ce qui est à voir, ce qui est reparti chez un fil et ce qui est bon se
//! déduit des dossiers. Aucune lecture ne s'arrête sur un fichier abîmé : il est signalé, et le
//! reste se lit.

use crate::depot::{self, Depot, Element, Genre};
use crate::paquet;
use crate::retours::{self, Avis, Retour};
use crate::temps;
use jiff::Timestamp;
use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Component, Path, PathBuf};

/// Le dossier des avis, dans celui du sujet.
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
    /// Un avis est parti : c'est à celui qui a livré de reprendre.
    AvisEnvoye,
    Bon,
}

impl Etat {
    pub const TOUS: [Self; 3] = [Self::AVoir, Self::AvisEnvoye, Self::Bon];

    pub fn titre(self) -> &'static str {
        match self {
            Self::AVoir => "À voir",
            Self::AvisEnvoye => "Avis envoyé",
            Self::Bon => "C'est bon",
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

    /// Le dernier avis donné sur un dépôt.
    pub fn dernier_avis(&self, depot: &str) -> Option<&Retour> {
        self.retours.iter().find(|retour| retour.depot == depot)
    }

    pub fn etat_du_depot(&self, depot: &str) -> Etat {
        match self.dernier_avis(depot).map(|retour| retour.avis) {
            None => Etat::AVoir,
            Some(Avis::AReprendre) => Etat::AvisEnvoye,
            Some(Avis::Bon) => Etat::Bon,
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
    /// Les dossiers qu'on n'a pas pu lire, et pourquoi.
    pub problemes: Vec<String>,
}

impl Bibliotheque {
    pub fn sujet(&self, cle: &str) -> Option<&Sujet> {
        self.sujets.iter().find(|sujet| sujet.cle == cle)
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
            Err(erreur) => biblio.problemes.push(format!("{FILS} : {erreur}")),
        }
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
            Err(erreur) => problemes.push(format!("{cle}/{} : {erreur}", nom_de(&dossier))),
        }
    }
    depots.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.cle.cmp(&a.cle)));
    let nom = depots.first()?.depot.sujet.clone();
    let mut retours: Vec<Retour> = sous_dossiers(&dossier.join(RETOURS))
        .iter()
        .filter_map(|dossier| match retours::lire(dossier) {
            Ok(retour) => retour,
            Err(erreur) => {
                problemes.push(format!("{cle}/{RETOURS}/{} : {erreur}", nom_de(dossier)));
                None
            }
        })
        .collect();
    retours.sort_by(|a, b| b.cle.cmp(&a.cle));
    Some(Sujet {
        cle,
        nom,
        dossier: dossier.to_path_buf(),
        depots,
        retours,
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
                    problemes.push(format!("« {fichier} » sort du dossier du dépôt"));
                } else if arrive && !dossier.join(fichier).is_file() {
                    problemes.push(format!("il manque « {fichier} »"));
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

/// Un nombre qui change dès que quelque chose change dans la bibliothèque : les noms, les tailles et
/// les dates de tous les fichiers des dépôts et des avis.
pub fn empreinte(racine: &Path) -> u64 {
    fn ajouter(chemin: &Path, resume: &mut DefaultHasher) {
        chemin.hash(resume);
        if let Ok(infos) = chemin.metadata() {
            infos.len().hash(resume);
            infos.modified().ok().hash(resume);
        }
    }
    let mut resume = DefaultHasher::new();
    ajouter(&racine.join(FILS), &mut resume);
    for sujet in sous_dossiers(racine) {
        for dossier in sous_dossiers(&sujet) {
            let dossiers = if nom_de(&dossier) == RETOURS {
                sous_dossiers(&dossier)
            } else {
                vec![dossier]
            };
            for dossier in dossiers {
                dossier.hash(&mut resume);
                for fichier in contenu(&dossier) {
                    ajouter(&fichier, &mut resume);
                }
            }
        }
    }
    // Zéro veut dire « jamais lu ».
    resume.finish().max(1)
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

pub fn nom_de(chemin: &Path) -> String {
    chemin
        .file_name()
        .map(|nom| nom.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::retours::Nouveau;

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
    fn l_etat_suit_les_avis_et_les_nouveaux_depots() {
        let dossier = tempfile::tempdir().unwrap();
        aubepine(dossier.path());
        let avis = |depot: &str, avis: Avis| {
            let biblio = lire(dossier.path());
            let sujet = biblio.sujet("aubepine").unwrap();
            retours::enregistrer(
                &sujet.dossier,
                &Nouveau {
                    depot: depot.into(),
                    fil: "World".into(),
                    avis,
                    texte: "Plus haut.".into(),
                    reponses: Vec::new(),
                    vue: Some(Genre::Carte),
                    photos: Vec::new(),
                    ou: None,
                    images_par_seconde: None,
                    journal: None,
                },
                Timestamp::now(),
            )
            .unwrap();
        };
        let etat = || lire(dossier.path()).sujet("aubepine").unwrap().etat();
        assert_eq!(etat(), Etat::AVoir);
        avis("2026-12-24-2000-world", Avis::Bon);
        assert_eq!(
            etat(),
            Etat::AVoir,
            "le niveau de Levels n'a pas encore été vu"
        );
        avis("2026-12-24-2130-levels", Avis::AReprendre);
        assert_eq!(etat(), Etat::AvisEnvoye);
        avis("2026-12-24-2130-levels", Avis::Bon);
        assert_eq!(etat(), Etat::Bon, "le dernier avis compte");
        deposer(
            dossier.path(),
            "aubepine",
            "2099-01-01-0000-levels",
            r#"{"sujet":"Aubépine","fil":"Levels","vues":[{"vue":"jouer","programme":"b.exe"}]}"#,
        );
        assert_eq!(etat(), Etat::AVoir, "un nouveau dépôt revient à voir");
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
                "« ../secret.md » sort du dossier du dépôt",
                "il manque « sang.mp4 »"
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
        assert_eq!(problemes(), ["il manque « sang.mp4 »"]);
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
        let avant = empreinte(dossier.path());
        assert_eq!(avant, empreinte(dossier.path()));
        std::fs::write(
            dossier
                .path()
                .join("aubepine/2026-12-24-2130-levels/niveau.exe"),
            "x",
        )
        .unwrap();
        assert_ne!(
            avant,
            empreinte(dossier.path()),
            "un fichier qui arrive se voit"
        );
    }
}
