//! Le niveau qui tourne dans la fenêtre. Un seul à la fois.
//!
//! La fenêtre du niveau se pose au-dessus de celle de Calque, exactement sur sa zone. Rien de ce que
//! Calque dessine ne peut donc la couvrir : les boutons se rangent autour, jamais dessus. Quand on
//! passe à la carte ou aux dessins, elle se cache, et le niveau continue de tourner.

use live::{Fps, Handover, Keyboard, Launch, ScreenRect, Session, State};
use std::path::PathBuf;

/// Ce qui est lancé : un élément « jouer » d'un dépôt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cible {
    pub sujet: String,
    pub depot: String,
    pub rang: usize,
}

pub struct Jeu {
    pub cible: Cible,
    pub etat: State,
    pub cadence: Option<Fps>,
    pub clavier: Keyboard,
    session: Session,
    /// Maj+Échap rend la main à Calque tant que le niveau tourne.
    _maj_echap: Option<Handover>,
}

impl Jeu {
    pub fn lancer(
        cible: Cible,
        programme: PathBuf,
        projet: Option<PathBuf>,
        arguments: Vec<String>,
        taille: (u32, u32),
        fenetre: isize,
        muet: bool,
    ) -> Result<Self, String> {
        let lancement = Launch {
            program: programme,
            project: projet,
            size: taille,
            audible: !muet,
            log: journal(),
            extra: arguments,
        };
        let session = Session::start(&lancement, fenetre).map_err(|erreur| erreur.to_string())?;
        log::info!(
            "niveau lancé : {} ({}, dépôt {})",
            lancement.program.display(),
            cible.sujet,
            cible.depot
        );
        Ok(Self {
            cible,
            etat: State::Starting,
            cadence: None,
            clavier: Keyboard::Host,
            session,
            _maj_echap: Handover::start(fenetre, || {}),
        })
    }

    /// Regarde où en est le niveau. Rend vrai si quelque chose de visible a changé.
    pub fn regarder(&mut self) -> bool {
        let etat = self.session.poll();
        let cadence = self.session.fps();
        let clavier = self.session.keyboard();
        let change = etat != self.etat
            || cadence.map(|c| c.frames) != self.cadence.map(|c| c.frames)
            || clavier != self.clavier;
        if etat != self.etat {
            log::info!("niveau : {etat:?}");
        }
        self.etat = etat;
        self.cadence = cadence;
        self.clavier = clavier;
        change
    }

    /// Pose le niveau exactement sur sa zone, et le montre.
    pub fn poser(&mut self, zone: ScreenRect) {
        if !self.session.is_visible() {
            self.session.set_visible(true);
        }
        self.session.place(zone);
    }

    pub fn est_montre(&self) -> bool {
        self.session.is_visible()
    }

    pub fn cacher(&mut self) {
        if self.session.is_visible() {
            self.session.set_visible(false);
        }
    }

    /// Donne le clavier et la souris au niveau.
    pub fn donner_la_main(&self) {
        self.session.focus_game();
    }

    /// Ferme le niveau, sans faire attendre l'interface : Godot a quelques secondes pour ranger.
    pub fn arreter(self) {
        let session = self.session;
        std::thread::spawn(move || session.close(live::CLOSE_WAIT));
    }

    /// Ferme le niveau avant que Calque ne s'en aille.
    pub fn arreter_et_attendre(self) {
        self.session.close(std::time::Duration::from_secs(2));
    }
}

/// Où le niveau écrit ce qui lui arrive.
pub fn journal() -> PathBuf {
    crate::reglages::dossier().join("niveau.txt")
}
