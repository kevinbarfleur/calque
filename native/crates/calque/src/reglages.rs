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
    /// Le dernier sujet ouvert.
    pub sujet: Option<String>,
    /// Les dossiers de la liste ouverts (`true`) ou repliés à la main.
    pub rayons: BTreeMap<String, bool>,
    /// Le dernier dépôt ouvert, par sujet.
    pub vus: BTreeMap<String, String>,
    /// Un sujet jamais ouvert est nouveau si son dernier dépôt est arrivé après ce moment.
    pub vus_depuis: Option<Timestamp>,
}

impl Default for Reglages {
    fn default() -> Self {
        Self {
            couleurs: Couleurs::default(),
            cadre: None,
            livrables: None,
            liste: true,
            avis: true,
            sujet: None,
            rayons: BTreeMap::new(),
            vus: BTreeMap::new(),
            vus_depuis: None,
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
        log::warn!("les réglages sont illisibles, ils repartent de zéro : {erreur}");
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
        log::warn!("les réglages n'ont pas pu être écrits : {erreur}");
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
            sujet: Some("aubepine".into()),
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
}
