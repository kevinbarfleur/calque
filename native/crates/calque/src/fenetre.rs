//! La fenêtre : la liste des sujets, le sujet ouvert, et la note qu'on y laisse.
//!
//! Au centre, un bouton passe d'une vue à l'autre du même sujet : le niveau jouable, sa carte, ses
//! dessins, sa fiche. Chaque vue vient du dernier dépôt qui l'apporte, et la colonne de droite montre la
//! note de cette vue-là.
//!
//! Ce fichier tient l'état et ce qui le change. Le dessin est à côté : `liste`, `note`, `reponses` (celles
//! données dans les pages), `planche` (les images), `pages` (les pages, les films, la musique), `vues` (le
//! reste), `rayons` (les dossiers de la liste), `entete` (le haut de la fenêtre).

mod accueil;
mod blocs;
mod entete;
mod liste;
mod mode_d_emploi;
mod note;
mod onglets;
mod pages;
mod planche;
mod rayons;
mod reponses;
mod vues;

use crate::Demandes;
use crate::apparence;
use crate::bibliotheque::{self, Bibliotheque, Empreinte, Etat, Sujet, VueMontree};
use crate::depot::Genre;
use crate::images::{self, Images, Lecture};
use crate::jeu::{Cible, Jeu};
use crate::paquet;
use crate::programme::{self, AVoir, Demande, Lien, Programme, Veille};
use crate::raccourcis::Raccourci;
use crate::reglages::{self, Cadre};
use crate::systeme;
use crate::web::{Parole, Web};
use accueil::Accueil;
use blocs::{AViser, BlocOuvert};
use gpui_kit::component::TitleBar;
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, PathPromptOptions,
    Pixels, Render, ScrollHandle, SharedString, Styled as _, Task, Window,
    WindowBackgroundAppearance, WindowBounds, WindowOptions, div, point, px, size,
};
use live::Hotkey;
use mode_d_emploi::Chapitre;
use note::Place;
use onglets::Onglet;
use planche::{Glisse, Regard};
use rayons::{MenuDeLigne, Nommage};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::{Duration, Instant};
use ui::tokens::{space, text};
use ui::{
    ActiveTheme as _, Anchor, Button, ButtonVariant, ControlSize, IconButton, IconName, Segment,
    Segmented, Status,
};

use entete::{BoutonsDeFenetre, DansLEntete as _, Deplace as _, vide};
use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedSender, unbounded};

/// La taille de la fenêtre la première fois, et la plus petite permise.
const TAILLE: (f32, f32) = (1480., 920.);
const TAILLE_MINIMALE: (f32, f32) = (900., 560.);
/// À quel rythme le dossier des livrables est relu.
const RELECTURE: Duration = Duration::from_secs(2);
/// À quel rythme le niveau est surveillé.
const RYTHME_DU_JEU: Duration = Duration::from_millis(100);
/// Après ce temps sans rien écrire ni toucher dans une note, on est passé à autre chose.
const REPIT: Duration = Duration::from_secs(120);
/// Tous les combien de tours on regarde à quel étage est le joueur.
const TOURS_PAR_ETAGE: u32 = 10;

/// Une zone de la fenêtre, mesurée quand elle se dessine.
type Zone = Rc<Cell<Option<Bounds<Pixels>>>>;

/// Ce que dit la dernière ligne sous les boutons de la note.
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

/// Une version qu'on regarde à la place de la dernière.
struct Ancienne {
    depot: String,
    /// Prise dans la liste des versions. Sinon, Calque l'a gardée parce qu'on s'en servait quand la nouvelle
    /// est arrivée.
    choisie: bool,
}

/// Un paquet en train d'être déplié, ou qui n'a pas pu l'être.
enum Depliage {
    EnCours { fait: Arc<AtomicU64>, total: u64 },
    Rate(SharedString),
}

pub struct Fenetre {
    focus: FocusHandle,
    muet: bool,
    racine: PathBuf,
    biblio: Arc<Bibliotheque>,
    /// L'empreinte de ce qui est montré. `None` tant que rien n'a été lu.
    empreinte: Option<Empreinte>,
    /// Le sujet ouvert. Aucun : l'accueil.
    ouvert: Option<String>,
    /// Le mode d'emploi, quand il a pris la place du sujet ouvert ou de l'accueil.
    mode_d_emploi: Option<Chapitre>,
    /// La page de la skill qu'on y lit.
    page_de_la_skill: usize,
    /// L'ancienne version regardée, par sujet.
    versions: HashMap<String, Ancienne>,
    /// La liste des versions est dépliée, dans la colonne de droite.
    versions_depliees: bool,
    /// La vue choisie, par sujet.
    genres: HashMap<String, Genre>,
    /// Ce qu'on regardait avant de passer au niveau, par sujet.
    avant_le_niveau: HashMap<String, Genre>,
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
    /// La note qui est dans le champ, et son texte.
    dans_le_champ: Option<(Place, String)>,
    /// Le bloc d'une page sur lequel on écrit, et le champ pour l'écrire.
    bloc_ouvert: Option<BlocOuvert>,
    champ_du_bloc: Entity<TextareaState>,
    /// Où aller dans une page qui s'ouvre.
    a_viser: Option<AViser>,
    defilement_de_la_note: ScrollHandle,
    /// Les notes qui ont changé depuis leur dernière écriture sur le disque.
    a_ecrire: Vec<Place>,
    /// Pourquoi la dernière écriture n'a pas marché.
    ecriture_ratee: Option<SharedString>,
    /// Compte les changements faits ici : une lecture du dossier commencée avant le dernier est dépassée.
    ecritures: u64,
    /// Les photos qu'on est en train de ranger, chacune avec la note qui l'attend.
    photos_en_route: Vec<Place>,
    /// Le dossier où le journal du jeu a été copié, et sa taille à ce moment-là.
    journal_joint: Option<(PathBuf, u64)>,
    /// Le sujet et le dépôt dont on a changé une note depuis qu'on regarde ce sujet.
    note_en_cours: Option<(String, String)>,
    /// Quand on a changé une note pour la dernière fois.
    derniere_ecriture: Option<Instant>,
    /// La place du sujet ouvert dans la liste, tant qu'on y écrit.
    groupe_garde: Option<(String, Etat)>,

