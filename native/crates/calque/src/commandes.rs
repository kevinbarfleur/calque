//! Ce qu'un agent demande à Calque sans ouvrir de fenêtre : déposer un livrable, lire les avis, poser
//! la skill. De quoi travailler sur le même ordinateur, sans autre outil que `Calque.exe`.
//!
//! ```text
//! Calque.exe --verifier <dossier>   dit ce qui manque à un dépôt, sans rien ranger
//! Calque.exe --deposer <dossier>    le vérifie, puis en range une copie parmi les livrables
//! Calque.exe --avis [sujet]         les avis qui attendent une suite
//! Calque.exe --skill <projet>       pose dans un projet le mode d'emploi des agents
//! ```

use crate::bibliotheque::{self, Bibliotheque, Etat, Sujet, nom_de, reste_dans_le_depot};
use crate::depot::{self, Depot, Element, Genre};
use crate::document;
use crate::retours::{self, Avis, Retour};
use crate::systeme;
use crate::temps;
use jiff::{SignedDuration, Timestamp};
use serde_json::Value;
use std::fs::File;
use std::io::{BufReader, Read, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};

pub const AIDE: &str = "\
Calque.exe                        ouvre Calque
Calque.exe --verifier <dossier>   dit ce qui manque à un dépôt, sans rien ranger
Calque.exe --deposer <dossier>    le vérifie, puis en range une copie parmi les livrables
Calque.exe --avis [sujet]         les avis qui attendent une suite
Calque.exe --skill <projet>       pose la skill des agents dans un projet

--livrables <dossier>, en plus : un autre dossier de livrables que celui de Calque.";

/// La skill, dans le programme lui-même : elle dit toujours ce que cette version sait faire.
const SKILL: [(&str, &str); 7] = [
    ("SKILL.md", include_str!("../../../../skill/SKILL.md")),
    ("depot.md", include_str!("../../../../skill/depot.md")),
    ("document.md", include_str!("../../../../skill/document.md")),
    (
        "document/modele.html",
        include_str!("../../../../skill/document/modele.html"),
    ),
    ("jeu.md", include_str!("../../../../skill/jeu.md")),
    ("fiche.md", include_str!("../../../../skill/fiche.md")),
    ("calque.gd", include_str!("../../../../godot/calque.gd")),
];
/// La fiche du projet, que l'agent écrit une fois et que la personne peut corriger.
const FICHE: &str = "CALQUE.md";
/// La première version de Godot dont un jeu exporté s'ouvre dans une autre fenêtre (`--wid`).
const GODOT: (u32, u32) = (4, 4);

#[derive(Clone, Debug, PartialEq)]
pub enum Commande {
    Verifier(PathBuf),
    Deposer(PathBuf),
    Avis(Option<String>),
    Skill(PathBuf),
    Aide,
}

/// Fait ce qui est demandé. Rend ce qu'il faut écrire : `Err` si ça n'a pas pu se faire.
pub fn faire(commande: &Commande, livrables: &Path) -> Result<String, String> {
    match commande {
        Commande::Verifier(dossier) => {
            let examen = Examen::faire(dossier, livrables);
            examen.dire(|_, _| Ok("Tout est bon.".to_string()))
        }
        Commande::Deposer(dossier) => {
            let examen = Examen::faire(dossier, livrables);
            examen.dire(|depot, json| {
                let cible = ranger(dossier, depot, json, livrables, Timestamp::now())
                    .map_err(|erreur| format!("Rien n'est déposé : {erreur}"))?;
                Ok(format!(
                    "Déposé : {}\nCalque le montre dans les secondes qui suivent.",
                    cible.display()
                ))
            })
        }
        Commande::Avis(quoi) => Ok(avis(&bibliotheque::lire(livrables), quoi.as_deref())),
        Commande::Skill(projet) => poser_la_skill(projet),
        Commande::Aide => Ok(AIDE.to_string()),
    }
}

/// Un dossier regardé avant d'être déposé.
#[derive(Default)]
struct Examen {
    /// Le dépôt, et son fichier tel qu'il est écrit.
    depot: Option<(Depot, Value)>,
    /// Ce qui empêche de le déposer.
    erreurs: Vec<String>,
    /// Ce qui mérite un coup d'œil.
    remarques: Vec<String>,
}

impl Examen {
    fn faire(dossier: &Path, livrables: &Path) -> Self {
        let mut examen = Self::default();
        if let Err(erreur) = examen.lire(dossier, livrables) {
            examen.erreurs.push(erreur);
        }
        examen
    }

    /// Les remarques, puis la suite si rien ne s'y oppose.
    fn dire(
        &self,
        suite: impl FnOnce(&Depot, &Value) -> Result<String, String>,
    ) -> Result<String, String> {
        let mut dit: String = self
            .remarques
            .iter()
            .map(|remarque| format!("À savoir : {remarque}\n"))
            .collect();
        match &self.depot {
            Some((depot, json)) if self.erreurs.is_empty() => {
                suite(depot, json).map(|suite| dit + &suite)
            }
            _ => {
                dit.push_str("À corriger :");
                for erreur in &self.erreurs {
                    dit.push_str("\n- ");
                    dit.push_str(erreur);
                }
                Err(dit)
            }
        }
    }

