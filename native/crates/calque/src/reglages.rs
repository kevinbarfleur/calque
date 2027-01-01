//! Ce que Calque retient d'une fois sur l'autre : sa fenêtre, ses couleurs, le dossier des livrables.
//!
//! Un seul fichier, `reglages.json`, dans le dossier de l'application. Un fichier absent ou abîmé
//! donne les réglages de départ : rien ici ne peut empêcher Calque de s'ouvrir.

use gpui_kit::{App, Global};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Le dossier de Calque, pour ses réglages et son journal. Les essais en donnent un autre.
const VARIABLE_DU_PROFIL: &str = "CALQUE_PROFIL";
const FICHIER: &str = "reglages.json";
/// Les changements s'écrivent ensemble, après ce délai.
const DELAI: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Couleurs {
    /// Comme Windows.
    #[default]
    Systeme,
    Clair,
    Sombre,
}

/// La place de la fenêtre, en pixels logiques.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cadre {
    pub x: f32,
    pub y: f32,
    pub largeur: f32,
    pub hauteur: f32,
    #[serde(default)]
    pub agrandie: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reglages {
    pub couleurs: Couleurs,
    pub cadre: Option<Cadre>,
    /// Le dossier des livrables, s'il a été choisi à la main.
    pub livrables: Option<PathBuf>,
    pub liste: bool,
    pub avis: bool,
    /// Le dernier dépôt ouvert, par sujet. Vide pour un sujet remis en non vu.
    pub vus: BTreeMap<String, String>,
    /// Un sujet jamais ouvert est nouveau si son dernier dépôt est arrivé après ce moment.
    pub vus_depuis: Option<Timestamp>,
    /// Les livrables ouverts qui restent en grand sur l'accueil, avec le dépôt qu'on y a vu. Absent chez
    /// quelqu'un dont Calque ne les gardait pas encore.
    pub gardes: Option<BTreeMap<String, String>>,
}

impl Default for Reglages {
    fn default() -> Self {
        Self {
            couleurs: Couleurs::default(),
            cadre: None,
            livrables: None,
            liste: true,
            avis: true,
            vus: BTreeMap::new(),
            vus_depuis: None,
            gardes: None,
        }
    }
}

impl Reglages {
    /// Ce dépôt, le dernier de son sujet, a déjà été vu.
    pub fn a_vu(&self, sujet: &str, depot: &str, arrive: Timestamp) -> bool {
        match self.vus.get(sujet) {
            Some(vu) => vu == depot,
            None => self.vus_depuis.is_none_or(|depuis| arrive <= depuis),
        }
    }

    pub fn marquer_vu(&mut self, sujet: &str, depot: &str) {
        self.vus.insert(sujet.to_string(), depot.to_string());
    }

    /// Le sujet redevient nouveau, quel que soit l'âge de son dernier dépôt.
    pub fn marquer_non_vu(&mut self, sujet: &str) {
        self.vus.insert(sujet.to_string(), String::new());
        self.ne_plus_garder(sujet);
    }

    /// Ce dépôt a été ouvert, et reste en grand sur l'accueil.
    pub fn garde(&self, sujet: &str, depot: &str) -> bool {
        (self.gardes.as_ref()).is_some_and(|gardes| gardes.get(sujet).is_some_and(|vu| vu == depot))
    }

    pub fn garder(&mut self, sujet: &str, depot: &str) {
        (self.gardes.get_or_insert_default()).insert(sujet.to_string(), depot.to_string());
    }

    pub fn ne_plus_garder(&mut self, sujet: &str) {
        if let Some(gardes) = &mut self.gardes {
            gardes.remove(sujet);
        }
    }
}

struct Gardes {
    reglages: Reglages,
    fichier: Option<PathBuf>,
    /// Une écriture attend déjà son tour.
    prevue: bool,
}

impl Global for Gardes {}