    /// Le dossier de la liste qu'on est en train de nommer, le champ pour l'écrire, et ce qui n'y va pas.
    nommage: Option<Nommage>,
    nom_du_rayon: Entity<InputState>,
    nom_refuse: Option<SharedString>,
    /// La ligne de la liste dont le menu est ouvert, et où il s'ouvre.
    menu_de_la_liste: Option<MenuDeLigne>,
    ancre_du_menu: Anchor,
    /// Pourquoi le dernier rangement n'a pas été gardé.
    rangement_rate: Option<SharedString>,

    message: Option<Message>,
    /// Ce que devient la photo prise en jouant, dit au-dessus du niveau le temps de le lire.
    annonce: Option<Message>,

    /// Les raccourcis pressés dans un niveau ou dans une page arrivent par là.
    raccourcis: UnboundedSender<Raccourci>,
    /// Et ce que disent les pages, par ici.
    paroles: UnboundedSender<Parole>,
    /// La dernière page qui a parlé : le dossier de son dépôt, et son fichier. Une autre vue la cache
    /// peut-être.
    page_ouverte: Option<(PathBuf, String)>,
    /// Le niveau qu'on vient de demander, tant que sa zone n'est pas dessinée.
    a_lancer: Option<ALancer>,
    jeu: Option<Jeu>,
    /// Ce qui le regarde vivre. Un autre jeu lancé à sa place prend aussi cette place-là.
    veille: Option<Task<()>>,
    /// Le dernier niveau lancé : c'est de lui que parle le journal, même une fois fermé.
    dernier_lance: Option<Cible>,
    erreur_du_jeu: Option<(Cible, SharedString)>,
    /// Le moteur de pages, dès qu'une page, un film ou une musique a été montré.
    web: Option<Web>,
    /// Un lancement demandé en ligne de commande, tant qu'il n'a pas eu lieu.
    a_jouer: bool,
    /// Les paquets qu'on déplie, par dossier de dépôt.
    depliages: HashMap<PathBuf, Depliage>,
    programme: Option<Programme>,
    /// Une nouvelle version de Calque attend ici.
    nouvelle_version: Option<PathBuf>,
    /// Une vue qu'un agent voudrait montrer, demandée pendant qu'on se servait de Calque.
    proposee: Option<AVoir>,
    /// Ce que la liste montre : tout, ou ce qui se lance, ce qui attend une réponse, les notes.
    onglet: Onglet,
    /// Le sujet ouvert depuis cette liste. Il y reste tant qu'on le regarde.
    tenu_dans_l_onglet: Option<String>,
    /// Le lien qu'on vient de suivre ne mène à rien ici.
    lien_perdu: bool,
    accueil: Accueil,
    /// Quand les âges affichés ont été comptés : ils changent d'une minute à l'autre.
    ages_comptes: Instant,
}

/// Un niveau demandé : il part dès qu'on sait où il s'ouvre, donc tout de suite à sa place.
struct ALancer {
    cible: Cible,
    /// Où emmener le joueur en arrivant.
    vers: Option<[f64; 3]>,
}

impl Drop for Fenetre {
    fn drop(&mut self) {
        // La fenêtre fermée au milieu d'un mot : `on_app_quit` arrive trop tard pour elle.
        self.ecrire_les_notes();
    }
}

/// Ce que montre le centre : le sujet ouvert, ses vues, et celle qui est choisie.
struct Montre<'a> {
    sujet: &'a Sujet,
    vues: Vec<VueMontree<'a>>,
    vue: Option<VueMontree<'a>>,
    rang: usize,
}

impl<'a> Montre<'a> {
    fn carte(&self) -> Option<VueMontree<'a>> {
        self.vues
            .iter()
            .find(|vue| vue.genre == Genre::Carte)
            .copied()
    }

    /// L'autre côté de Ctrl + Tab : le niveau ; depuis lui, ce qu'on regardait avant, sinon la carte,
    /// sinon la première autre vue.
    fn en_face(&self, avant_le_niveau: Option<Genre>) -> Option<Genre> {
        let a = |genre: &Genre| self.vues.iter().any(|vue| vue.genre == *genre);
        if self.vue?.genre != Genre::Jouer {
            return Some(Genre::Jouer).filter(a);
        }
        avant_le_niveau
            .into_iter()
            .chain([Genre::Carte])
            .chain(self.vues.iter().map(|vue| vue.genre))
            .find(|genre| *genre != Genre::Jouer && a(genre))
    }
}