    fn lire(&mut self, dossier: &Path, livrables: &Path) -> Result<(), String> {
        let fichier = dossier.join(depot::FICHIER);
        let texte = std::fs::read_to_string(&fichier)
            .map_err(|erreur| format!("{} ne se lit pas : {erreur}", fichier.display()))?;
        let (depot, problemes) = Depot::lire(&texte)?;
        let json: Value = serde_json::from_str(texte.trim_start_matches('\u{feff}'))
            .map_err(|e| e.to_string())?;
        self.erreurs.extend(problemes);
        self.champs_inconnus(&json);
        for (champ, valeur) in [("sujet", &depot.sujet), ("fil", &depot.fil)] {
            if cle(valeur).is_empty() {
                self.erreurs.push(format!("« {champ} » est vide"));
            }
        }
        if let Some(date) = depot.date.as_deref()
            && temps::lire(date).is_none()
        {
            self.erreurs.push(format!(
                "la date « {date} » ne se lit pas : écrire 2026-12-24T22:10:00Z, ou rien pour maintenant"
            ));
        }
        if depot.change.is_empty() {
            self.remarques
                .push("« change » est vide : rien ne dira ce qui est nouveau".to_string());
        }
        if depot.a_regarder.is_empty() {
            self.remarques.push(
                "« a_regarder » est vide : rien ne dira sur quoi un avis est attendu".to_string(),
            );
        }
        if depot.vues.is_empty() {
            self.erreurs
                .push("aucune vue : il n'y aurait rien à montrer".to_string());
        }
        if depot.paquet.is_some() {
            self.erreurs.push(
                "« paquet » est ajouté par l'outil qui emballe, jamais à la main".to_string(),
            );
        }
        for vue in &depot.vues {
            for (rang, element) in vue.elements.iter().enumerate() {
                let ou = if vue.elements.len() > 1 {
                    format!("{} {}", vue.genre.cle(), rang + 1)
                } else {
                    vue.genre.cle().to_string()
                };
                self.element(dossier, vue.genre, element, &ou);
            }
        }
        self.sans_style(dossier, &depot);
        self.inutiles(dossier, &depot);
        self.deja_la(&depot, livrables);
        self.depot = Some((depot, json));
        Ok(())
    }

    fn element(&mut self, dossier: &Path, genre: Genre, element: &Element, ou: &str) {
        const IMAGES: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp"];
        let formats: &[&str] = match genre {
            Genre::Carte | Genre::Dessins => IMAGES,
            Genre::Fiche => &["md", "txt"],
            Genre::Page => &["html", "htm"],
            Genre::Film => &["mp4", "webm"],
            Genre::Musique => &["mp3", "ogg", "wav", "m4a", "flac"],
            Genre::Jouer | Genre::Programme => &[],
        };
        let en_ligne = element
            .adresse
            .as_deref()
            .is_some_and(|adresse| adresse.starts_with("https://"));
        match (&element.fichier, genre) {
            (Some(fichier), _) => self.fichier(dossier, fichier, formats, ou),
            (None, Genre::Jouer | Genre::Programme) => {}
            (None, Genre::Page) if en_ligne => {}
            (None, Genre::Fiche) if !element.texte.is_empty() => {}
            (None, Genre::Page) => self.erreurs.push(format!(
                "{ou} : il faut un « fichier », ou une « adresse » en https"
            )),
            (None, _) => self.erreurs.push(format!("{ou} : il manque « fichier »")),
        }
        if let Some(affiche) = &element.affiche {
            self.fichier(dossier, affiche, IMAGES, &format!("{ou}, affiche"));
        }
        if matches!(genre, Genre::Jouer | Genre::Programme) {
            self.programme(dossier, genre, element, ou);
        }
        if genre == Genre::Carte {
            self.plan(element, ou);
        }
    }