/// Le dossier de Calque sur cet ordinateur.
pub fn dossier() -> PathBuf {
    // Un essai ne touche jamais à celui de la personne qui travaille ici.
    if cfg!(test) {
        return std::env::temp_dir().join("calque-essais");
    }
    if let Some(dossier) = std::env::var_os(VARIABLE_DU_PROFIL) {
        return PathBuf::from(dossier);
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local).join("Calque");
    }
    std::env::var_os("HOME")
        .map(|maison| PathBuf::from(maison).join(".local/share/calque"))
        .unwrap_or_else(|| std::env::temp_dir().join("calque"))
}

/// Le dossier des livrables : celui qu'on demande, celui qu'on a choisi dans Calque, ou celui qui est à côté
/// du programme ou de son code. À défaut, `Calque\livrables` chez la personne, même s'il n'existe pas
/// encore : elle le trouve sans chercher, et enlever Calque n'y touche pas.
pub fn livrables(demande: Option<PathBuf>) -> PathBuf {
    if let Some(dossier) = demande.or_else(|| std::env::var_os("CALQUE_LIVRABLES").map(Into::into))
    {
        return dossier;
    }
    let programme = std::env::current_exe().ok();
    let a_cote = programme
        .as_deref()
        .and_then(Path::parent)
        .map(|dossier| dossier.join("livrables"));
    let maison = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    // Un Calque installé à part lit les livrables rangés avec son code.
    let du_code = maison.as_deref().map(|maison| {
        maison
            .join("Documents")
            .join("GitHub")
            .join("calque")
            .join("livrables")
    });
    lire(&dossier().join(FICHIER))
        .livrables
        .into_iter()
        .chain(a_cote)
        .chain(du_code)
        .find(|dossier| dossier.is_dir())
        .unwrap_or_else(|| {
            maison
                .map_or_else(dossier, |maison| maison.join("Calque"))
                .join("livrables")
        })
}

pub fn installer(cx: &mut App) {
    let fichier = dossier().join(FICHIER);
    let mut reglages = lire(&fichier);
    (reglages.vus_depuis).get_or_insert_with(|| dernier_passage(&fichier));
    cx.set_global(Gardes {
        reglages,
        fichier: Some(fichier),
        prevue: false,
    });
    cx.on_app_quit(|cx| {
        ecrire(cx);
        async {}
    })
    .detach();
}

/// Des réglages pour un essai : rien ne s'écrit.
#[cfg(test)]
pub fn d_essai(reglages: Reglages, cx: &mut App) {
    cx.set_global(Gardes {
        reglages,
        fichier: None,
        prevue: false,
    });
}

/// La dernière fois qu'on s'est servi de Calque : chaque sujet ouvert a changé ses réglages. Maintenant, si
/// c'est la première.
fn dernier_passage(fichier: &Path) -> Timestamp {
    (std::fs::metadata(fichier)
        .and_then(|infos| infos.modified())
        .ok())
    .and_then(|date| Timestamp::try_from(date).ok())
    .unwrap_or_else(Timestamp::now)
}

fn lire(fichier: &Path) -> Reglages {
    let Ok(texte) = std::fs::read_to_string(fichier) else {
        return Reglages::default();
    };
    serde_json::from_str(&texte).unwrap_or_else(|erreur| {
        log::warn!("the settings cannot be read, they start afresh: {erreur}");
        Reglages::default()
    })
}

pub fn lus(cx: &App) -> &Reglages {
    &cx.global::<Gardes>().reglages
}

/// Change les réglages, puis les écrit un peu plus tard.
pub fn changer(cx: &mut App, changer: impl FnOnce(&mut Reglages)) {
    let gardes = cx.global_mut::<Gardes>();
    let avant = gardes.reglages.clone();
    changer(&mut gardes.reglages);
    if gardes.reglages == avant || std::mem::replace(&mut gardes.prevue, true) {
        return;
    }
    cx.spawn(async move |cx| {
        cx.background_executor().timer(DELAI).await;
        cx.update(ecrire);
    })
    .detach();
}

