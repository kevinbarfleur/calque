//! La fenêtre : la liste des sujets, le sujet ouvert, et l'avis de Kévin.
//!
//! Au centre, un bouton passe d'une vue à l'autre du même sujet : le niveau jouable, sa carte, ses
//! dessins, sa fiche. Chaque vue vient du dernier dépôt qui l'apporte, et la colonne de droite parle
//! toujours du dépôt de la vue montrée : l'avis part au fil qui l'a faite.
//!
//! Ce fichier tient l'état et ce qui le change. Le dessin est à côté : `liste`, `avis`, `planche`
//! (les images), `pages` (les pages, les films, la musique), `vues` (le reste), `entete` (le haut de
//! la fenêtre).

mod avis;
mod entete;
mod liste;
mod pages;
mod planche;
mod vues;

use crate::Demandes;
use crate::apparence;
use crate::assemblage;
use crate::bibliotheque::{self, Bibliotheque, Sujet, VueMontree};
use crate::depot::Genre;
use crate::images::{self, Images, Lecture};
use crate::jeu::{Cible, Jeu};
use crate::reglages::{self, Cadre};
use crate::systeme;
use crate::web::Web;
use gpui_kit::component::TitleBar;
use gpui_kit::component::input::TextareaState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, PathPromptOptions,
    Pixels, Render, SharedString, Styled as _, Window, WindowBackgroundAppearance, WindowBounds,
    WindowOptions, div, point, px, size,
};
use planche::{Glisse, Regard};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use ui::tokens::{space, text};
use ui::{ActiveTheme as _, IconButton, IconName, Segment, Segmented};

use entete::{BoutonsDeFenetre, DansLEntete as _, Deplace as _, vide};

/// La taille de la fenêtre la première fois, et la plus petite permise.
const TAILLE: (f32, f32) = (1480., 920.);
const TAILLE_MINIMALE: (f32, f32) = (900., 560.);
/// À quel rythme le dossier des livrables est relu.
const RELECTURE: Duration = Duration::from_secs(2);
/// À quel rythme le niveau est surveillé.
const RYTHME_DU_JEU: Duration = Duration::from_millis(100);

/// Une zone de la fenêtre, mesurée quand elle se dessine.
type Zone = Rc<Cell<Option<Bounds<Pixels>>>>;

/// Ce que dit la ligne sous les boutons de l'avis.
#[derive(Clone, Debug, PartialEq)]
struct Message {
    texte: SharedString,
    rate: bool,
}

impl Message {
    fn fait(texte: impl Into<SharedString>) -> Self {
        Self {
            texte: texte.into(),
            rate: false,
        }
    }

    fn rate(texte: impl Into<SharedString>) -> Self {
        Self {
            texte: texte.into(),
            rate: true,
        }
    }
}

/// Une photo jointe à un avis pas encore envoyé.
#[derive(Clone)]
struct Photo {
    png: Arc<Vec<u8>>,
    vignette: Arc<gpui_kit::RenderImage>,
}

/// Un gros fichier en train d'être recollé, ou qui n'a pas pu l'être.
enum Recollage {
    EnCours { fait: Arc<AtomicU64>, total: u64 },
    Rate(SharedString),
}

pub struct Fenetre {
    focus: FocusHandle,
    muet: bool,
    racine: PathBuf,
    biblio: Arc<Bibliotheque>,
    /// L'empreinte de ce qui est montré ; zéro tant que rien n'a été lu.
    empreinte: u64,
    ouvert: Option<String>,
    /// L'ancienne version regardée, par sujet.
    versions: HashMap<String, String>,
    /// La vue choisie, par sujet.
    genres: HashMap<String, Genre>,
    /// L'élément montré, par sujet et par vue.
    rangs: HashMap<(String, Genre), usize>,