/// Ouvre la fenêtre là où elle était, ou dans la barre des tâches si c'est un agent qui l'ouvre.
pub fn ouvrir(demandes: Demandes, cx: &mut App) {
    let place = place(reglages::lus(cx).cadre, cx);
    let reduite = demandes.reduit;
    let options = WindowOptions {
        window_bounds: Some(place),
        show: !reduite,
        focus: !reduite,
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
        let (fenetre, _) = match ouverte.await {
            Ok(ouverte) => ouverte,
            Err(erreur) => {
                log::error!("the window did not open: {erreur:#}");
                cx.update(|cx| cx.quit());
                return;
            }
        };
        if reduite {
            let agrandie = matches!(place, WindowBounds::Maximized(_));
            let reduire = fenetre.update(cx, |_, window, _| {
                systeme::place_reduite(window, place.get_bounds(), agrandie)
            });
            // Windows prévient la fenêtre pendant qu'il la range : elle doit être libre de l'écouter.
            if let Ok(Some(reduire)) = reduire {
                reduire();
            }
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

impl Focusable for Fenetre {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Fenetre {
    fn new(demandes: Demandes, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let ouvert = demandes.sujet;
        let mut genres = HashMap::new();
        if let (Some(sujet), Some(vue)) = (&ouvert, demandes.vue) {
            genres.insert(sujet.clone(), vue);
        }
        let champ = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(4, 14)
                .placeholder("What works, what doesn't…")
        });
        let champ_du_bloc = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 10));
        cx.subscribe(&champ_du_bloc, |this, _, evenement: &InputEvent, cx| {
            if matches!(evenement, InputEvent::Change) {
                this.suivre_le_champ_du_bloc(cx);
            }
        })
        .detach();
        let nom_du_rayon = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(&nom_du_rayon, window, |this, _, evenement, window, cx| {
            this.suivre_le_nom(evenement, window, cx);
        })
        .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        if let Some(poignee) = systeme::poignee(window) {
            programme::retenir_la_fenetre(&reglages::dossier(), poignee);
        }
        cx.observe_window_bounds(window, |this, window, cx| {
            this.replacer_le_jeu(window);
            this.replacer_la_page(window);
            retenir_la_place(window, cx);
        })
        .detach();
        // Réduite, ou laissée sur un autre bureau de Windows : personne ne voit plus le niveau.
        cx.observe_window_visibility(window, |this, visible, window, cx| {
            if let Some(jeu) = &mut this.jeu {
                jeu.a_l_ecran(visible.is_visible());
            }
            this.revenir_seul(window, cx);
        })
        .detach();
        cx.subscribe(&champ, |this, _, evenement: &InputEvent, cx| {
            if matches!(evenement, InputEvent::Change) {
                this.suivre_le_champ(cx);
            }
        })
        .detach();
        // Le bouton qu'on vient de cliquer peut disparaître avec sa vue, comme « Jouer » quand le niveau
        // s'ouvre. Sans cela, plus aucune touche n'arriverait à Calque.
        cx.on_focus_lost(window, |this, window, cx| window.focus(&this.focus, cx))
            .detach();
        // Le niveau ne survit pas à Calque.
        cx.on_app_quit(|this, _| {
            this.ecrire_les_notes();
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
            racine: reglages::livrables(demandes.livrables),
            biblio: Arc::default(),
            empreinte: None,
            ouvert,
            mode_d_emploi: None,
            page_de_la_skill: 0,
            versions: HashMap::new(),
            versions_depliees: false,
            genres,
            avant_le_niveau: HashMap::new(),
            rangs: HashMap::new(),
            images: Images::default(),
            regards: HashMap::new(),
            glisse: None,
            lieu: None,
            sortes_cachees: HashSet::new(),
            fiches: HashMap::new(),
            zone: Rc::default(),
            champ,
            dans_le_champ: None,
            bloc_ouvert: None,
            champ_du_bloc,
            a_viser: None,
            defilement_de_la_note: ScrollHandle::new(),
            a_ecrire: Vec::new(),
            ecriture_ratee: None,
            ecritures: 0,
            photos_en_route: Vec::new(),
            journal_joint: None,
            note_en_cours: None,
            derniere_ecriture: None,
            groupe_garde: None,
            nommage: None,
            nom_du_rayon,
            nom_refuse: None,
            menu_de_la_liste: None,
            ancre_du_menu: Anchor::new(),
            rangement_rate: None,
            message: None,
            annonce: None,
            raccourcis: Self::ecouter(Self::suivre, window, cx),
            paroles: Self::ecouter(Self::entendre, window, cx),
            page_ouverte: None,
            a_lancer: None,
            jeu: None,
            veille: None,
            dernier_lance: None,
            erreur_du_jeu: None,
            web: None,
            a_jouer: demandes.jouer,
            depliages: HashMap::new(),
            programme: Programme::en_marche(),
            nouvelle_version: None,
            proposee: None,
            onglet: Onglet::default(),
            tenu_dans_l_onglet: None,
            lien_perdu: false,
            accueil: Accueil::default(),
            ages_comptes: Instant::now(),
        };
        log::info!("deliverables: {}", this.racine.display());
        this.relire(window, cx);
        this
    }

    /// Relit le dossier des livrables tant que la fenêtre vit, et ne redessine que s'il a changé.
    fn relire(&self, window: &mut Window, cx: &mut Context<Self>) {
        let mut veille = self.programme.clone().map(Veille::de);
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let Ok((racine, connue, ecritures)) = this.update(cx, |this, cx| {
                    if this.ecriture_ratee.is_some() {
                        this.ecrire_les_notes();
                        cx.notify();
                    }
                    (this.racine.clone(), this.empreinte, this.ecritures)
                }) else {
                    break;
                };
                let (demande, lue, nouvelle);
                (demande, lue, nouvelle, veille) = cx
                    .background_executor()
                    .spawn(async move {
                        // Avant le dossier : le livrable qu'un agent demande de montrer y est déjà.
                        let demande = programme::prendre_la_demande(&reglages::dossier());
                        let empreinte = bibliotheque::empreinte(&racine);
                        let lue = (Some(empreinte) != connue)
                            .then(|| (empreinte, bibliotheque::lire(&racine)));
                        let nouvelle = veille.as_mut().and_then(|v| v.chercher(&racine));
                        (demande, lue, nouvelle, veille)
                    })
                    .await;
                let _ = this.update_in(cx, |this, window, cx| {
                    let en_ouvrant = this.empreinte.is_none();
                    if let Some((empreinte, biblio)) = lue {
                        this.recevoir(empreinte, biblio, ecritures, window, cx);
                    }
                    if let Some(demande) = demande {
                        this.repondre_a_l_agent(demande, en_ouvrant, window, cx);
                    }
                    this.revenir_seul(window, cx);
                    if this.ages_comptes.elapsed() >= Duration::from_secs(60) {
                        this.ages_comptes = Instant::now();
                        cx.notify();
                    }
                    if nouvelle != this.nouvelle_version {
                        this.nouvelle_version = nouvelle;
                        cx.notify();
                    }
                });
                cx.background_executor().timer(RELECTURE).await;
            }
        })
        .detach();
    }

    /// Un agent demande de montrer une vue, ou l'accueil. Si on est en train de se servir de Calque, il ne fait que le
    /// proposer : rien ne bouge sous les yeux de quelqu'un qui joue, qui lit ou qui écrit.
    fn repondre_a_l_agent(
        &mut self,
        demande: Demande,
        en_ouvrant: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let demande = match demande {
            Demande::Vue(demande) => demande,
            Demande::Lien(lien) => return self.suivre_le_lien(lien, cx),
            Demande::Accueil => {
                self.vouloir_l_accueil();
                return;
            }
        };
        let biblio = self.biblio.clone();
        let existe = (biblio.sujet(&demande.sujet))
            .is_some_and(|sujet| (sujet.vues(None).iter()).any(|vue| vue.genre == demande.vue));
        if !existe {
            log::warn!("an agent asks for a view that does not exist: {demande:?}");
            return;
        }
        let deja_la = self.montre(&biblio).is_some_and(|montre| {
            montre.sujet.cle == demande.sujet
                && montre.vue.map(|vue| vue.genre) == Some(demande.vue)
                && demande.rang.is_none_or(|rang| rang == montre.rang)
                && !self.versions.contains_key(&demande.sujet)
        });
        if deja_la {
            self.proposee = None;
            cx.notify();
            return;
        }
        if self.on_s_en_sert(window) && !en_ouvrant {
            self.proposee = Some(demande);
            cx.notify();
        } else {
            self.montrer_la_demande(&demande, cx);
        }
    }

    /// La personne a suivi un lien : elle veut y aller tout de suite, quoi qu'elle ait laissé ouvert.
    fn suivre_le_lien(&mut self, lien: Lien, cx: &mut Context<Self>) {
        let biblio = self.biblio.clone();
        let vues = (biblio.sujet(&lien.sujet)).map(|sujet| sujet.vues(None));
        let trouvee = vues.as_deref().and_then(|vues| {
            (vues.iter().find(|vue| Some(vue.genre) == lien.vue).copied())
                .or_else(|| bibliotheque::a_ouvrir(vues))
        });
        if let Some(vue) = trouvee {
            let demande = AVoir {
                sujet: lien.sujet,
                vue: vue.genre,
                rang: (lien.rang)
                    .filter(|rang| lien.vue == Some(vue.genre) && *rang < vue.elements.len()),
            };
            self.montrer_la_demande(&demande, cx);
        } else {
            self.aller_a_l_accueil(cx);
            self.lien_perdu = true;
            cx.notify();
        }
    }

    fn montrer_la_demande(&mut self, demande: &AVoir, cx: &mut Context<Self>) {
        self.proposee = None;
        self.lien_perdu = false;
        self.ne_plus_vouloir_l_accueil();
        // L'agent parle de la dernière version.
        self.versions.remove(&demande.sujet);
        self.onglet = Onglet::Accueil;
        self.deplier_le_rayon_de(&demande.sujet, cx);
        self.ouvrir_sujet(&demande.sujet, cx);
        self.choisir_vue(demande.vue, cx);
        if let Some(rang) = demande.rang {
            self.choisir_element(demande.vue, rang, cx);
        }
    }

    /// Ferme cette version de Calque et ouvre la nouvelle.
    fn passer_la_releve(&mut self, cx: &mut Context<Self>) {
        let (Some(programme), Some(nouvelle)) = (&self.programme, &self.nouvelle_version) else {
            return;
        };
        match programme.passer_la_releve(nouvelle) {
            Ok(()) => cx.quit(),
            Err(erreur) => {
                log::error!("the new version does not open: {erreur}");
                self.message = Some(Message::rate(format!(
                    "The new version does not open: {erreur}"
                )));
                cx.notify();
            }
        }
    }

    /// Prend ce qui vient d'être lu. `ecritures` : le compte des changements quand la lecture a commencé.
    fn recevoir(
        &mut self,
        empreinte: Empreinte,
        mut biblio: Bibliotheque,
        ecritures: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Le dossier a changé pendant la lecture : la suivante est la bonne.
        if biblio.racine != self.racine {
            return;
        }
        if biblio.problemes != self.biblio.problemes {
            for probleme in &biblio.problemes {
                log::warn!("deliverables: {probleme}");
            }
        }
        let connue = self.empreinte;
        let mut lue = empreinte;
        // Ce qu'on a écrit entre-temps est plus frais que ce qui vient d'être lu.
        if self.biblio.racine == self.racine
            && (ecritures != self.ecritures
                || !self.a_ecrire.is_empty()
                || !self.photos_en_route.is_empty())
        {
            for sujet in &mut biblio.sujets {
                if let Some(ici) = self.biblio.sujet(&sujet.cle) {
                    sujet.retours.clone_from(&ici.retours);
                }
            }
            biblio.rayons.clone_from(&self.biblio.rayons);
            lue.notes = connue.map_or(0, |connue| connue.notes);
        }
        self.empreinte = Some(lue);
        // Une note de plus ne fait pas relire les images, et n'interrompt rien.
        if connue.is_some_and(|connue| connue.depots == lue.depots) {
            if *self.biblio != biblio {
                self.biblio = Arc::new(biblio);
                self.rappeler_a_la_page();
                cx.notify();
            }
            return;
        }
        self.garder_ce_qu_on_fait(&biblio);
        let avant = std::mem::replace(&mut self.biblio, Arc::new(biblio));
        let biblio = self.biblio.clone();
        // Un livrable vient d'arriver, et Calque était déjà là pour le voir.
        let arrive = |sujet: &&Sujet| {
            let dernier = |sujet: &Sujet| sujet.depots.first().map(|depot| depot.cle.clone());
            avant.sujet(&sujet.cle).and_then(dernier) != dernier(sujet)
        };
        if connue.is_some()
            && (biblio.sujets.iter().filter(arrive)).any(|sujet| self.est_nouveau(sujet, cx))
        {
            self.vouloir_l_accueil();
        }
        self.accueil.vignettes.trier(&biblio.sujets, cx);
        self.groupe_garde = None;
        if connue.is_none() {
            self.reprendre_les_brouillons();
        }
        self.fiches.clear();
        self.images.vider(Some(window), cx);
        if (self.ouvert.as_ref()).is_some_and(|cle| biblio.sujet(cle).is_none()) {
            self.aller_a_l_accueil(cx);
        }
        self.deplier(cx);
        if std::mem::take(&mut self.a_jouer) {
            self.jouer(cx);
        }
        cx.notify();
    }

    /// Un dépôt qui arrive ne dérange pas : la vue ouverte reste la même, et un niveau qui tourne ou une note
    /// qu'on écrit garde sa version tant qu'on n'a pas demandé la nouvelle, ou quitté le sujet
    /// (`rattraper`). Ailleurs, la nouveauté passe devant.
    fn garder_ce_qu_on_fait(&mut self, nouvelle: &Bibliotheque) {
        let connue = self.biblio.clone();
        if let Some(Montre {
            sujet,
            vue: Some(vue),
            ..
        }) = self.montre(&connue)
        {
            self.genres.entry(sujet.cle.clone()).or_insert(vue.genre);
        }
        for sujet in &nouvelle.sujets {
            let Some(avant) = connue.sujet(&sujet.cle) else {
                continue;
            };
            let Some(dernier) = avant.depots.first() else {
                continue;
            };
            if sujet.depots.first().map(|depot| &depot.cle) == Some(&dernier.cle) {
                continue;
            }
            let occupe = avant
                .vues(None)
                .iter()
                .any(|vue| self.occupe(avant, vue) && !sujet.montre_encore(vue));
            if occupe && !self.versions.contains_key(&sujet.cle) {
                self.versions.insert(
                    sujet.cle.clone(),
                    Ancienne {
                        depot: dernier.cle.clone(),
                        choisie: false,
                    },
                );
            } else if self.ouvert.as_ref() != Some(&sujet.cle) {
                self.genres.remove(&sujet.cle);
            }
        }
    }

    /// On est en train de faire quelque chose avec cette vue : y jouer, ou écrire sur son dépôt.
    fn occupe(&self, sujet: &Sujet, vue: &VueMontree) -> bool {
        let est_ici =
            |autre: &String, depot: &String| *autre == sujet.cle && *depot == vue.depot.cle;
        let joue = vue.genre == Genre::Jouer
            && (self.jeu.as_ref()).is_some_and(|jeu| est_ici(&jeu.cible.sujet, &jeu.cible.depot));
        let ecrit =
            (self.note_en_cours.as_ref()).is_some_and(|(sujet, depot)| est_ici(sujet, depot));
        joue || ecrit
    }

    /// Déplie les paquets arrivés en entier.
    fn deplier(&mut self, cx: &mut Context<Self>) {
        let biblio = self.biblio.clone();
        for depot in biblio.sujets.iter().flat_map(|sujet| &sujet.depots) {
            let Some(paquet) = &depot.depot.paquet else {
                continue;
            };
            if self.depliages.contains_key(&depot.dossier)
                || paquet::etat(&depot.dossier, paquet) != paquet::Etat::ADeplier
            {
                continue;
            }
            let fait = Arc::new(AtomicU64::new(0));
            self.depliages.insert(
                depot.dossier.clone(),
                Depliage::EnCours {
                    fait: fait.clone(),
                    total: paquet.deplie,
                },
            );
            let (dossier, paquet) = (depot.dossier.clone(), paquet.clone());
            cx.spawn(async move |this, cx| {
                let resultat = cx
                    .background_executor()
                    .spawn({
                        let dossier = dossier.clone();
                        async move { paquet::deplier(&dossier, &paquet, &fait) }
                    })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    match resultat {
                        Ok(()) => {
                            log::info!("unpacked: {}", dossier.display());
                            this.depliages.remove(&dossier);
                        }
                        Err(erreur) => {
                            log::error!("{}: {erreur}", dossier.display());
                            this.depliages
                                .insert(dossier, Depliage::Rate(erreur.into()));
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        if self.depliages.values().any(Depliage::en_cours) {
            // L'avancement se montre pendant que les paquets se déplient.
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(250))
                        .await;
                    let encore = this.update(cx, |this, cx| {
                        cx.notify();
                        this.depliages.values().any(Depliage::en_cours)
                    });
                    if !matches!(encore, Ok(true)) {
                        break;
                    }
                }
            })
            .detach();
        }
    }

    /// Le sujet ouvert et la vue choisie. Rien, tant que le mode d'emploi est devant.
    fn montre<'a>(&self, biblio: &'a Bibliotheque) -> Option<Montre<'a>> {
        if self.mode_d_emploi.is_some() {
            return None;
        }
        let sujet = biblio.sujet(self.ouvert.as_deref()?)?;
        let vues = sujet.vues(self.version(&sujet.cle));
        let choisie = self
            .genres
            .get(&sujet.cle)
            .and_then(|genre| vues.iter().find(|vue| vue.genre == *genre))
            .copied()
            .or_else(|| bibliotheque::a_ouvrir(&vues));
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

    /// L'ancienne version regardée. `None` : la dernière.
    fn version(&self, sujet: &str) -> Option<&str> {
        self.versions
            .get(sujet)
            .map(|ancienne| ancienne.depot.as_str())
    }

    fn ouvrir_sujet(&mut self, cle: &str, cx: &mut Context<Self>) {
        self.groupe_garde = None;
        if self.ouvert.as_deref() != Some(cle) {
            self.note_en_cours = None;
            self.versions_depliees = false;
        }
        self.rattraper(cle);
        self.tenir_dans_l_onglet(cle);
        self.ouvert = Some(cle.to_string());
        self.mode_d_emploi = None;
        self.message = None;
        self.lieu = None;
        self.accueil.d_ou = None;
        self.accueil.juste_vus.clear();
        cx.notify();
    }

    /// En revenant à un sujet, on trouve sa dernière version, même si Calque en gardait une ancienne le
    /// temps d'une partie ou d'une note.
    fn rattraper(&mut self, cle: &str) {
        let gardee = self
            .versions
            .get(cle)
            .is_some_and(|ancienne| !ancienne.choisie);
        if !gardee || self.ouvert.as_deref() == Some(cle) {
            return;
        }
        let biblio = self.biblio.clone();
        let encore = biblio.sujet(cle).is_some_and(|sujet| {
            sujet
                .vues(self.version(cle))
                .iter()
                .any(|vue| self.occupe(sujet, vue))
        });
        if !encore {
            self.versions.remove(cle);
            self.genres.remove(cle);
        }
    }

    fn choisir_vue(&mut self, genre: Genre, cx: &mut Context<Self>) {
        if let Some(sujet) = self.ouvert.clone() {
            let biblio = self.biblio.clone();
            if let Some(montre) = self.montre(&biblio)
                && let Some(avant) = montre.vue.map(|vue| vue.genre)
            {
                if genre == Genre::Jouer && avant != genre {
                    self.avant_le_niveau.insert(sujet.clone(), avant);
                }
                // En quittant le niveau pour la carte, on se retrouve où l'on était.
                if avant == Genre::Jouer
                    && genre == Genre::Carte
                    && let Some(carte) = montre.carte()
                {
                    self.suivre_le_joueur(&sujet, carte);
                }
            }
            self.genres.insert(sujet, genre);
            self.message = None;
            cx.notify();
        }
    }

    fn en_face(&self, montre: &Montre) -> Option<Genre> {
        montre.en_face(self.avant_le_niveau.get(&montre.sujet.cle).copied())
    }

    /// Ctrl + Tab : passe au niveau, ou, depuis le niveau, à ce qu'on regardait avant. Un niveau qui
    /// tourne reprend là où on l'a laissé, clavier et souris compris.
    fn basculer(&mut self, cx: &mut Context<Self>) {
        let biblio = self.biblio.clone();
        let Some(montre) = self.montre(&biblio) else {
            return;
        };
        let Some(vers) = self.en_face(&montre) else {
            return;
        };
        self.choisir_vue(vers, cx);
        if vers == Genre::Jouer
            && let Some(jeu) = &self.jeu
            && self.montre(&biblio).and_then(|montre| self.cible(&montre))
                == Some(jeu.cible.clone())
        {
            jeu.donner_la_main();
        }
    }

    /// Le bouton d'un élément. Quand on joue déjà, un autre départ s'ouvre aussitôt à la place : passer
    /// d'un combat à l'autre ne demande qu'un clic.
    fn cliquer_sur_un_element(&mut self, genre: Genre, rang: usize, cx: &mut Context<Self>) {
        let biblio = self.biblio.clone();
        let cible = |this: &Self| this.montre(&biblio).and_then(|montre| this.cible(&montre));
        let avant = cible(self);
        self.choisir_element(genre, rang, cx);
        if avant.is_some() && avant.as_ref() == self.en_jeu() && avant != cible(self) {
            self.jouer(cx);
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

    fn suivre(&mut self, raccourci: Raccourci, window: &mut Window, cx: &mut Context<Self>) {
        match raccourci {
            Raccourci::Basculer => self.basculer(cx),
            Raccourci::Photo => self.photographier_la_vue(window, cx),
            Raccourci::Vue(rang) => {
                let biblio = self.biblio.clone();
                if let Some(vue) = self.montre(&biblio).and_then(|m| m.vues.get(rang).copied()) {
                    self.choisir_vue(vue.genre, cx);
                }
            }
        }
    }

    /// Prépare l'arrivée de ce qui vient d'un niveau ou d'une page, sans passer par la fenêtre.
    fn ecouter<T: 'static>(
        faire: impl Fn(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> UnboundedSender<T> {
        let (envoi, mut arrivee) = unbounded();
        cx.spawn_in(window, async move |this, cx| {
            while let Some(recu) = arrivee.next().await {
                if this
                    .update_in(cx, |this, window, cx| faire(this, recu, window, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        envoi
    }

    fn touche(&mut self, evenement: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let touche = evenement.keystroke.key.as_str();
        let modifs = evenement.keystroke.modifiers;
        if modifs.control && !modifs.alt && !modifs.shift {
            if let Some(raccourci) = Raccourci::du_nom(touche) {
                // Une touche gardée enfoncée ne compte qu'une fois.
                if !evenement.is_held {
                    self.suivre(raccourci, window, cx);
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
            "escape" if self.mode_d_emploi.is_some() => self.fermer_le_mode_d_emploi(cx),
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

    fn basculer_la_note(&mut self, cx: &mut Context<Self>) {
        reglages::changer(cx, |reglages| reglages.avis = !reglages.avis);
        cx.notify();
    }

    /// Demande un autre dossier de livrables.
    fn choisir_le_dossier(&mut self, cx: &mut Context<Self>) {
        let reponse = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose the deliverables folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(chemins))) = reponse.await else {
                return;
            };
            let Some(chemin) = chemins.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                log::info!("deliverables: {}", chemin.display());
                this.ecrire_les_notes();
                reglages::changer(cx, |reglages| reglages.livrables = Some(chemin.clone()));
                this.racine = chemin;
                this.empreinte = None;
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

impl Depliage {
    fn en_cours(&self) -> bool {
        matches!(self, Self::EnCours { .. })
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

    /// Le niveau a le clavier et la souris.
    fn on_joue(&self) -> bool {
        self.jeu
            .as_ref()
            .is_some_and(|jeu| jeu.clavier == live::Keyboard::Game)
    }

    /// Le niveau dont la zone est montrée : celui qui tourne, ou celui qui va partir.
    fn en_jeu(&self) -> Option<&Cible> {
        let demande = self.a_lancer.as_ref().map(|demande| &demande.cible);
        demande.or_else(|| self.jeu.as_ref().map(|jeu| &jeu.cible))
    }

    /// Demande le niveau montré, à la place de celui qui tourne.
    fn jouer(&mut self, cx: &mut Context<Self>) {
        let biblio = self.biblio.clone();
        let Some(cible) = self.montre(&biblio).and_then(|montre| self.cible(&montre)) else {
            return;
        };
        self.arreter_le_jeu(cx);
        self.erreur_du_jeu = None;
        self.a_lancer = Some(ALancer { cible, vers: None });
    }

    /// Lance le niveau demandé, une fois sa zone dessinée.
    fn lancer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ALancer { cible, vers }) = self.a_lancer.take() else {
            return;
        };
        let biblio = self.biblio.clone();
        let Some(montre) = self.montre(&biblio) else {
            return;
        };
        let Some(vue) = montre
            .vue
            .filter(|_| self.cible(&montre) == Some(cible.clone()))
        else {
            return;
        };
        let element = &vue.elements[montre.rang];
        let raccourcis = self.raccourcis.clone();
        let lance = systeme::trouver_programme(&vue.depot.dossier, &element.programme)
            .ok_or_else(|| "This game's program is not on this computer.".to_string())
            .and_then(|programme| {
                let (fenetre, zone) = systeme::poignee(window)
                    .zip(systeme::sur_ecran(
                        window,
                        self.zone.get().unwrap_or_default(),
                    ))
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
                    zone,
                    fenetre,
                    self.muet,
                    move |touche| {
                        let raccourci = match touche {
                            // Elle a déjà fait son travail : le clavier est revenu.
                            Hotkey::Return => return,
                            Hotkey::Switch => Raccourci::Basculer,
                            Hotkey::Picture => Raccourci::Photo,
                        };
                        let _ = raccourcis.unbounded_send(raccourci);
                    },
                )
            });
        match lance {
            Ok(jeu) => {
                if let Some(ou) = vers {
                    jeu.aller(ou);
                }
                self.dernier_lance = Some(cible);
                self.jeu = Some(jeu);
                self.surveiller_le_jeu(window, cx);
            }
            Err(erreur) => {
                log::error!("the game did not start: {erreur}");
                self.erreur_du_jeu =
                    Some((cible, format!("The game did not start: {erreur}").into()));
            }
        }
        cx.notify();
    }

    fn surveiller_le_jeu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.veille = Some(cx.spawn_in(window, async move |this, cx| {
            let mut donner_la_main = true;
            for tour in 1_u32.. {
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
                                log::error!(
                                    "the game stopped on its own (code {code}): {}",
                                    crate::jeu::journal().display()
                                );
                                let erreur = "The game stopped on its own. Say so in your \
                                    note: what it wrote will be attached.";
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
                            if tour.is_multiple_of(TOURS_PAR_ETAGE) {
                                this.preparer_la_carte(cx);
                            }
                            true
                        }
                        live::State::Starting => true,
                    }
                });
                if !matches!(encore, Ok(true)) {
                    break;
                }
            }
        }));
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
    fn y_aller(&mut self, ou: [f64; 3], cx: &mut Context<Self>) {
        let Some(sujet) = self.ouvert.clone() else {
            return;
        };
        self.choisir_vue(Genre::Jouer, cx);
        if let Some(jeu) = self.jeu.as_ref().filter(|jeu| jeu.cible.sujet == sujet) {
            jeu.aller(ou);
            if !self.muet {
                jeu.donner_la_main();
            }
            return;
        }
        self.jouer(cx);
        if let Some(demande) = &mut self.a_lancer {
            demande.vers = Some(ou);
        }
    }

    fn arreter_le_jeu(&mut self, cx: &mut Context<Self>) {
        self.a_lancer = None;
        if let Some(jeu) = self.jeu.take() {
            jeu.arreter();
        }
        cx.notify();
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
        self.preparer_la_note(montre.as_ref(), window, cx);
        if let Some(montre) = &montre {
            self.montrer_dans_la_liste(montre.sujet, cx);
            if systeme::est_devant(window) {
                self.retenir_ce_qu_on_voit(montre.sujet, cx);
            }
        }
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
        let (liste, note) = {
            let reglages = reglages::lus(cx);
            (reglages.liste, reglages.avis)
        };
        let note = note && montre.as_ref().is_some_and(|montre| montre.vue.is_some());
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
                fenetre.child(self.colonne_liste(&biblio, window, cx))
            })
            .child(self.centre(&biblio, montre.as_ref(), liste, note, window, cx))
            .when(note, |fenetre| {
                fenetre.children(montre.as_ref().map(|montre| self.colonne_note(montre, cx)))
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
        note: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let contenu = match (self.mode_d_emploi, montre) {
            (Some(chapitre), _) => self.vue_mode_d_emploi(chapitre, cx),
            (None, Some(montre)) => self.vue(montre, window, cx),
            (None, None) if biblio.sujets.is_empty() => self.rien_a_voir(biblio, cx),
            (None, None) => self.vue_accueil(biblio, liste, window, cx),
        };
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(couleurs.surface)
            .child(self.entete(biblio, montre, liste, note, cx))
            .children(self.le_lien_ne_mene_a_rien(cx))
            .children(self.proposition(biblio, cx))
            .child(contenu)
            .into_any_element()
    }

    /// Le livrable qu'un lien nomme n'est pas là : un agent d'ailleurs l'annonce avant qu'il n'arrive.
    fn le_lien_ne_mene_a_rien(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let couleurs = cx.theme().colors;
        self.lien_perdu.then(|| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(space::MD)
                .px(space::LG)
                .py(space::SM)
                .bg(couleurs.hue(Status::Waiting).tint)
                .border_b_1()
                .border_color(couleurs.hairline())
                .child(div().flex_1().min_w_0().child(
                    "What this link shows is not in Calque. If it was just delivered, it will show here when it arrives.",
                ))
                .child(
                    IconButton::new("lien.laisser", IconName::X, "Close")
                        .size(ControlSize::Small)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.lien_perdu = false;
                            cx.notify();
                        })),
                )
                .into_any_element()
        })
    }

    /// Ce qu'un agent voudrait montrer, sous l'en-tête : on y va, ou on le laisse.
    fn proposition(&self, biblio: &Bibliotheque, cx: &mut Context<Self>) -> Option<AnyElement> {
        let demande = self.proposee.clone()?;
        let couleurs = cx.theme().colors;
        let nom = &biblio.sujet(&demande.sujet)?.nom;
        let phrase = format!(
            "An agent is showing you “{nom}”, view {}.",
            demande.vue.nom()
        );
        Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(space::MD)
                .px(space::LG)
                .py(space::SM)
                .bg(couleurs.hue(Status::Progress).tint)
                .border_b_1()
                .border_color(couleurs.hairline())
                .child(div().flex_1().min_w_0().truncate().child(phrase))
                .child(
                    Button::new("proposition.aller", "Go there")
                        .size(ControlSize::Small)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.montrer_la_demande(&demande, cx);
                        })),
                )
                .child(
                    IconButton::new("proposition.laisser", IconName::X, "Not now")
                        .size(ControlSize::Small)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.proposee = None;
                            cx.notify();
                        })),
                )
                .into_any_element(),
        )
    }

    fn entete(
        &self,
        biblio: &Bibliotheque,
        montre: Option<&Montre>,
        liste: bool,
        note: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let nom = match (self.mode_d_emploi, montre) {
            (Some(_), _) => Some(SharedString::from("Guide")),
            (None, Some(montre)) => Some(montre.sujet.nom.clone().into()),
            (None, None) => (!biblio.sujets.is_empty()).then(|| "Home".into()),
        };
        let genres: Vec<Genre> = montre
            .iter()
            .flat_map(|montre| montre.vues.iter().map(|vue| vue.genre))
            .collect();
        let choisi = montre
            .and_then(|montre| montre.vue)
            .and_then(|vue| genres.iter().position(|genre| *genre == vue.genre));
        let vues = (!genres.is_empty()).then(|| {
            let segments: Vec<Segment> = genres
                .iter()
                .map(|genre| Segment::new(genre.cle(), genre.nom()).icon(genre.icone()))
                .collect();
            let genres = genres.clone();
            Segmented::new("vues", "View", segments)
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
        let bouton = match self.mode_d_emploi {
            Some(chapitre) => Some(self.chapitres(chapitre, cx).into_any_element()),
            None => vues.map(IntoElement::into_any_element),
        };
        // L'accueil est venu tout seul : ce qu'on regardait reste à un clic.
        let d_ou = (self.mode_d_emploi.is_none() && montre.is_none())
            .then(|| self.d_ou_l_on_vient(biblio))
            .flatten();
        let bouton = bouton.or_else(|| {
            let (cle, nom) = d_ou?;
            let revenir = Button::new("accueil.revenir", format!("Back to “{nom}”"))
                .variant(ButtonVariant::Ghost)
                .size(ControlSize::Small)
                .icon(IconName::ArrowLeft)
                .on_click(cx.listener(move |this, _, _, cx| this.ouvrir_sujet(&cle, cx)));
            Some(revenir.into_any_element())
        });
        let retour = self.mode_d_emploi.map(|_| {
            IconButton::new(
                "mode-d-emploi.fermer",
                IconName::ArrowLeft,
                "Back to the deliverables",
            )
            .on_click(cx.listener(|this, _, _, cx| this.fermer_le_mode_d_emploi(cx)))
        });
        // Ouverte, la liste a ce bouton dans son propre en-tête.
        let volet_gauche = (!liste).then(|| {
            IconButton::new("volet.liste", IconName::PanelLeft, "Show the list")
                .on_click(cx.listener(|this, _, _, cx| this.basculer_la_liste(cx)))
        });
        let volet_droit = montre.map(|_| {
            IconButton::new(
                "volet.note",
                if note {
                    IconName::PanelRightClose
                } else {
                    IconName::PanelRight
                },
                if note {
                    "Hide your note"
                } else {
                    "Show your note"
                },
            )
            .on_click(cx.listener(|this, _, _, cx| this.basculer_la_note(cx)))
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
                    .children(volet_gauche.map(|volet| volet.dans_l_entete()))
                    .children(retour.map(|retour| retour.dans_l_entete()))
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
                    .when(!note, |bout| bout.child(BoutonsDeFenetre)),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn essais() -> Bibliotheque {
        let racine = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../essais/livrables");
        bibliotheque::lire(Path::new(racine))
    }

    #[test]
    fn ctrl_tab_va_au_niveau_puis_revient_a_ce_qu_on_regardait() {
        let biblio = essais();
        let montrer = |sujet: &str, genre| {
            let sujet = biblio.sujet(sujet).unwrap();
            let vues = sujet.vues(None);
            Montre {
                sujet,
                vue: vues.iter().find(|vue| vue.genre == genre).copied(),
                vues,
                rang: 0,
            }
        };
        let fiche = montrer("cabane", Genre::Fiche);
        assert_eq!(fiche.en_face(Some(Genre::Carte)), Some(Genre::Jouer));
        let niveau = montrer("cabane", Genre::Jouer);
        assert_eq!(niveau.en_face(Some(Genre::Fiche)), Some(Genre::Fiche));
        assert_eq!(niveau.en_face(None), Some(Genre::Carte));
        // Une vue que le sujet n'a plus ne compte pas.
        assert_eq!(niveau.en_face(Some(Genre::Film)), Some(Genre::Carte));
        assert_eq!(montrer("chanson", Genre::Musique).en_face(None), None);
    }
}
