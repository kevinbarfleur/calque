//! Le programme lui-même : un seul Calque ouvert à la fois, ce qu'un agent lui demande, et la relève
//! quand une nouvelle version arrive.
//!
//! Calque est installé dans `%LOCALAPPDATA%\Programs\Calque`. Une nouvelle version se pose à côté du
//! dossier des livrables, que les fils peuvent atteindre : Calque la voit, la propose, puis la met à sa
//! propre place. Il se voit aussi remplacé sur place.

use crate::bibliotheque::cle;
use crate::depot::Genre;
use crate::systeme;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// Dit au programme qui prend la relève d'attendre que l'ancien se ferme.
pub const RELEVE: &str = "--releve";
/// Ouvre Calque dans la barre des tâches, sans rien montrer : un agent l'a réveillé.
pub const REDUIT: &str = "--reduit";
/// Un lien suivi dans un navigateur, tel que Windows le donne.
pub const OUVRIR: &str = "--ouvrir";
/// Combien de temps il attend : l'ancien peut avoir un niveau à fermer.
const PATIENCE: Duration = Duration::from_secs(15);
const VERROU: &str = "ouvert";
/// Le numéro de la fenêtre, pour qu'un second lancement la ramène devant.
const FENETRE: &str = "fenetre.txt";
/// Le chemin de Calque. La skill des agents le lit.
const OU: &str = "programme.txt";
/// Ce qu'un agent demande de montrer.
const MONTRER: &str = "montrer.json";
/// Le temps qu'un Calque ouvert met au plus à prendre la demande.
pub const REPONSE: Duration = Duration::from_secs(5);
/// Une nouvelle version, à côté du dossier des livrables.
const LIVRE: &str = "Calque.exe";
/// L'ancienne version, le temps qu'elle se ferme.
const AVANT: &str = "Calque-avant.exe";

pub enum Place {
    /// La place est à nous tant que ce fichier reste ouvert. Windows la libère aussi quand le
    /// programme s'arrête mal. Sans fichier, le verrou n'a pas pu se poser : on s'ouvre quand même.
    Libre(Option<File>),
    /// Un autre Calque l'a déjà.
    Occupee,
}

pub fn prendre_la_place(dossier: &Path, releve: bool) -> Place {
    prendre(dossier, if releve { PATIENCE } else { Duration::ZERO })
}