    fn fichier(&mut self, dossier: &Path, fichier: &str, formats: &[&str], ou: &str) {
        let format = Path::new(fichier)
            .extension()
            .map(|format| format.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let erreur = if !reste_dans_le_depot(fichier) || fichier.contains('\\') {
            format!("« {fichier} » doit être un chemin du dossier, avec des barres /")
        } else if !dossier.join(fichier).is_file() {
            format!("il manque « {fichier} »")
        } else if !formats.is_empty() && !formats.contains(&format.as_str()) {
            format!(
                "Calque ne montre pas « {fichier} » : il lui faut {}",
                formats.join(", ")
            )
        } else {
            return;
        };
        self.erreurs.push(format!("{ou} : {erreur}"));
    }

    fn programme(&mut self, dossier: &Path, genre: Genre, element: &Element, ou: &str) {
        if element.programme.is_empty() {
            self.erreurs.push(format!("{ou} : il manque « programme »"));
            return;
        }
        let Some(programme) = systeme::trouver_programme(dossier, &element.programme) else {
            self.erreurs.push(format!(
                "{ou} : « {} » n'existe pas",
                element.programme.join(" », « ")
            ));
            return;
        };
        // Le dossier est copié ailleurs : un chemin qui en sort sans être complet ne mènerait plus à rien.
        if let Some(perdu) = element
            .programme
            .iter()
            .chain(&element.projet)
            .find(|chemin| {
                let entier = systeme::chemin_du_programme(Path::new(""), chemin);
                !entier.is_absolute() && !reste_dans_le_depot(chemin)
            })
        {
            self.erreurs.push(format!(
                "{ou} : « {perdu} » est hors du dossier : écrire son chemin complet"
            ));
        }
        if let Some(projet) = &element.projet {
            let projet = systeme::chemin_du_programme(dossier, projet);
            if !projet.join("project.godot").is_file() {
                self.erreurs.push(format!(
                    "{ou} : pas de project.godot dans {}",
                    projet.display()
                ));
            }
        } else if genre == Genre::Jouer {
            match version_de_godot(&programme) {
                Some(version) if version < GODOT => self.erreurs.push(format!(
                    "{ou} : ce jeu vient de Godot {}.{}. Calque montre dans sa fenêtre ceux de Godot {}.{} et plus récents",
                    version.0, version.1, GODOT.0, GODOT.1
                )),
                Some(_) => {}
                None => self.remarques.push(format!(
                    "{ou} : {} n'a ses données ni dedans ni à côté (.pck). S'il vient de Godot, il ne s'ouvrira pas",
                    nom_de(&programme)
                )),
            }
        }
    }

    fn plan(&mut self, etage: &Element, ou: &str) {
        match &etage.repere {
            None => self.remarques.push(format!(
                "{ou} : sans « repere », on perd l'endroit regardé en changeant de plan"
            )),
            Some(repere) if !repere.est_bon() => self.erreurs.push(format!(
                "{ou} : dans « repere », « pas » ne peut pas être nul"
            )),
            Some(_) => {}
        }
        for lieu in &etage.lieux {
            if lieu.sur_image(etage.repere.as_ref()).is_none() {
                self.erreurs.push(format!(
                    "{ou} : « {} » ne se place pas : donner x et z (x et y en 2D) avec un « repere », ou « pixel »",
                    lieu.nom
                ));
            }
        }
    }

    /// Un champ mal écrit, ou mal placé, ne se verrait nulle part : Calque passe dessus sans rien dire.
    fn champs_inconnus(&mut self, json: &Value) {
        const DEPOT: &[&str] = &[
            "sujet",
            "fil",
            "date",
            "titre",
            "change",
            "a_regarder",
            "vues",
            "paquet",
        ];
        const VUE: &[&str] = &["vue", "elements"];
        const ELEMENT: &[&str] = &[
            "titre",
            "texte",
            "fichier",
            "adresse",
            "repere",
            "hauteurs",
            "en_premier",
            "lieux",
            "sortes",
            "programme",
            "projet",
            "arguments",
            "affiche",
        ];
        let mut chercher = |objet: &Value, connus: &[&[&str]]| {
            for champ in objet.as_object().into_iter().flat_map(|objet| objet.keys()) {
                if connus.iter().any(|connus| connus.contains(&champ.as_str())) {
                    continue;
                }
                let remarque = if ELEMENT.contains(&champ.as_str()) {
                    format!("« {champ} » ne se lit que dans un élément, pas à côté de « elements »")
                } else {
                    format!("Calque ne connaît pas le champ « {champ} »")
                };
                if !self.remarques.contains(&remarque) {
                    self.remarques.push(remarque);
                }
            }
        };
        chercher(json, &[DEPOT]);
        for vue in json["vues"].as_array().into_iter().flatten() {
            match vue["elements"].as_array() {
                None => chercher(vue, &[VUE, ELEMENT]),
                Some(elements) => {
                    chercher(vue, &[VUE]);
                    for element in elements {
                        chercher(element, &[ELEMENT]);
                    }
                }
            }
        }
    }

    /// Une page qui ne prend pas le style des documents est une scène du jeu, ou un oubli.
    fn sans_style(&mut self, dossier: &Path, depot: &Depot) {
        let libres: Vec<String> = pages(depot)
            .filter(|page| document::dossier(dossier, page).is_none())
            .map(|page| format!("« {page} »"))
            .collect();
        if !libres.is_empty() {
            self.remarques.push(format!(
                "sans le style des documents : {}. C'est normal pour une scène du jeu ; pour un document, \
                 voir document.md",
                libres.join(", ")
            ));
        }
    }

    /// Une page ou un jeu ont des fichiers que `depot.json` ne cite pas. Ailleurs, c'est un oubli.
    fn inutiles(&mut self, dossier: &Path, depot: &Depot) {
        let mut cites = vec![depot::FICHIER.to_string()];
        for vue in &depot.vues {
            if matches!(vue.genre, Genre::Page | Genre::Jouer | Genre::Programme) {
                return;
            }
            for element in &vue.elements {
                cites.extend(element.fichier.iter().chain(&element.affiche).cloned());
            }
        }
        let inutiles: Vec<String> = fichiers(dossier)
            .into_iter()
            .filter(|fichier| !cites.contains(fichier))
            .collect();
        if let Some(premier) = inutiles.first() {
            self.remarques.push(format!(
                "aucune vue ne montre « {premier} »{}",
                match inutiles.len() {
                    1 => String::new(),
                    n => format!(", ni {} autres fichiers", n - 1),
                }
            ));
        }
    }

    /// Un nom écrit autrement ouvre un sujet à part, sans que personne l'ait voulu. Et seul le dernier
    /// dépôt se lit : ce que disaient les précédents, s'ils n'ont pas reçu d'avis, risque de n'être
    /// jamais vu.
    fn deja_la(&mut self, depot: &Depot, livrables: &Path) {
        let biblio = bibliotheque::lire(livrables);
        let Some(sujet) = biblio.sujet(&cle(&depot.sujet)) else {
            let autres: Vec<String> = biblio
                .sujets
                .iter()
                .map(|sujet| format!("« {} »", sujet.nom))
                .collect();
            if !autres.is_empty() {
                self.remarques.push(format!(
                    "« {} » est un nouveau sujet. Il y a déjà {}",
                    depot.sujet,
                    autres.join(", ")
                ));
            }
            return;
        };
        let depuis = Timestamp::now() - SignedDuration::from_hours(24);
        let titres: Vec<String> = sujet
            .depots
            .iter()
            .filter(|autre| autre.depot.fil == depot.fil && autre.date > depuis)
            .filter(|autre| sujet.dernier_avis(&autre.cle).is_none())
            .map(|autre| match autre.depot.titre.as_str() {
                "" => format!("« {} »", autre.cle),
                titre => format!("« {titre} »"),
            })
            .collect();
        if !titres.is_empty() {
            self.remarques.push(format!(
                "déjà déposé depuis un jour, sans avis : {}. Seul le dernier dépôt se lit : son « change » \
                 doit dire aussi ce que les autres apportaient",
                titres.join(", ")
            ));
        }
    }
}

/// Les fichiers des pages d'un dépôt.
fn pages(depot: &Depot) -> impl Iterator<Item = &str> {
    depot
        .vues
        .iter()
        .filter(|vue| vue.genre == Genre::Page)
        .flat_map(|vue| &vue.elements)
        .filter_map(|element| element.fichier.as_deref())
}

/// Un nom de dossier : « Le Port des Barques » devient « le-port-des-barques ».
fn cle(texte: &str) -> String {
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

/// Les fichiers d'un dossier, avec des barres `/`. Ce qui commence par un point reste chez l'agent.
fn fichiers(dossier: &Path) -> Vec<String> {
    fn chercher(dossier: &Path, avant: &str, trouves: &mut Vec<String>) {
        for entree in std::fs::read_dir(dossier).into_iter().flatten().flatten() {
            let chemin = entree.path();
            let nom = nom_de(&chemin);
            if nom.starts_with('.') {
                continue;
            }
            if chemin.is_dir() {
                chercher(&chemin, &format!("{avant}{nom}/"), trouves);
            } else {
                trouves.push(format!("{avant}{nom}"));
            }
        }
    }
    let mut trouves = Vec::new();
    chercher(dossier, "", &mut trouves);
    trouves.sort();
    trouves
}

/// Range une copie du dossier parmi les livrables, et rend sa place.
fn ranger(
    source: &Path,
    depot: &Depot,
    json: &Value,
    livrables: &Path,
    maintenant: Timestamp,
) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(livrables)?;
    if source
        .canonicalize()?
        .starts_with(livrables.canonicalize()?)
    {
        return Err(std::io::Error::other(
            "ce dossier est déjà parmi les livrables",
        ));
    }
    let date = depot
        .date
        .as_deref()
        .and_then(temps::lire)
        .unwrap_or(maintenant);
    let sujet = livrables.join(cle(&depot.sujet));
    let avant = bibliotheque::lire(livrables)
        .sujet(&cle(&depot.sujet))
        .map(|sujet| sujet.depots.iter().map(|d| d.dossier.clone()).collect())
        .unwrap_or_else(Vec::new);
    let nom = format!("{}-{}", temps::pour_un_depot(date), cle(&depot.fil));
    let cible = (1..)
        .map(|rang| match rang {
            1 => sujet.join(&nom),
            rang => sujet.join(format!("{nom}-{rang}")),
        })
        .find(|cible| !cible.exists())
        .expect("il reste toujours un nom");
    std::fs::create_dir_all(&cible)?;
    for fichier in fichiers(source) {
        if fichier == depot::FICHIER {
            continue;
        }
        let arrivee = cible.join(&fichier);
        if let Some(dossier) = arrivee.parent() {
            std::fs::create_dir_all(dossier)?;
        }
        copier(&source.join(&fichier), &arrivee, &fichier, &avant)?;
    }
    for page in pages(depot) {
        document::poser(&cible, page)?;
    }
    let mut json = json.clone();
    json["date"] = Value::String(date.strftime("%Y-%m-%dT%H:%M:%SZ").to_string());
    // En dernier : tant qu'il n'est pas là, Calque ne montre pas le dépôt.
    let provisoire = cible.join("depot.tmp");
    std::fs::write(&provisoire, serde_json::to_string_pretty(&json)?)?;
    std::fs::rename(provisoire, cible.join(depot::FICHIER))?;
    Ok(cible)
}

/// Copie un fichier, ou le partage avec un dépôt d'avant s'il est le même : un jeu exporté pèse cent
/// mégaoctets, et d'une version à l'autre seules ses données changent.
fn copier(de: &Path, vers: &Path, nom: &str, avant: &[PathBuf]) -> std::io::Result<()> {
    let taille = de.metadata()?.len();
    let deja = avant.iter().map(|depot| depot.join(nom)).find(|deja| {
        deja.metadata().is_ok_and(|infos| infos.len() == taille)
            && pareils(de, deja).unwrap_or(false)
    });
    if let Some(deja) = deja
        && std::fs::hard_link(deja, vers).is_ok()
    {
        return Ok(());
    }
    std::fs::copy(de, vers).map(drop)
}

fn pareils(un: &Path, autre: &Path) -> std::io::Result<bool> {
    const MORCEAU: usize = 1 << 16;
    let [mut un, mut autre] = [File::open(un)?, File::open(autre)?].map(BufReader::new);
    loop {
        let mut lus = [Vec::with_capacity(MORCEAU), Vec::with_capacity(MORCEAU)];
        un.by_ref().take(MORCEAU as u64).read_to_end(&mut lus[0])?;
        autre
            .by_ref()
            .take(MORCEAU as u64)
            .read_to_end(&mut lus[1])?;
        if lus[0] != lus[1] {
            return Ok(false);
        }
        if lus[0].is_empty() {
            return Ok(true);
        }
    }
}

/// La version de Godot qui a exporté un jeu, écrite au début de ses données : dans le fichier `.pck` à
/// côté du programme, ou à la fin du programme lui-même.
fn version_de_godot(programme: &Path) -> Option<(u32, u32)> {
    const MARQUE: &[u8] = b"GDPC";
    let mut donnees = File::open(programme.with_extension("pck")).ok();
    if donnees.is_none() {
        // À la fin du programme : les données, leur taille, et la marque une seconde fois.
        let mut dedans = File::open(programme).ok()?;
        dedans.seek(SeekFrom::End(-12)).ok()?;
        let mut fin = [0; 12];
        dedans.read_exact(&mut fin).ok()?;
        let taille = u64::from_le_bytes(fin[..8].try_into().ok()?);
        if &fin[8..] != MARQUE {
            return None;
        }
        let debut = i64::try_from(taille).ok()?.checked_add(12)?;
        dedans.seek(SeekFrom::End(-debut)).ok()?;
        donnees = Some(dedans);
    }
    // La marque, la version du format, puis celle de Godot.
    let mut tete = [0; 16];
    donnees?.read_exact(&mut tete).ok()?;
    let nombre = |ou: usize| Some(u32::from_le_bytes(tete[ou..ou + 4].try_into().ok()?));
    (&tete[..4] == MARQUE).then_some(())?;
    Some((nombre(8)?, nombre(12)?))
}

/// Les avis qui attendent une suite, avec leurs photos.
fn avis(biblio: &Bibliotheque, quoi: Option<&str>) -> String {
    let voulu = quoi.map(cle);
    let sujets: Vec<&Sujet> = biblio
        .sujets
        .iter()
        .filter(|sujet| voulu.as_ref().is_none_or(|voulu| *voulu == sujet.cle))
        .collect();
    if let (Some(quoi), true) = (quoi, sujets.is_empty()) {
        return format!("Aucun sujet ne s'appelle « {quoi} ».");
    }
    let mut dit = Vec::new();
    for sujet in &sujets {
        for retour in en_attente(sujet) {
            let titre = sujet
                .depots
                .iter()
                .find(|depot| depot.cle == retour.depot)
                .map_or("", |depot| depot.depot.titre.as_str());
            dit.push(retours::en_message(&sujet.nom, titre, retour));
        }
    }
    let mut texte = match dit.len() {
        0 => "Aucun avis n'attend de suite.".to_string(),
        1 => format!("Un avis attend une suite.\n\n{}", dit[0]),
        n => format!(
            "{n} avis attendent une suite.\n\n{}",
            dit.join("\n\n---\n\n")
        ),
    };
    let bons: Vec<String> = sujets
        .iter()
        .filter(|sujet| sujet.etat() == Etat::Bon)
        .map(|sujet| format!("« {} »", sujet.nom))
        .collect();
    if !bons.is_empty() {
        texte.push_str(&format!("\n\nC'est bon : {}.", bons.join(", ")));
    }
    texte
}

/// Les avis à reprendre d'un sujet, du plus ancien au plus récent : ceux qui parlent d'un dépôt encore
/// montré, et ceux arrivés depuis le dernier dépôt du même fil. Un « C'est bon » clôt ceux d'avant.
fn en_attente(sujet: &Sujet) -> Vec<&Retour> {
    let montres: Vec<&str> = sujet
        .vues(None)
        .iter()
        .map(|vue| vue.depot.cle.as_str())
        .collect();
    let mut attendent: Vec<&Retour> = sujet
        .retours
        .iter()
        .enumerate()
        .filter(|(rang, retour)| {
            // Les plus récents sont devant.
            let clos = sujet.retours[..*rang]
                .iter()
                .any(|apres| apres.depot == retour.depot && apres.avis == Avis::Bon);
            let suivi = sujet
                .depots
                .iter()
                .any(|depot| depot.depot.fil == retour.fil && retour.quand() < Some(depot.date));
            retour.avis == Avis::AReprendre
                && !clos
                && (montres.contains(&retour.depot.as_str()) || !suivi)
        })
        .map(|(_, retour)| retour)
        .collect();
    attendent.reverse();
    attendent
}

/// Pose la skill dans un projet, là où Claude Code la cherche. Un dossier `skills` la reçoit directement.
fn poser_la_skill(projet: &Path) -> Result<String, String> {
    if !projet.is_dir() {
        return Err(format!("{} n'est pas un dossier.", projet.display()));
    }
    let entier = std::path::absolute(projet).unwrap_or_else(|_| projet.to_path_buf());
    let skills = if nom_de(&entier) == "skills" {
        entier.clone()
    } else {
        entier.join(".claude").join("skills")
    };
    let skill = skills.join("calque");
    let style = skill.join("document");
    let textes = SKILL.map(|(nom, texte)| (skill.join(nom), texte.as_bytes()));
    let document = document::FICHIERS.map(|(nom, contenu)| (style.join(nom), contenu));
    std::fs::create_dir_all(&style)
        .and_then(|()| {
            textes
                .iter()
                .chain(&document)
                .try_for_each(|(chemin, contenu)| std::fs::write(chemin, contenu))
        })
        .map_err(|erreur| {
            format!(
                "La skill n'a pas pu se poser dans {} : {erreur}",
                skill.display()
            )
        })?;
    let mut dit = format!("La skill est dans {}.\n", skill.display());
    if entier.join(FICHE).is_file() {
        dit.push_str(&format!("La fiche du projet, {FICHE}, est déjà écrite."));
    } else {
        dit.push_str(&format!(
            "Lis SKILL.md, puis écris la fiche du projet, {FICHE}, comme fiche.md l'explique."
        ));
    }
    Ok(dit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::retours::Nouveau;

    /// Un dossier à déposer : `depot.json`, et des fichiers.
    fn preparer(json: &str, fichiers: &[(&str, &[u8])]) -> tempfile::TempDir {
        let dossier = tempfile::tempdir().unwrap();
        std::fs::write(dossier.path().join(depot::FICHIER), json).unwrap();
        for (nom, contenu) in fichiers {
            let chemin = dossier.path().join(nom);
            std::fs::create_dir_all(chemin.parent().unwrap()).unwrap();
            std::fs::write(chemin, contenu).unwrap();
        }
        dossier
    }

    /// Le début des données d'un jeu, comme Godot les écrit.
    fn donnees(majeure: u32, mineure: u32) -> Vec<u8> {
        let mut donnees = b"GDPC".to_vec();
        for nombre in [3, majeure, mineure, 0] {
            donnees.extend(u32::to_le_bytes(nombre));
        }
        donnees
    }

    const COMBAT: &str = r#"{ "sujet": "Les combats", "fil": "Règles", "titre": "Trois combats",
        "change": "Les archers visent mieux.", "a_regarder": "Trop court ?",
        "vues": [ { "vue": "jouer", "elements": [
            { "titre": "Un", "programme": "jeu/Combat.exe", "arguments": ["--", "--combat", "1"] },
            { "titre": "Deux", "programme": "jeu/Combat.exe" } ] } ] }"#;

    #[test]
    fn un_depot_se_range_puis_se_relit() {
        let livrables = tempfile::tempdir().unwrap();
        let ici = livrables.path().join("livrables");
        let jeu = donnees(4, 8);
        let source = preparer(
            COMBAT,
            &[
                ("jeu/Combat.exe", b"MZ".as_slice()),
                ("jeu/Combat.pck", jeu.as_slice()),
                (".git/config", b"prive".as_slice()),
            ],
        );
        let deposer = Commande::Deposer(source.path().to_path_buf());
        let dit = faire(&deposer, &ici).unwrap();
        assert!(dit.starts_with("Déposé : "), "{dit}");
        let biblio = bibliotheque::lire(&ici);
        let depot = &biblio.sujet("les-combats").unwrap().depots[0];
        assert!(depot.cle.ends_with("-regles"), "{}", depot.cle);
        assert_eq!(depot.problemes, Vec::<String>::new());
        assert!(
            depot.depot.date.is_some(),
            "la date est écrite pour l'agent"
        );
        assert_eq!(depot.chemin("jeu/Combat.exe").metadata().unwrap().len(), 2);
        assert!(!depot.chemin(".git").exists());
        // Une seconde livraison dans la même minute a sa place, et rappelle la première.
        let dit = faire(&deposer, &ici).unwrap();
        assert!(dit.contains("sans avis : « Trois combats »"), "{dit}");
        assert_eq!(bibliotheque::lire(&ici).sujets[0].depots.len(), 2);
        // Un nom écrit autrement ouvrirait un sujet à part.
        let autre = preparer(
            r#"{ "sujet": "Combats", "fil": "Règles", "vues": [ { "vue": "fiche", "texte": "Ici." } ] }"#,
            &[],
        );
        let dit = faire(&Commande::Verifier(autre.path().into()), &ici).unwrap();
        assert!(
            dit.contains("« Combats » est un nouveau sujet. Il y a déjà « Les combats »"),
            "{dit}"
        );
        // Ce qui est déjà rangé ne se range pas deux fois.
        let encore = Commande::Deposer(depot.dossier.clone());
        assert!(faire(&encore, &ici).unwrap_err().contains("déjà parmi"));
    }

    #[test]
    fn tout_ce_qui_manque_se_dit_d_un_coup() {
        let vide = tempfile::tempdir().unwrap();
        let verifier = |json: &str, fichiers: &[(&str, &[u8])]| {
            let source = preparer(json, fichiers);
            faire(&Commande::Verifier(source.path().into()), vide.path())
        };
        let dit = verifier(
            r#"{ "sujet": " ", "fil": "Règles", "date": "hier", "auteur": "moi", "vues": [
                { "vue": "carte", "fichier": "plan.png", "lieux": [ { "nom": "Le camp", "x": 1, "y": 2 } ] },
                { "vue": "dessins", "affiche": "a.png", "elements": [ { "fichier": "a.psd" }, { "fichiers": "b.png" } ] },
                { "vue": "page", "adresse": "http://exemple.fr" },
                { "vue": "jouer", "programme": "../Combat.exe" },
                { "vue": "hologramme" } ] }"#,
            &[("plan.png", b"".as_slice()), ("a.psd", b"".as_slice())],
        )
        .unwrap_err();
        for attendu in [
            "« sujet » est vide",
            "la date « hier » ne se lit pas",
            "carte : « Le camp » ne se place pas",
            "dessins 1 : Calque ne montre pas « a.psd » : il lui faut png,",
            "dessins 2 : il manque « fichier »",
            "page : il faut un « fichier », ou une « adresse » en https",
            "jouer : « ../Combat.exe » n'existe pas",
            "hologramme",
            "À savoir : « change » est vide",
            "ne connaît pas le champ « auteur »",
            "ne connaît pas le champ « fichiers »",
            "« affiche » ne se lit que dans un élément",
        ] {
            assert!(dit.contains(attendu), "« {attendu} » manque dans :\n{dit}");
        }
        assert!(verifier("{", &[]).unwrap_err().contains("depot.json"));
        let dit = verifier(
            r#"{ "sujet": "Les unités", "fil": "Dessin", "change": "Deux.", "a_regarder": ["Leur taille."],
                 "vues": [ { "vue": "dessins", "fichier": "a.png" } ] }"#,
            &[("a.png", b"".as_slice()), ("b.png", b"".as_slice())],
        );
        assert_eq!(
            dit.unwrap(),
            "À savoir : aucune vue ne montre « b.png »\nTout est bon."
        );
        assert!(!vide.path().join("les-unites").exists());
    }

    #[test]
    fn un_jeu_trop_ancien_se_reconnait_a_ses_donnees() {
        let dossier = tempfile::tempdir().unwrap();
        let programme = dossier.path().join("Combat.exe");
        std::fs::write(&programme, "MZ, et rien derrière").unwrap();
        assert_eq!(version_de_godot(&programme), None);
        std::fs::write(dossier.path().join("Combat.pck"), donnees(4, 3)).unwrap();
        assert_eq!(version_de_godot(&programme), Some((4, 3)));
        std::fs::remove_file(dossier.path().join("Combat.pck")).unwrap();
        // Les données dans le programme : derrière elles, leur taille et la marque.
        let dedans = donnees(4, 6);
        let mut entier = b"MZ".to_vec();
        entier.extend(&dedans);
        entier.extend((dedans.len() as u64).to_le_bytes());
        entier.extend(b"GDPC");
        std::fs::write(&programme, entier).unwrap();
        assert_eq!(version_de_godot(&programme), Some((4, 6)));
    }

    #[test]
    fn un_fichier_deja_livre_ne_prend_pas_deux_fois_sa_place() {
        let dossier = tempfile::tempdir().unwrap();
        let ecrire = |nom: &str, contenu: &[u8]| {
            let chemin = dossier.path().join(nom);
            std::fs::create_dir_all(chemin.parent().unwrap()).unwrap();
            std::fs::write(&chemin, contenu).unwrap();
            chemin
        };
        let long = vec![7_u8; 200_000];
        ecrire("avant/jeu.exe", &long);
        let avant = [dossier.path().join("avant")];
        let vers = dossier.path().join("copie.exe");
        copier(&ecrire("neuf.exe", &long), &vers, "jeu.exe", &avant).unwrap();
        assert_eq!(std::fs::read(&vers).unwrap(), long);
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt as _;
            assert_eq!(vers.metadata().unwrap().nlink(), 2, "partagé, pas copié");
        }
        let mut autre = long.clone();
        autre[199_999] = 8;
        let vers = dossier.path().join("autre.exe");
        copier(&ecrire("neuf.exe", &autre), &vers, "jeu.exe", &avant).unwrap();
        assert_eq!(std::fs::read(&vers).unwrap(), autre);
    }

    #[test]
    fn les_avis_en_attente_sont_ceux_sans_suite() {
        let racine = tempfile::tempdir().unwrap();
        let deposer = |fil: &str, quand: &str, vue: &str| {
            let json = format!(
                r#"{{ "sujet": "Les combats", "fil": "{fil}", "titre": "{fil} {vue}", "date": "{quand}",
                      "vues": [ {{ "vue": "{vue}", "texte": "x" }} ] }}"#
            );
            let (depot, _) = Depot::lire(&json).unwrap();
            let json = serde_json::from_str(&json).unwrap();
            let source = tempfile::tempdir().unwrap();
            let ou = ranger(
                source.path(),
                &depot,
                &json,
                racine.path(),
                Timestamp::now(),
            )
            .unwrap();
            nom_de(&ou)
        };
        let donner = |depot: &str, avis: Avis, texte: &str, quand: &str| {
            let nouveau = Nouveau {
                depot: depot.into(),
                fil: "Règles".into(),
                avis,
                texte: texte.into(),
                reponses: Vec::new(),
                vue: None,
                photos: Vec::new(),
                ou: None,
                images_par_seconde: None,
                journal: None,
            };
            let sujet = racine.path().join("les-combats");
            retours::enregistrer(&sujet, &nouveau, temps::lire(quand).unwrap()).unwrap();
        };
        let attendent = || {
            let biblio = bibliotheque::lire(racine.path());
            let textes = en_attente(&biblio.sujets[0]);
            textes.iter().map(|r| r.texte.clone()).collect::<Vec<_>>()
        };
        let un = deposer("Règles", "2026-12-24T10:00:00Z", "fiche");
        donner(&un, Avis::AReprendre, "trop long", "2026-12-24T11:00:00Z");
        donner(&un, Avis::AReprendre, "et trop dur", "2026-12-24T11:05:00Z");
        assert_eq!(attendent(), ["trop long", "et trop dur"]);
        // Une suite est arrivée ; l'avis donné juste après, sur l'ancien, compte encore.
        let deux = deposer("Règles", "2026-12-24T12:00:00Z", "fiche");
        assert_eq!(attendent(), Vec::<String>::new());
        donner(
            &un,
            Avis::AReprendre,
            "l'ancien était mieux",
            "2026-12-24T12:01:00Z",
        );
        assert_eq!(attendent(), ["l'ancien était mieux"]);
        // Une autre vue ne répond pas à un avis sur la fiche.
        donner(
            &deux,
            Avis::AReprendre,
            "manque un titre",
            "2026-12-24T12:30:00Z",
        );
        deposer("Règles", "2026-12-24T13:00:00Z", "page");
        assert_eq!(attendent(), ["manque un titre"]);
        let dit = avis(&bibliotheque::lire(racine.path()), Some("les Combats"));
        assert!(dit.starts_with("Un avis attend une suite.\n\nmanque un titre\n\n(Depuis Calque : Les combats, « Règles fiche »"), "{dit}");
        assert!(avis(&bibliotheque::lire(racine.path()), Some("autre")).contains("Aucun sujet"));
        donner(&deux, Avis::Bon, "", "2026-12-24T14:00:00Z");
        assert_eq!(attendent(), Vec::<String>::new());
    }

    #[test]
    fn la_skill_se_pose_ou_claude_code_la_cherche() {
        let projet = tempfile::tempdir().unwrap();
        let dit = faire(&Commande::Skill(projet.path().into()), Path::new("")).unwrap();
        assert!(dit.contains("écris la fiche du projet"), "{dit}");
        let skill = projet.path().join(".claude/skills/calque");
        let texte = std::fs::read_to_string(skill.join("SKILL.md")).unwrap();
        assert!(texte.starts_with("---\nname: calque\n"));
        // On arrive à chacun de ses fichiers en suivant un lien, et chaque lien mène à l'un d'eux.
        let liens: Vec<&str> = SKILL
            .iter()
            .flat_map(|(_, texte)| texte.split("](").skip(1))
            .map(|suite| suite.split(')').next().unwrap())
            .collect();
        for (nom, _) in SKILL.iter().skip(1) {
            assert!(liens.contains(nom), "rien ne mène à {nom}");
        }
        for lien in liens {
            assert!(skill.join(lien).is_file(), "{lien} n'est pas posé");
        }
        for (nom, contenu) in document::FICHIERS {
            assert_eq!(
                std::fs::read(skill.join("document").join(nom)).unwrap(),
                contenu
            );
        }
        std::fs::write(projet.path().join(FICHE), "# Le jeu").unwrap();
        let dit = faire(&Commande::Skill(projet.path().into()), Path::new("")).unwrap();
        assert!(dit.contains("déjà écrite"), "{dit}");
        let ailleurs = projet.path().join("skills");
        std::fs::create_dir(&ailleurs).unwrap();
        faire(&Commande::Skill(ailleurs.clone()), Path::new("")).unwrap();
        assert!(ailleurs.join("calque/jeu.md").is_file());
        assert!(faire(&Commande::Skill(projet.path().join("rien")), Path::new("")).is_err());
    }

    #[test]
    fn les_exemples_de_la_skill_se_lisent() {
        let exemples: Vec<&str> = SKILL
            .iter()
            .flat_map(|(_, texte)| texte.split("```json\n").skip(1))
            .map(|suite| suite.split("```").next().unwrap())
            .collect();
        assert!(exemples.len() > 10, "{} exemples", exemples.len());
        for exemple in exemples {
            let mut json: Value = serde_json::from_str(exemple)
                .unwrap_or_else(|erreur| panic!("{erreur} dans :\n{exemple}"));
            if json.get("vues").is_none() {
                json =
                    serde_json::json!({ "sujet": "Les combats", "fil": "Règles", "vues": [json] });
            }
            let (_, problemes) = Depot::lire(&json.to_string()).unwrap();
            assert_eq!(problemes, Vec::<String>::new(), "{exemple}");
            let mut examen = Examen::default();
            examen.champs_inconnus(&json);
            assert_eq!(examen.remarques, Vec::<String>::new(), "{exemple}");
        }
    }

    /// Les mots entre guillemets de chaque `class="…"` d'un texte.
    fn classes(texte: &str) -> impl Iterator<Item = &str> {
        texte
            .split("class=\"")
            .skip(1)
            .flat_map(|suite| suite.split('"').next().unwrap().split_whitespace())
    }

    #[test]
    fn la_skill_ne_nomme_que_des_pieces_du_style() {
        let texte = |nom: &str| SKILL.iter().find(|(autre, _)| *autre == nom).unwrap().1;
        let style: String = document::FICHIERS[..2]
            .iter()
            .map(|(_, contenu)| std::str::from_utf8(contenu).unwrap())
            .collect();
        let connue = |classe: &str| {
            style
                .match_indices(&format!(".{classe}"))
                .any(|(ou, trouve)| {
                    let apres = style[ou + trouve.len()..].chars().next();
                    !apres.is_some_and(|lettre| lettre.is_alphanumeric() || "-_".contains(lettre))
                })
        };
        let exemples: Vec<&str> = texte("document.md")
            .split("```html\n")
            .skip(1)
            .map(|suite| suite.split("```").next().unwrap())
            .chain([texte("document/modele.html")])
            .collect();
        assert!(exemples.len() > 5, "{} exemples", exemples.len());
        for classe in exemples.iter().flat_map(|exemple| classes(exemple)) {
            assert!(connue(classe), "« {classe} » n'est pas dans le style");
        }
        // Et le modèle demande bien le style, là où Calque le pose.
        let modele = preparer(
            "{}",
            &[("page.html", texte("document/modele.html").as_bytes())],
        );
        let ici = modele.path().join("calque");
        assert_eq!(document::dossier(modele.path(), "page.html"), Some(ici));
    }

    #[test]
    fn un_document_se_depose_avec_son_style() {
        let livrables = tempfile::tempdir().unwrap();
        let source = preparer(
            r#"{ "sujet": "Les combats", "fil": "Règles", "change": "Le bilan.", "a_regarder": "Le titre.",
                 "vues": [ { "vue": "page", "elements": [
                    { "titre": "Le bilan", "fichier": "bilan/page.html" }, { "titre": "Un essai", "fichier": "essai.html" } ] } ] }"#,
            &[
                (
                    "bilan/page.html",
                    br#"<link rel="stylesheet" href="calque/document.css">"#.as_slice(),
                ),
                ("essai.html", b"<canvas></canvas>".as_slice()),
            ],
        );
        let dit = faire(&Commande::Deposer(source.path().into()), livrables.path()).unwrap();
        assert!(
            dit.contains("sans le style des documents : « essai.html »."),
            "{dit}"
        );
        let biblio = bibliotheque::lire(livrables.path());
        let range = &biblio.sujets[0].depots[0];
        assert!(range.chemin("bilan/calque/document.css").is_file());
        assert!(!range.chemin("calque").exists());
        assert!(
            !source.path().join("bilan/calque").exists(),
            "le dossier de l'agent reste le sien"
        );
    }

    #[test]
    fn un_nom_devient_un_dossier() {
        assert_eq!(cle("Le Port des Barques"), "le-port-des-barques");
        assert_eq!(cle("  L'œil, « Été » n° 2 !"), "l-oeil-ete-n-2");
        assert_eq!(cle("E\u{301}te\u{301}"), "ete");
        assert_eq!(cle("…"), "");
    }
}