/// Écrit tout de suite ce qui doit l'être.
fn ecrire(cx: &mut App) {
    let gardes = cx.global_mut::<Gardes>();
    if !std::mem::take(&mut gardes.prevue) {
        return;
    }
    let Some(fichier) = &gardes.fichier else {
        return;
    };
    if let Err(erreur) = poser(fichier, &gardes.reglages) {
        log::warn!("the settings could not be written: {erreur}");
    }
}

/// Écrit à côté puis renomme : une coupure ne laisse jamais un fichier à moitié écrit.
fn poser(fichier: &Path, reglages: &Reglages) -> std::io::Result<()> {
    if let Some(dossier) = fichier.parent() {
        std::fs::create_dir_all(dossier)?;
    }
    let provisoire = fichier.with_extension("tmp");
    std::fs::write(&provisoire, serde_json::to_string_pretty(reglages)?)?;
    std::fs::rename(provisoire, fichier)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_reglages_se_relisent_et_un_fichier_abime_repart_de_zero() {
        let dossier = tempfile::tempdir().unwrap();
        let fichier = dossier.path().join("profil").join("reglages.json");
        assert_eq!(lire(&fichier), Reglages::default());
        let reglages = Reglages {
            couleurs: Couleurs::Sombre,
            avis: false,
            ..Reglages::default()
        };
        poser(&fichier, &reglages).unwrap();
        assert_eq!(lire(&fichier), reglages);
        std::fs::write(&fichier, r#"{"couleurs":"clair"}"#).unwrap();
        let lus = lire(&fichier);
        assert_eq!(lus.couleurs, Couleurs::Clair);
        assert!(lus.liste, "un réglage absent garde sa valeur de départ");
        std::fs::write(&fichier, "{").unwrap();
        assert_eq!(lire(&fichier), Reglages::default());
    }

    #[test]
    fn un_sujet_remis_en_non_vu_le_reste_jusqu_a_ce_qu_on_le_rouvre() {
        let jour = |jour: &str| -> Timestamp { format!("{jour}T12:00:00Z").parse().unwrap() };
        let mut reglages = Reglages {
            vus_depuis: Some(jour("2026-12-20")),
            ..Reglages::default()
        };
        let (vieux, neuf) = (jour("2026-12-10"), jour("2026-12-25"));
        assert!(reglages.a_vu("cabane", "un", vieux));
        assert!(!reglages.a_vu("cabane", "un", neuf));
        reglages.marquer_vu("cabane", "un");
        assert!(reglages.a_vu("cabane", "un", neuf));
        // Même un vieux livrable, d'avant le premier jour de Calque.
        reglages.marquer_non_vu("cabane");
        assert!(!reglages.a_vu("cabane", "un", vieux));
        let relus: Reglages =
            serde_json::from_str(&serde_json::to_string(&reglages).unwrap()).unwrap();
        assert!(!relus.a_vu("cabane", "un", vieux));
        reglages.marquer_vu("cabane", "un");
        assert!(reglages.a_vu("cabane", "un", vieux));
    }

    #[test]
    fn un_livrable_garde_sur_l_accueil_ne_l_est_que_pour_ce_depot() {
        let mut reglages = Reglages::default();
        assert!(!reglages.garde("cabane", "un"));
        reglages.garder("cabane", "un");
        let mut relus: Reglages =
            serde_json::from_str(&serde_json::to_string(&reglages).unwrap()).unwrap();
        assert!(relus.garde("cabane", "un") && !relus.garde("cabane", "deux"));
        relus.ne_plus_garder("cabane");
        assert!(!relus.garde("cabane", "un"));
        assert!(
            relus.gardes.is_some(),
            "on ne recommence pas à remplir l'accueil"
        );
    }
}