fn prendre(dossier: &Path, patience: Duration) -> Place {
    let _ = std::fs::create_dir_all(dossier);
    let Ok(verrou) = File::create(dossier.join(VERROU)) else {
        return Place::Libre(None);
    };
    let debut = Instant::now();
    loop {
        match verrou.try_lock() {
            Ok(()) => return Place::Libre(Some(verrou)),
            Err(TryLockError::Error(_)) => return Place::Libre(None),
            Err(TryLockError::WouldBlock) if debut.elapsed() >= patience => return Place::Occupee,
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

/// Ouvre Calque s'il est fermé, réduit et sans prendre la main : ce qu'un agent vient de livrer attend la
/// personne sur l'accueil. Vrai s'il a fallu l'ouvrir.
pub fn reveiller(dossier: &Path) -> std::io::Result<bool> {
    if !matches!(prendre_la_place(dossier, false), Place::Libre(Some(_))) {
        return Ok(false);
    }
    systeme::lancer_pour_un_agent(&std::env::current_exe()?, REDUIT).map(|()| true)
}

/// Retient la fenêtre, pour les lancements suivants.
pub fn retenir_la_fenetre(dossier: &Path, poignee: isize) {
    if let Err(erreur) = std::fs::write(dossier.join(FENETRE), poignee.to_string()) {
        log::warn!("the window could not be remembered: {erreur}");
    }
}

/// Écrit où est ce programme : un agent qui travaille sur cet ordinateur le trouve par là. L'installeur
/// l'écrit aussi.
pub fn dire_ou_il_est(dossier: &Path) {
    let dit = std::env::current_exe().and_then(|programme| dire(dossier, &programme));
    if let Err(erreur) = dit {
        log::warn!("the program's location could not be written: {erreur}");
    }
}

/// Pareil, sauf si ce qui est écrit mène déjà à un Calque. Un agent qui l'a cherché sur tout l'ordinateur ne
/// le cherche ainsi qu'une fois.
pub fn se_faire_trouver(dossier: &Path) {
    if ou_il_est(dossier).is_none() {
        dire_ou_il_est(dossier);
    }
}

fn dire(dossier: &Path, programme: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dossier)?;
    std::fs::write(dossier.join(OU), programme.display().to_string())
}

/// Le Calque dont la place est écrite, s'il y est encore.
fn ou_il_est(dossier: &Path) -> Option<PathBuf> {
    let ecrit = std::fs::read_to_string(dossier.join(OU)).ok()?;
    Some(PathBuf::from(ecrit.trim())).filter(|programme| programme.is_file())
}

/// La fenêtre du Calque déjà ouvert.
pub fn fenetre_ouverte(dossier: &Path) -> Option<isize> {
    std::fs::read_to_string(dossier.join(FENETRE))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Ce qu'un agent demande de montrer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Demande {
    /// L'accueil, où l'on voit ce qui est nouveau.
    Accueil,
    /// Ce que montre un lien que la personne vient de suivre.
    Lien(Lien),
    #[serde(untagged)]
    Vue(AVoir),
}

/// Une vue d'un sujet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AVoir {
    pub sujet: String,
    pub vue: Genre,
    /// L'élément de la vue. Absent : celui que Calque montrerait.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rang: Option<usize>,
}

/// La page qui ouvre Calque depuis un lien ordinaire (`docs/index.html`). Presque aucun outil ne rend un
/// lien `calque://` cliquable ; tous le font d'une adresse web. Ce qu'on y montre est après le « # », que
/// le navigateur garde pour lui : le site n'en sait rien.
const PAGE: &str = "https://kevinbarfleur.github.io/calque/";
/// Ce que Windows confie à Calque quand la page le demande.
pub const PROTOCOLE: &str = "calque";

impl AVoir {
    /// Le lien à donner à la personne. `calque/page/2` : le sujet, la vue, et l'élément à partir de 1.
    pub fn lien(&self) -> String {
        let rang = self
            .rang
            .map(|rang| format!("/{}", rang + 1))
            .unwrap_or_default();
        format!("{PAGE}#{}/{}{rang}", self.sujet, self.vue.cle())
    }
}

/// Un lien suivi par la personne. Il peut venir de n'importe quelle page web : il ne sait que montrer une
/// vue, jamais rien lancer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Lien {
    pub sujet: String,
    #[serde(default)]
    pub vue: Option<Genre>,
    #[serde(default)]
    pub rang: Option<usize>,
}

impl Lien {
    pub fn lire(adresse: &str) -> Option<Self> {
        let chemin = adresse
            .trim()
            .strip_prefix(PROTOCOLE)?
            .strip_prefix(':')?
            .trim_start_matches('/');
        let mut mots = chemin.split('/').filter(|mot| !mot.is_empty());
        // Un nom de sujet n'a que des lettres simples, des chiffres et des tirets.
        let sujet = mots.next().filter(|sujet| *sujet == cle(sujet))?;
        Some(Self {
            sujet: sujet.to_string(),
            vue: mots.next().and_then(Genre::depuis),
            rang: (mots.next())
                .and_then(|numero| numero.parse::<usize>().ok())
                .and_then(|numero| numero.checked_sub(1)),
        })
    }
}