    images: Images,
    /// Comment chaque image est regardée. Les étages d'une carte partagent le même regard.
    regards: HashMap<PathBuf, Regard>,
    glisse: Option<Glisse>,
    /// Le lieu choisi sur une carte : son image et son rang.
    lieu: Option<(PathBuf, usize)>,
    /// Les sortes de lieux cachées, par sujet.
    sortes_cachees: HashSet<(String, String)>,
    fiches: HashMap<PathBuf, Result<SharedString, SharedString>>,
    zone: Zone,

    champ: Entity<TextareaState>,
    /// Les avis en cours d'écriture, par dépôt.
    brouillons: HashMap<String, Brouillon>,
    /// Le dépôt dont le brouillon est dans le champ.
    brouillon_montre: Option<String>,
    message: Option<Message>,

    jeu: Option<Jeu>,
    erreur_du_jeu: Option<(Cible, SharedString)>,
    /// Le moteur de pages, dès qu'une page, un film ou une musique a été montré.
    web: Option<Web>,
    /// Un lancement demandé en ligne de commande, tant qu'il n'a pas eu lieu.
    a_jouer: bool,
    recollages: HashMap<PathBuf, Recollage>,
}

/// Un avis pas encore envoyé.
#[derive(Clone, Default)]
struct Brouillon {
    texte: String,
    photos: Vec<Photo>,
}

/// Ce que montre le centre : le sujet ouvert, ses vues, et celle qui est choisie.
struct Montre<'a> {
    sujet: &'a Sujet,
    vues: Vec<VueMontree<'a>>,
    vue: Option<VueMontree<'a>>,
    rang: usize,
}

