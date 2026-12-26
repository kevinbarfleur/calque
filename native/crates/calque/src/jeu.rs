//! Le niveau qui tourne dans la fenêtre. Un seul à la fois.
//!
//! La fenêtre du niveau se pose au-dessus de celle de Calque, exactement sur sa zone. Rien de ce que
//! Calque dessine ne peut donc la couvrir : les boutons se rangent autour, jamais dessus. Quand on
//! passe à la carte ou aux dessins, elle se cache, et le niveau continue de tourner.

use crate::lien::{Lien, Position};
use live::{Fps, Handover, Hotkey, Keyboard, Launch, ScreenRect, Session, State};
use std::cell::Cell;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Le temps qu'un niveau ouvert peut prendre pour se relier à la carte.
const PATIENCE: Duration = Duration::from_secs(15);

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
    /// Ce que la carte sait du joueur. `None` si la porte n'a pas pu s'ouvrir : le niveau se joue
    /// quand même.
    lien: Option<Lien>,
    /// Depuis quand le joueur attend d'être emmené quelque part, tant que le niveau n'est pas relié.
    attente: Cell<Option<Instant>>,
    /// Maj + Échap, Ctrl + Tab et Ctrl + P, prises au niveau tant qu'il a le clavier.
    touches: Option<Handover>,
    /// La fenêtre de Calque est à l'écran. Réduite, elle ne montre rien, même sur la vue du niveau.
    a_l_ecran: bool,
    /// Ce que le niveau sait : on le voit, ou non.
    vu: Cell<bool>,
}

impl Jeu {
    /// `sur_touche` est appelé hors du fil de l'interface, une fois le clavier revenu à Calque si la
    /// touche le demande.
    #[allow(clippy::too_many_arguments)]
    pub fn lancer(
        cible: Cible,
        programme: PathBuf,
        projet: Option<PathBuf>,
        arguments: Vec<String>,
        zone: ScreenRect,
        fenetre: isize,
        muet: bool,
        sur_touche: impl Fn(Hotkey) + Send + 'static,
    ) -> Result<Self, String> {
        let lien = Lien::ouvrir()
            .inspect_err(|erreur| log::warn!("pas de lien avec le niveau : {erreur}"))
            .ok();
        let lancement = Launch {
            program: programme,
            project: projet,
            zone,
            audible: !muet,
            log: journal(),
            link: lien.as_ref().map(Lien::port),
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
            lien,
            attente: Cell::new(None),
            touches: Handover::start(fenetre, sur_touche),
            a_l_ecran: true,
            vu: Cell::new(true),
        })
    }

    /// Regarde où en est le niveau. Rend vrai si quelque chose de visible a changé.
    pub fn regarder(&mut self) -> bool {
        let etat = self.session.poll();
        let cadence = self.session.fps();
        let clavier = self.session.keyboard();
        if let Some(touches) = &self.touches {
            touches.arm(clavier == Keyboard::Game);
        }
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
            self.dire_si_on_le_voit();
        }
        self.session.place(zone);
    }

    pub fn est_montre(&self) -> bool {
        self.session.is_visible()
    }

    pub fn cacher(&mut self) {
        if self.session.is_visible() {
            self.session.set_visible(false);
            self.dire_si_on_le_voit();
        }
    }

    /// La fenêtre de Calque vient d'être réduite, ou de revenir. Réduite, le niveau se tait et ne dessine
    /// plus : il laisse l'ordinateur à ce qu'on fait pendant ce temps.
    pub fn a_l_ecran(&mut self, oui: bool) {
        self.a_l_ecran = oui;
        self.dire_si_on_le_voit();
    }

    fn dire_si_on_le_voit(&self) {
        let vu = self.a_l_ecran && self.session.is_visible();
        if self.vu.replace(vu) != vu
            && let Some(lien) = &self.lien
        {
            lien.montrer(vu);
        }
    }

    /// Où est le joueur, si le niveau sait le dire.
    pub fn position(&self) -> Option<Position> {
        self.lien.as_ref()?.position()
    }

    /// Où on en est, dans les mots du jeu. Vide s'il n'en dit rien.
    pub fn mots(&self) -> String {
        self.lien.as_ref().map(Lien::mots).unwrap_or_default()
    }

    /// Le niveau sait emmener le joueur quelque part.
    pub fn sait_aller(&self) -> bool {
        self.lien.as_ref().is_some_and(Lien::est_branche)
    }

    /// Emmène le joueur à cet endroit, tout de suite ou dès que le niveau est prêt.
    pub fn aller(&self, ou: [f64; 3]) {
        if let Some(lien) = &self.lien {
            lien.aller(ou);
            self.attente.set(Some(Instant::now()));
        }
    }

    /// On a demandé à être emmené quelque part, et le niveau, déjà ouvert, ne sait pas le faire.
    pub fn est_sourd(&self) -> bool {
        self.etat == State::Running
            && !self.sait_aller()
            && self
                .attente
                .get()
                .is_some_and(|depuis| depuis.elapsed() > PATIENCE)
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
        self.session.close(Duration::from_secs(2));
    }
}

/// Où le niveau écrit ce qui lui arrive.
pub fn journal() -> PathBuf {
    crate::reglages::dossier().join("niveau.txt")
}