/// Demande au Calque ouvert de montrer quelque chose. Vrai s'il a pris la demande. Sinon elle attend : il la
/// prendra en s'ouvrant.
pub fn demander(dossier: &Path, demande: &Demande, patience: Duration) -> std::io::Result<bool> {
    std::fs::create_dir_all(dossier)?;
    let chemin = dossier.join(MONTRER);
    let provisoire = chemin.with_extension("tmp");
    std::fs::write(&provisoire, serde_json::to_string(demande)?)?;
    std::fs::rename(provisoire, &chemin)?;
    let debut = Instant::now();
    while chemin.exists() {
        if debut.elapsed() >= patience {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(true)
}

/// La demande qui attend, s'il y en a une. Elle ne se prend qu'une fois.
pub fn prendre_la_demande(dossier: &Path) -> Option<Demande> {
    let chemin = dossier.join(MONTRER);
    let texte = std::fs::read(&chemin).ok()?;
    std::fs::remove_file(&chemin).ok()?;
    serde_json::from_slice(&texte)
        .inspect_err(|erreur| log::warn!("unreadable request: {erreur}"))
        .ok()
}

/// La taille du fichier et sa date : ce qui change quand on le remplace.
type Empreinte = (u64, SystemTime);

fn empreinte(chemin: &Path) -> Option<Empreinte> {
    let infos = std::fs::metadata(chemin).ok()?;
    Some((infos.len(), infos.modified().ok()?))
}

/// Le programme qui tourne, et son fichier tel qu'il était au lancement.
#[derive(Clone)]
pub struct Programme {
    chemin: PathBuf,
    lance: Empreinte,
}

impl Programme {
    pub fn en_marche() -> Option<Self> {
        Self::depuis(std::env::current_exe().ok()?)
    }

    fn depuis(chemin: PathBuf) -> Option<Self> {
        Some(Self {
            lance: empreinte(&chemin)?,
            chemin,
        })
    }

    fn avant(&self) -> PathBuf {
        self.chemin.with_file_name(AVANT)
    }

    /// Met la nouvelle version à la place de celle-ci, si elle attend ailleurs, puis la lance. Elle
    /// attendra que celle-ci se ferme. Si elle ne s'ouvre pas, celle-ci reprend sa place.
    pub fn passer_la_releve(&self, nouvelle: &Path) -> std::io::Result<()> {
        if nouvelle == self.chemin {
            return self.relancer();
        }
        // Windows laisse renommer un programme qui tourne, jamais l'écraser.
        std::fs::rename(&self.chemin, self.avant())?;
        std::fs::copy(nouvelle, &self.chemin)
            .and_then(|_| self.relancer())
            .inspect_err(|_| {
                let _ = std::fs::rename(self.avant(), &self.chemin);
            })
    }

    fn relancer(&self) -> std::io::Result<()> {
        let arguments = std::env::args_os()
            .skip(1)
            // Le niveau demandé au premier lancement ne se relance pas.
            .filter(|argument| argument != "--jouer" && argument != RELEVE && argument != REDUIT)
            .take_while(|argument| argument != OUVRIR);
        std::process::Command::new(&self.chemin)
            .args(arguments)
            .arg(RELEVE)
            .spawn()
            .map(drop)
    }
}

/// Un fichier déjà vu, et s'il est nouveau. `None` tant qu'il n'a pas été comparé.
struct Vu {
    empreinte: Empreinte,
    nouveau: Option<bool>,
}

/// Guette une nouvelle version de Calque : à la place de celle qui tourne, ou à côté des livrables.
pub struct Veille {
    programme: Programme,
    vus: HashMap<PathBuf, Vu>,
}

impl Veille {
    pub fn de(programme: Programme) -> Self {
        Self {
            programme,
            vus: HashMap::new(),
        }
    }

    /// La nouvelle version, si elle est là. À demander de temps en temps, hors du fil de l'interface.
    pub fn chercher(&mut self, livrables: &Path) -> Option<PathBuf> {
        // Celle d'avant la relève ne peut s'effacer qu'une fois fermée.
        let _ = std::fs::remove_file(self.programme.avant());
        let ici = self.programme.chemin.clone();
        let livre = livrables
            .parent()
            .map(|dossier| dossier.join(LIVRE))
            .filter(|livre| *livre != ici);
        [Some(ici), livre]
            .into_iter()
            .flatten()
            .find(|chemin| self.est_nouveau(chemin))
    }

    fn est_nouveau(&mut self, chemin: &Path) -> bool {
        let Some(empreinte) = empreinte(chemin) else {
            self.vus.remove(chemin);
            return false;
        };
        let programme = &self.programme;
        match self.vus.get_mut(chemin) {
            // Pareil deux fois de suite, donc copié en entier : on peut le comparer.
            Some(vu) if vu.empreinte == empreinte => {
                if vu.nouveau.is_none() {
                    vu.nouveau = if chemin == programme.chemin {
                        Some(empreinte != programme.lance)
                    } else {
                        differents(chemin, &programme.chemin).ok()
                    };
                }
                vu.nouveau == Some(true)
            }
            _ => {
                let vu = Vu {
                    empreinte,
                    nouveau: None,
                };
                self.vus.insert(chemin.to_path_buf(), vu);
                false
            }
        }
    }
}

fn differents(un: &Path, autre: &Path) -> std::io::Result<bool> {
    Ok(
        std::fs::metadata(un)?.len() != std::fs::metadata(autre)?.len()
            || std::fs::read(un)? != std::fs::read(autre)?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_seul_calque_a_la_fois() {
        let dossier = tempfile::tempdir().unwrap();
        let profil = dossier.path().join("profil");
        let Place::Libre(Some(premier)) = prendre(&profil, Duration::ZERO) else {
            panic!("la première fois, la place est libre");
        };
        assert!(matches!(prendre(&profil, Duration::ZERO), Place::Occupee));
        retenir_la_fenetre(&profil, 1234);
        assert_eq!(fenetre_ouverte(&profil), Some(1234));
        // Celui qui prend la relève attend que l'ancien s'en aille.
        let ancien = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(premier);
        });
        assert!(matches!(
            prendre(&profil, Duration::from_secs(5)),
            Place::Libre(Some(_))
        ));
        ancien.join().unwrap();
    }

    #[test]
    fn un_lien_mene_a_une_vue_et_a_rien_d_autre() {
        let vue = AVoir {
            sujet: "les-batailles".into(),
            vue: Genre::Dessins,
            rang: Some(1),
        };
        let web = vue.lien();
        assert!(web.starts_with("https://") && web.ends_with("/#les-batailles/dessins/2"));
        // La page web change seulement le début de l'adresse.
        let suivi = format!("calque://{}", web.split_once('#').unwrap().1);
        let lien = Lien::lire(&suivi).unwrap();
        assert_eq!(
            lien,
            Lien {
                sujet: vue.sujet.clone(),
                vue: Some(vue.vue),
                rang: vue.rang,
            }
        );
        // Windows ajoute parfois une barre à la fin.
        assert_eq!(Lien::lire("calque://combats/").unwrap().sujet, "combats");
        assert_eq!(Lien::lire("calque://combats/inconnue/0").unwrap().vue, None);
        for faux in [
            "",
            "calque://",
            "calque://../x",
            "calque://C:/x",
            "https://a.fr",
        ] {
            assert_eq!(Lien::lire(faux), None, "{faux}");
        }
        // Une demande se relit telle qu'elle a été écrite.
        for demande in [Demande::Lien(lien), Demande::Vue(vue), Demande::Accueil] {
            let texte = serde_json::to_string(&demande).unwrap();
            assert_eq!(serde_json::from_str::<Demande>(&texte).unwrap(), demande);
        }
    }

    #[test]
    fn la_place_du_programme_s_ecrit_si_rien_n_y_mene() {
        let dossier = tempfile::tempdir().unwrap();
        let profil = dossier.path().join("profil");
        let moi = std::env::current_exe().unwrap();
        assert_eq!(ou_il_est(&profil), None);
        se_faire_trouver(&profil);
        assert_eq!(ou_il_est(&profil), Some(moi.clone()));
        // Un autre Calque, bien là, garde la place. Parti, il la perd.
        let autre = dossier.path().join("Calque.exe");
        std::fs::write(&autre, "un autre").unwrap();
        dire(&profil, &autre).unwrap();
        se_faire_trouver(&profil);
        assert_eq!(ou_il_est(&profil), Some(autre.clone()));
        std::fs::remove_file(&autre).unwrap();
        se_faire_trouver(&profil);
        assert_eq!(ou_il_est(&profil), Some(moi));
    }

    #[test]
    fn une_demande_attend_que_calque_la_prenne() {
        let dossier = tempfile::tempdir().unwrap();
        let profil = dossier.path().join("profil");
        assert_eq!(prendre_la_demande(&profil), None);
        let demande = Demande::Vue(AVoir {
            sujet: "aubepine".into(),
            vue: Genre::Carte,
            rang: Some(1),
        });
        // Calque est fermé : elle attend, et la suivante la remplace.
        assert!(!demander(&profil, &demande, Duration::ZERO).unwrap());
        let demande = Demande::Accueil;
        assert!(!demander(&profil, &demande, Duration::ZERO).unwrap());
        assert_eq!(prendre_la_demande(&profil), Some(demande.clone()));
        assert_eq!(prendre_la_demande(&profil), None, "une seule fois");
        // Une vue s'écrit comme avant l'accueil : un Calque et une skill d'âges différents se comprennent.
        let texte = r#"{"sujet":"aubepine","vue":"carte"}"#;
        std::fs::write(profil.join(MONTRER), texte).unwrap();
        let demande = Demande::Vue(AVoir {
            sujet: "aubepine".into(),
            vue: Genre::Carte,
            rang: None,
        });
        assert_eq!(serde_json::to_string(&demande).unwrap(), texte);
        assert_eq!(prendre_la_demande(&profil), Some(demande.clone()));
        // Calque est ouvert : il la prend.
        let ouvert = std::thread::spawn({
            let profil = profil.clone();
            move || {
                (0..200).find_map(|_| {
                    std::thread::sleep(Duration::from_millis(10));
                    prendre_la_demande(&profil)
                })
            }
        });
        assert!(demander(&profil, &demande, Duration::from_secs(5)).unwrap());
        assert_eq!(ouvert.join().unwrap(), Some(demande));
    }

    #[test]
    fn une_version_posee_sur_place_se_voit_une_fois_copiee() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Calque.exe");
        std::fs::write(&chemin, "un").unwrap();
        let livrables = dossier.path().join("livrables");
        let mut veille = Veille::de(Programme::depuis(chemin.clone()).unwrap());
        let mut chercher = || veille.chercher(&livrables);
        assert_eq!((chercher(), chercher()), (None, None));
        // L'ancien est mis de côté, le nouveau s'écrit petit à petit.
        std::fs::rename(&chemin, dossier.path().join("mis-de-cote.exe")).unwrap();
        assert_eq!(chercher(), None);
        std::fs::write(&chemin, "deu").unwrap();
        assert_eq!(chercher(), None);
        std::fs::write(&chemin, "deux").unwrap();
        assert_eq!(chercher(), None, "il grandit encore");
        assert_eq!(chercher(), Some(chemin.clone()));
        assert_eq!(chercher(), Some(chemin));
    }

    #[test]
    fn une_version_posee_a_cote_des_livrables_se_voit_si_elle_est_differente() {
        let installe = tempfile::tempdir().unwrap();
        let depot = tempfile::tempdir().unwrap();
        let chemin = installe.path().join("Calque.exe");
        let livre = depot.path().join("Calque.exe");
        let livrables = depot.path().join("livrables");
        std::fs::write(&chemin, "0.3").unwrap();
        let mut veille = Veille::de(Programme::depuis(chemin).unwrap());
        let mut chercher = || veille.chercher(&livrables);
        assert_eq!((chercher(), chercher()), (None, None), "rien n'est arrivé");
        std::fs::write(&livre, "0.3").unwrap();
        assert_eq!((chercher(), chercher()), (None, None), "c'est la même");
        std::fs::write(&livre, "0.4").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&livre)
            .unwrap()
            .set_modified(SystemTime::now() + Duration::from_secs(60))
            .unwrap();
        assert_eq!((chercher(), chercher()), (None, Some(livre)));
    }

    /// Deux petits programmes à la place de Calque : le nouveau écrit qu'il est là.
    #[cfg(unix)]
    #[test]
    fn la_nouvelle_version_prend_la_place_de_l_ancienne_ou_la_lui_rend() {
        use std::os::unix::fs::PermissionsExt as _;
        let installe = tempfile::tempdir().unwrap();
        let depot = tempfile::tempdir().unwrap();
        let chemin = installe.path().join("Calque.exe");
        let livre = depot.path().join("Calque.exe");
        let preuve = depot.path().join("preuve");
        std::fs::write(&chemin, "l'ancien").unwrap();
        let programme = Programme::depuis(chemin.clone()).unwrap();

        std::fs::write(&livre, "ceci n'est pas un programme").unwrap();
        assert!(programme.passer_la_releve(&livre).is_err());
        assert_eq!(std::fs::read_to_string(&chemin).unwrap(), "l'ancien");

        let ecrit = format!("#!/bin/sh\necho \"$@\" > '{}'\n", preuve.display());
        std::fs::write(&livre, &ecrit).unwrap();
        std::fs::set_permissions(&livre, std::fs::Permissions::from_mode(0o755)).unwrap();
        programme.passer_la_releve(&livre).unwrap();
        assert_eq!(std::fs::read_to_string(&chemin).unwrap(), ecrit);
        assert!(programme.avant().exists());
        let vu = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            std::fs::read_to_string(&preuve).is_ok_and(|texte| texte.trim().ends_with(RELEVE))
        });
        assert!(
            vu,
            "la nouvelle version s'est lancée, et sait qu'elle prend la relève"
        );

        let mut veille = Veille::de(Programme::depuis(chemin).unwrap());
        assert_eq!(veille.chercher(&depot.path().join("livrables")), None);
        assert!(!programme.avant().exists(), "l'ancienne s'en va");
    }
}