/// Ouvre la fenêtre là où elle était.
pub fn ouvrir(demandes: Demandes, cx: &mut App) {
    let options = WindowOptions {
        window_bounds: Some(place(reglages::lus(cx).cadre, cx)),
        window_background: WindowBackgroundAppearance::Blurred,
        window_min_size: Some(size(px(TAILLE_MINIMALE.0), px(TAILLE_MINIMALE.1))),
        ..TitleBar::window_options()
    };
    let ouverte = gpui_kit::open_window(options, cx, move |window, cx| {
        window.set_window_title("Calque");
        apparence::suivre(window);
        cx.new(|cx| Fenetre::new(demandes, window, cx))
    });
    cx.spawn(async move |cx| {
        if let Err(erreur) = ouverte.await {
            log::error!("la fenêtre ne s'est pas ouverte : {erreur:#}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

/// La place gardée si elle est encore sur un écran, sinon le milieu de l'écran principal.
fn place(cadre: Option<Cadre>, cx: &App) -> WindowBounds {
    if let Some(cadre) = cadre {
        let bornes = Bounds {
            origin: point(px(cadre.x), px(cadre.y)),
            size: size(
                px(cadre.largeur.max(TAILLE_MINIMALE.0)),
                px(cadre.hauteur.max(TAILLE_MINIMALE.1)),
            ),
        };
        // Il suffit que la barre du haut se voie pour pouvoir rattraper la fenêtre.
        let poignee = point(bornes.center().x, bornes.origin.y + px(10.));
        if cx
            .displays()
            .iter()
            .any(|ecran| ecran.visible_bounds().contains(&poignee))
        {
            return if cadre.agrandie {
                WindowBounds::Maximized(bornes)
            } else {
                WindowBounds::Windowed(bornes)
            };
        }
    }
    let mut taille = size(px(TAILLE.0), px(TAILLE.1));
    if let Some(ecran) = cx.primary_display() {
        let place = ecran.visible_bounds().size;
        taille.width = taille.width.min(place.width * 0.95);
        taille.height = taille.height.min(place.height * 0.95);
    }
    WindowBounds::Windowed(Bounds::centered(None, taille, cx))
}

/// Le dossier des livrables : celui qu'on demande, celui qu'on a choisi, celui à côté du programme,
/// ou celui du dépôt Calque sur l'ordinateur de Kévin.
fn trouver_livrables(demande: Option<PathBuf>, choisi: Option<&PathBuf>) -> PathBuf {
    if let Some(dossier) = demande.or_else(|| std::env::var_os("CALQUE_LIVRABLES").map(Into::into))
    {
        return dossier;
    }
    if let Some(dossier) = choisi.filter(|dossier| dossier.is_dir()) {
        return dossier.clone();
    }
    if let Some(voisin) = std::env::current_exe()
        .ok()
        .and_then(|programme| Some(programme.parent()?.join("livrables")))
        .filter(|dossier| dossier.is_dir())
    {
        return voisin;
    }
    let maison = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_default();
    maison
        .join("Documents")
        .join("GitHub")
        .join("calque")
        .join("livrables")
}

impl Focusable for Fenetre {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Fenetre {
    fn new(demandes: Demandes, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let reglages = reglages::lus(cx).clone();
        let ouvert = demandes.sujet.or(reglages.sujet);
        let mut genres = HashMap::new();
        if let (Some(sujet), Some(vue)) = (&ouvert, demandes.vue) {
            genres.insert(sujet.clone(), vue);
        }
        let champ = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(4, 14)
                .placeholder("Ce qui va, ce qui ne va pas…")
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.observe_window_bounds(window, |this, window, cx| {
            this.replacer_le_jeu(window);
            this.replacer_la_page(window);
            retenir_la_place(window, cx);
        })
        .detach();
        // Le niveau ne survit pas à Calque.
        cx.on_app_quit(|this, _| {
            if let Some(jeu) = this.jeu.take() {
                jeu.arreter_et_attendre();
            }
            async {}
        })
        .detach();
        cx.on_window_closed(|cx, _| cx.quit()).detach();

        let this = Self {
            focus,
            muet: demandes.muet,
            racine: trouver_livrables(demandes.livrables, reglages.livrables.as_ref()),
            biblio: Arc::default(),
            empreinte: 0,
            ouvert,
            versions: HashMap::new(),
            genres,
            rangs: HashMap::new(),
            images: Images::default(),
            regards: HashMap::new(),
            glisse: None,
            lieu: None,
            sortes_cachees: HashSet::new(),
            fiches: HashMap::new(),
            zone: Rc::default(),
            champ,
            brouillons: HashMap::new(),
            brouillon_montre: None,
            message: None,
            jeu: None,
            erreur_du_jeu: None,
            web: None,
            a_jouer: demandes.jouer,
            recollages: HashMap::new(),
        };
        log::info!("livrables : {}", this.racine.display());
        this.relire(window, cx);
        this
    }

    /// Relit le dossier des livrables tant que la fenêtre vit, et ne redessine que s'il a changé.
    fn relire(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let Ok((racine, connue)) =
                    this.read_with(cx, |this, _| (this.racine.clone(), this.empreinte))
                else {
                    break;
                };
                let lue = cx
                    .background_executor()
                    .spawn(async move {
                        let empreinte = bibliotheque::empreinte(&racine);
                        (empreinte != connue)
                            .then(|| (empreinte, Arc::new(bibliotheque::lire(&racine))))
                    })
                    .await;
                if let Some((empreinte, biblio)) = lue {
                    let _ = this.update_in(cx, |this, window, cx| {
                        this.recevoir(empreinte, biblio, window, cx);
                    });
                }
                cx.background_executor().timer(RELECTURE).await;
            }
        })
        .detach();
    }

    fn recevoir(
        &mut self,
        empreinte: u64,
        biblio: Arc<Bibliotheque>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Le dossier a changé pendant la lecture : la suivante est la bonne.
        if biblio.racine != self.racine {
            return;
        }
        for probleme in &biblio.problemes {
            log::warn!("livrables : {probleme}");
        }
        self.empreinte = empreinte;
        self.biblio = biblio;
        self.fiches.clear();
        self.images.vider(Some(window), cx);
        if self
            .ouvert
            .as_ref()
            .is_none_or(|cle| self.biblio.sujet(cle).is_none())
        {
            self.ouvert = self
                .biblio
                .sujets
                .iter()
                .min_by_key(|sujet| sujet.etat())
                .map(|sujet| sujet.cle.clone());
        }
        self.recoller(cx);
        if std::mem::take(&mut self.a_jouer) {
            self.jouer(window, cx);
        }
        cx.notify();
    }

    /// Recolle les gros fichiers dont tous les morceaux sont arrivés.
    fn recoller(&mut self, cx: &mut Context<Self>) {
        let biblio = self.biblio.clone();
        for depot in biblio.sujets.iter().flat_map(|sujet| &sujet.depots) {
            for gros in &depot.depot.gros_fichiers {
                let entier = depot.dossier.join(&gros.fichier);
                if !bibliotheque::reste_dans_le_depot(&gros.fichier)
                    || self.recollages.contains_key(&entier)
                    || assemblage::etat(&depot.dossier, gros) != assemblage::Etat::ARecoller
                {
                    continue;
                }
                let fait = Arc::new(AtomicU64::new(0));
                self.recollages.insert(
                    entier.clone(),
                    Recollage::EnCours {
                        fait: fait.clone(),
                        total: gros.octets,
                    },
                );
                let (dossier, gros) = (depot.dossier.clone(), gros.clone());
                let travail = cx
                    .background_executor()
                    .spawn(async move { assemblage::recoller(&dossier, &gros, &fait) });
                cx.spawn(async move |this, cx| {
                    let resultat = travail.await;
                    let _ = this.update(cx, |this, cx| {
                        match resultat {
                            Ok(()) => {
                                log::info!("recollé : {}", entier.display());
                                this.recollages.remove(&entier);
                            }
                            Err(erreur) => {
                                log::error!("{erreur}");
                                this.recollages
                                    .insert(entier, Recollage::Rate(erreur.into()));
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
        }
        if self.recollages.values().any(Recollage::en_cours) {
            // L'avancement se montre pendant que les morceaux se recollent.
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(250))
                        .await;
                    let encore = this.update(cx, |this, cx| {
                        cx.notify();
                        this.recollages.values().any(Recollage::en_cours)
                    });
                    if !matches!(encore, Ok(true)) {
                        break;
                    }
                }
            })
            .detach();
        }
    }

    /// Le sujet ouvert et la vue choisie.
    fn montre<'a>(&self, biblio: &'a Bibliotheque) -> Option<Montre<'a>> {
        let sujet = biblio.sujet(self.ouvert.as_deref()?)?;
        let vues = sujet.vues(self.versions.get(&sujet.cle).map(String::as_str));
        let choisie = self
            .genres
            .get(&sujet.cle)
            .and_then(|genre| vues.iter().find(|vue| vue.genre == *genre))
            // Sans choix, la nouveauté d'abord.
            .or_else(|| {
                let recente = vues.iter().map(|vue| vue.depot.date).max()?;
                vues.iter().find(|vue| vue.depot.date == recente)
            })
            .copied();
        let rang = choisie.map_or(0, |vue| {
            self.rangs
                .get(&(sujet.cle.clone(), vue.genre))
                .copied()
                .or_else(|| vue.elements.iter().position(|element| element.en_premier))
                .unwrap_or(0)
                .min(vue.elements.len().saturating_sub(1))
        });
        Some(Montre {
            sujet,
            vues,
            vue: choisie,
            rang,
        })
    }

    fn ouvrir_sujet(&mut self, cle: &str, cx: &mut Context<Self>) {
        self.ouvert = Some(cle.to_string());
        self.message = None;
        self.lieu = None;
        let garde = self.ouvert.clone();
        reglages::changer(cx, |reglages| reglages.sujet = garde);
        cx.notify();
    }

    fn choisir_vue(&mut self, genre: Genre, cx: &mut Context<Self>) {
        if let Some(sujet) = self.ouvert.clone() {
            let biblio = self.biblio.clone();
            // En quittant le niveau pour la carte, on se retrouve où l'on était.
            if genre == Genre::Carte
                && let Some(montre) = self.montre(&biblio)
                && montre.vue.is_some_and(|vue| vue.genre == Genre::Jouer)
                && let Some(carte) = montre.vues.iter().find(|vue| vue.genre == genre)
            {
                self.suivre_le_joueur(&sujet, *carte);
            }
            self.genres.insert(sujet, genre);
            self.message = None;
            cx.notify();
        }
    }

    fn choisir_element(&mut self, genre: Genre, rang: usize, cx: &mut Context<Self>) {
        if let Some(sujet) = self.ouvert.clone() {
            self.rangs.insert((sujet, genre), rang);
            self.lieu = None;
            cx.notify();
        }
    }

    /// Passe à l'élément suivant ou précédent de la vue.
    fn avancer(&mut self, de: isize, cx: &mut Context<Self>) {
        let biblio = self.biblio.clone();
        if let Some(Montre {
            vue: Some(vue),
            rang,
            ..
        }) = self.montre(&biblio)
        {
            let rang = rang.saturating_add_signed(de);
            if rang < vue.elements.len() {
                self.choisir_element(vue.genre, rang, cx);
            }
        }
    }

    fn touche(&mut self, evenement: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let touche = evenement.keystroke.key.as_str();
        let modifs = evenement.keystroke.modifiers;
        if modifs.control && !modifs.alt && !modifs.shift {
            let rang = touche.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
            if let Some(rang) = rang {
                let biblio = self.biblio.clone();
                if let Some(vue) = self.montre(&biblio).and_then(|m| m.vues.get(rang).copied()) {
                    self.choisir_vue(vue.genre, cx);
                }
                cx.stop_propagation();
            }
            return;
        }
        // Les flèches changent d'image, sauf quand on écrit.
        if modifs.modified() || !self.focus.is_focused(window) {
            return;
        }
        match touche {
            "left" => self.avancer(-1, cx),
            "right" => self.avancer(1, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn basculer_la_liste(&mut self, cx: &mut Context<Self>) {
        reglages::changer(cx, |reglages| reglages.liste = !reglages.liste);
        cx.notify();
    }

    fn basculer_l_avis(&mut self, cx: &mut Context<Self>) {
        reglages::changer(cx, |reglages| reglages.avis = !reglages.avis);
        cx.notify();
    }

    /// Demande un autre dossier de livrables.
    fn choisir_le_dossier(&mut self, cx: &mut Context<Self>) {
        let reponse = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choisir le dossier des livrables".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(chemins))) = reponse.await else {
                return;
            };
            let Some(chemin) = chemins.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                log::info!("livrables : {}", chemin.display());
                reglages::changer(cx, |reglages| reglages.livrables = Some(chemin.clone()));
                this.racine = chemin;
                this.empreinte = 0;
                cx.notify();
            });
        })
        .detach();
    }

    /// Ce qu'on sait d'une image, en demandant sa lecture la première fois.
    fn image(&mut self, chemin: &Path, cx: &mut Context<Self>) -> Lecture {
        if let Some(lecture) = self.images.demander(chemin) {
            return lecture;
        }
        let chemin = chemin.to_path_buf();
        let travail = {
            let chemin = chemin.clone();
            cx.background_executor()
                .spawn(async move { images::lire(&chemin) })
        };
        cx.spawn(async move |this, cx| {
            let lecture = travail.await;
            let _ = this.update(cx, |this, cx| {
                this.images.ranger(&chemin, lecture, cx);
                cx.notify();
            });
        })
        .detach();
        Lecture::EnCours
    }
}

impl Recollage {
    fn en_cours(&self) -> bool {
        matches!(self, Self::EnCours { .. })
    }

    /// La part faite, de 0 à 100.
    fn pour_cent(&self) -> Option<u64> {
        match self {
            Self::EnCours { fait, total } => {
                Some(fait.load(Ordering::Relaxed) * 100 / (*total).max(1))
            }
            Self::Rate(_) => None,
        }
    }
}

/// Le niveau dans la fenêtre.
impl Fenetre {
    /// La cible du bouton « Jouer » : l'élément montré, s'il se joue.
    fn cible(&self, montre: &Montre) -> Option<Cible> {
        let vue = montre.vue.filter(|vue| vue.genre == Genre::Jouer)?;
        Some(Cible {
            sujet: montre.sujet.cle.clone(),
            depot: vue.depot.cle.clone(),
            rang: montre.rang,
        })
    }

    fn jouer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let biblio = self.biblio.clone();
        let Some(montre) = self.montre(&biblio) else {
            return;
        };
        let (Some(cible), Some(vue)) = (self.cible(&montre), montre.vue) else {
            return;
        };
        let element = &vue.elements[montre.rang];
        if let Some(jeu) = self.jeu.take() {
            jeu.arreter();
        }
        self.erreur_du_jeu = None;
        let lance = systeme::trouver_programme(&vue.depot.dossier, &element.programme)
            .ok_or_else(|| "le programme de ce niveau n'est pas sur cet ordinateur".to_string())
            .and_then(|programme| {
                let fenetre = systeme::poignee(window)
                    .ok_or_else(|| live::LiveError::Unsupported.to_string())?;
                let projet = element
                    .projet
                    .as_deref()
                    .map(|projet| systeme::chemin_du_programme(&vue.depot.dossier, projet));
                Jeu::lancer(
                    cible.clone(),
                    programme,
                    projet,
                    element.arguments.clone(),
                    self.taille_du_jeu(window),
                    fenetre,
                    self.muet,
                )
            });
        match lance {
            Ok(jeu) => {
                self.jeu = Some(jeu);
                self.surveiller_le_jeu(window, cx);
            }
            Err(erreur) => {
                log::error!("le niveau ne s'est pas lancé : {erreur}");
                self.erreur_du_jeu = Some((cible, erreur.into()));
            }
        }
        cx.notify();
    }

    /// La taille de la zone du centre, en pixels de l'écran.
    fn taille_du_jeu(&self, window: &Window) -> (u32, u32) {
        let echelle = window.scale_factor();
        let taille = self
            .zone
            .get()
            .map_or(window.viewport_size(), |zone| zone.size);
        (
            (taille.width.as_f32() * echelle).round() as u32,
            (taille.height.as_f32() * echelle).round() as u32,
        )
    }

    fn surveiller_le_jeu(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let mut donner_la_main = true;
            loop {
                cx.background_executor().timer(RYTHME_DU_JEU).await;
                let encore = this.update_in(cx, |this, window, cx| {
                    let Some(jeu) = &mut this.jeu else {
                        return false;
                    };
                    if jeu.regarder() {
                        cx.notify();
                    }
                    match jeu.etat.clone() {
                        live::State::Ended(code) => {
                            let cible = jeu.cible.clone();
                            this.jeu = None;
                            if let Some(code) = code.filter(|code| *code != 0) {
                                let erreur = format!(
                                    "le niveau s'est arrêté tout seul (code {code}). Ce qu'il a dit \
                                     est dans {}",
                                    crate::jeu::journal().display()
                                );
                                log::error!("{erreur}");
                                this.erreur_du_jeu = Some((cible, erreur.into()));
                            }
                            cx.notify();
                            false
                        }
                        live::State::Running => {
                            if std::mem::take(&mut donner_la_main) && !this.muet {
                                jeu.donner_la_main();
                            }
                            this.replacer_le_jeu(window);
                            true
                        }
                        live::State::Starting => true,
                    }
                });
                if !matches!(encore, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    /// La carte peut emmener le joueur : son niveau tourne et sait le faire, ou il peut être lancé.
    fn peut_y_aller(&self, montre: &Montre) -> bool {
        match &self.jeu {
            Some(jeu) if jeu.cible.sujet == montre.sujet.cle => jeu.sait_aller(),
            _ => montre
                .vues
                .iter()
                .find(|vue| vue.genre == Genre::Jouer)
                .is_some_and(|vue| {
                    vue.elements.iter().any(|element| {
                        systeme::trouver_programme(&vue.depot.dossier, &element.programme).is_some()
                    })
                }),
        }
    }

    /// Passe au niveau, à cet endroit. Le lance s'il ne tourne pas.
    fn y_aller(&mut self, ou: [f64; 3], window: &mut Window, cx: &mut Context<Self>) {
        let Some(sujet) = self.ouvert.clone() else {
            return;
        };
        self.choisir_vue(Genre::Jouer, cx);
        if self.jeu.as_ref().is_none_or(|jeu| jeu.cible.sujet != sujet) {
            self.jouer(window, cx);
        }
        if let Some(jeu) = &self.jeu {
            jeu.aller(ou);
            if !self.muet {
                jeu.donner_la_main();
            }
        }
    }

    fn arreter_le_jeu(&mut self, cx: &mut Context<Self>) {
        if let Some(jeu) = self.jeu.take() {
            jeu.arreter();
            cx.notify();
        }
    }

    /// Pose le niveau sur sa zone. Appelé à chaque dessin de la vue « Jouer ».
    fn poser_le_jeu(&mut self, zone: Bounds<Pixels>, window: &Window) {
        self.zone.set(Some(zone));
        if let (Some(jeu), Some(ecran)) = (&mut self.jeu, systeme::sur_ecran(window, zone)) {
            jeu.poser(ecran);
        }
    }

    /// Remet le niveau sur sa zone sans rien redessiner : la fenêtre a bougé, ou il vient d'arriver.
    fn replacer_le_jeu(&mut self, window: &Window) {
        if self.jeu.as_ref().is_some_and(Jeu::est_montre)
            && let Some(zone) = self.zone.get()
        {
            self.poser_le_jeu(zone, window);
        }
    }
}

fn retenir_la_place<V: 'static>(window: &mut Window, cx: &mut Context<V>) {
    // Une fenêtre réduite est rangée hors de l'écran par Windows : ce n'est pas sa place.
    let montree = window.bounds();
    if !cx
        .displays()
        .iter()
        .any(|ecran| ecran.bounds().contains(&montree.center()))
    {
        return;
    }
    let (bornes, agrandie) = match window.window_bounds() {
        WindowBounds::Windowed(bornes) | WindowBounds::Fullscreen(bornes) => (bornes, false),
        WindowBounds::Maximized(bornes) => (bornes, true),
    };
    let cadre = Cadre {
        x: bornes.origin.x.as_f32(),
        y: bornes.origin.y.as_f32(),
        largeur: bornes.size.width.as_f32(),
        hauteur: bornes.size.height.as_f32(),
        agrandie,
    };
    reglages::changer(cx, |reglages| reglages.cadre = Some(cadre));
}

impl Render for Fenetre {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.images.nouveau_dessin();
        let biblio = self.biblio.clone();
        let montre = self.montre(&biblio);
        self.preparer_le_brouillon(montre.as_ref(), window, cx);
        // Un niveau qui n'est pas la vue montrée se cache, sans s'arrêter.
        let cible = montre.as_ref().and_then(|montre| self.cible(montre));
        if let Some(jeu) = &mut self.jeu
            && cible.as_ref() != Some(&jeu.cible)
        {
            jeu.cacher();
        }
        // Une page ne reste que sous sa vue.
        let page = montre
            .as_ref()
            .and_then(|montre| montre.vue)
            .is_some_and(|vue| matches!(vue.genre, Genre::Page | Genre::Film | Genre::Musique));
        if let Some(web) = self.web.as_mut().filter(|_| !page) {
            web.cacher();
        }
        let couleurs = cx.theme().colors;
        let (liste, avis) = {
            let reglages = reglages::lus(cx);
            (reglages.liste, reglages.avis)
        };
        let avis = avis && montre.as_ref().is_some_and(|montre| montre.vue.is_some());
        div()
            .id("calque")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::touche))
            .size_full()
            .flex()
            .font_family(ui::fonts::SANS)
            .text_size(text::BODY.0)
            .line_height(text::BODY.1)
            .text_color(couleurs.text)
            .when(liste, |fenetre| {
                fenetre.child(self.colonne_liste(&biblio, cx))
            })
            .child(self.centre(&biblio, montre.as_ref(), liste, avis, window, cx))
            .when(avis, |fenetre| {
                fenetre.children(
                    montre
                        .as_ref()
                        .map(|montre| self.colonne_avis(&biblio, montre, window, cx)),
                )
            })
    }
}

