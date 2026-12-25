//! Le programme lui-même : un seul Calque ouvert à la fois, et la relève quand une nouvelle version est
//! posée à la place de celle qui tourne.

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// Dit au programme qui prend la relève d'attendre que l'ancien se ferme.
pub const RELEVE: &str = "--releve";
/// Combien de temps il attend : l'ancien peut avoir un niveau à fermer.
const PATIENCE: Duration = Duration::from_secs(15);
const VERROU: &str = "ouvert";
/// Le numéro de la fenêtre, pour qu'un second lancement la ramène devant.
const FENETRE: &str = "fenetre.txt";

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

/// Retient la fenêtre, pour les lancements suivants.
pub fn retenir_la_fenetre(dossier: &Path, poignee: isize) {
    if let Err(erreur) = std::fs::write(dossier.join(FENETRE), poignee.to_string()) {
        log::warn!("la fenêtre n'a pas pu être retenue : {erreur}");
    }
}

/// La fenêtre du Calque déjà ouvert.
pub fn fenetre_ouverte(dossier: &Path) -> Option<isize> {
    std::fs::read_to_string(dossier.join(FENETRE))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// La taille du fichier et sa date : ce qui change quand on le remplace.
type Empreinte = (u64, SystemTime);

fn empreinte(chemin: &Path) -> Option<Empreinte> {
    let infos = std::fs::metadata(chemin).ok()?;
    Some((infos.len(), infos.modified().ok()?))
}

/// Le fichier du programme, comme il était au lancement.
pub struct Programme {
    chemin: PathBuf,
    lance: Empreinte,
    vu: Option<Empreinte>,
}

impl Programme {
    pub fn en_marche() -> Option<Self> {
        Self::depuis(std::env::current_exe().ok()?)
    }

    fn depuis(chemin: PathBuf) -> Option<Self> {
        Some(Self {
            lance: empreinte(&chemin)?,
            chemin,
            vu: None,
        })
    }

    /// Une autre version a pris sa place. À demander de temps en temps : la réponse n'est oui que
    /// lorsque le fichier est pareil deux fois de suite, donc copié en entier.
    pub fn est_remplace(&mut self) -> bool {
        let maintenant = empreinte(&self.chemin);
        let pose = maintenant.is_some() && self.vu == maintenant;
        self.vu = maintenant;
        pose && maintenant != Some(self.lance)
    }

    /// Lance la version qui est maintenant sur le disque. Elle attend que celle-ci se ferme.
    pub fn passer_la_releve(&self) -> std::io::Result<()> {
        let arguments = std::env::args_os()
            .skip(1)
            // Le niveau demandé au premier lancement ne se relance pas.
            .filter(|argument| argument != "--jouer" && argument != RELEVE);
        std::process::Command::new(&self.chemin)
            .args(arguments)
            .arg(RELEVE)
            .spawn()
            .map(drop)
    }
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
    fn une_nouvelle_version_se_voit_une_fois_copiee() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("Calque.exe");
        std::fs::write(&chemin, "un").unwrap();
        let mut programme = Programme::depuis(chemin.clone()).unwrap();
        assert!(!programme.est_remplace() && !programme.est_remplace());
        // L'ancien est mis de côté, le nouveau s'écrit petit à petit.
        std::fs::rename(&chemin, dossier.path().join("Calque-ancien.exe")).unwrap();
        assert!(!programme.est_remplace());
        std::fs::write(&chemin, "deu").unwrap();
        assert!(!programme.est_remplace());
        std::fs::write(&chemin, "deux").unwrap();
        assert!(!programme.est_remplace(), "il grandit encore");
        assert!(programme.est_remplace());
        assert!(programme.est_remplace());
    }
}