impl Fenetre {
    /// Le centre : l'en-tête avec le bouton des vues, puis la vue.
    fn centre(
        &mut self,
        biblio: &Bibliotheque,
        montre: Option<&Montre>,
        liste: bool,
        avis: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let contenu = match montre {
            Some(montre) => self.vue(montre, window, cx),
            None => self.accueil(biblio, cx),
        };
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(couleurs.surface)
            .child(self.entete(montre, liste, avis, cx))
            .child(contenu)
            .into_any_element()
    }

    fn entete(
        &self,
        montre: Option<&Montre>,
        liste: bool,
        avis: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let nom = montre.map(|montre| SharedString::from(montre.sujet.nom.clone()));
        let genres: Vec<Genre> = montre
            .iter()
            .flat_map(|montre| montre.vues.iter().map(|vue| vue.genre))
            .collect();
        let choisi = montre
            .and_then(|montre| montre.vue)
            .and_then(|vue| genres.iter().position(|genre| *genre == vue.genre));
        let bouton = (!genres.is_empty()).then(|| {
            let segments: Vec<Segment> = genres
                .iter()
                .map(|genre| Segment::new(genre.cle(), genre.nom()).icon(genre.icone()))
                .collect();
            let genres = genres.clone();
            Segmented::new("vues", "Vue", segments)
                .selection(choisi)
                .on_change(
                    cx.listener(move |this, rang: &usize, _, cx| {
                        if let Some(genre) = genres.get(*rang) {
                            this.choisir_vue(*genre, cx);
                        }
                    })
                    .into_change(),
                )
        });
        let volet_gauche = IconButton::new(
            "volet.liste",
            if liste {
                IconName::PanelLeftClose
            } else {
                IconName::PanelLeft
            },
            if liste {
                "Cacher la liste"
            } else {
                "Montrer la liste"
            },
        )
        .on_click(cx.listener(|this, _, _, cx| this.basculer_la_liste(cx)));
        let volet_droit = montre.map(|_| {
            IconButton::new(
                "volet.avis",
                if avis {
                    IconName::PanelRightClose
                } else {
                    IconName::PanelRight
                },
                if avis {
                    "Cacher ton avis"
                } else {
                    "Montrer ton avis"
                },
            )
            .on_click(cx.listener(|this, _, _, cx| this.basculer_l_avis(cx)))
        });
        div()
            .h(entete::HAUTEUR)
            .flex_none()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(couleurs.hairline())
            .child(
                div()
                    .flex_1()
                    .flex_basis(px(0.))
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .child(vide(space::MD))
                    .child(volet_gauche.dans_l_entete())
                    .child(vide(space::MD))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .items_center()
                            .deplace()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(text::TITLE.0)
                                    .line_height(text::TITLE.1)
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                    .children(nom),
                            ),
                    ),
            )
            .children(bouton.map(|bouton| bouton.dans_l_entete()))
            .child(
                div()
                    .flex_1()
                    .flex_basis(px(0.))
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .child(div().flex_1().h_full().deplace())
                    .children(volet_droit.map(|volet| volet.dans_l_entete()))
                    .child(vide(space::MD))
                    .when(!avis, |bout| bout.child(BoutonsDeFenetre)),
            )
            .into_any_element()
    }
}

/// `Segmented` donne le rang par valeur, `cx.listener` l'attend par référence.
trait EnChangement {
    fn into_change(self) -> impl Fn(usize, &mut Window, &mut App) + 'static;
}

impl<F: Fn(&usize, &mut Window, &mut App) + 'static> EnChangement for F {
    fn into_change(self) -> impl Fn(usize, &mut Window, &mut App) + 'static {
        move |rang, window, cx| self(&rang, window, cx)
    }
}
