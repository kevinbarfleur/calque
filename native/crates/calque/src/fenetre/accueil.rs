//! L'accueil : les livrables récents en grand, puis les dernières livraisons et les notes sans suite.
//!
//! Un livrable y reste une fois ouvert. Il part quand on clique « Done », ou quand de plus récents prennent
//! sa place.
//!
//! Il s'ouvre avec Calque, et revient de lui-même quand un agent livre quelque chose (`revenir_seul`) :
//! en rouvrant la fenêtre, on voit tout de suite ce qu'il y a à regarder.

use super::onglets::Onglet;
use super::rayons::SIGNE;
use super::{Fenetre, REPIT};
use crate::bibliotheque::{Bibliotheque, Etat, Sujet, a_ouvrir};
use crate::chantiers::Ligne;
use crate::depot::Genre;
use crate::paquet;
use crate::reglages;
use crate::retours::{Avis, Retour};
use crate::signes::{self, Signe, Teinte};
use crate::sortes::Sorte;
use crate::systeme;
use crate::temps;
use crate::vignette::{self, Vignette, Vignettes};
use gpui_kit::accesskit::Role;
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Bounds, Context, Corners, Div, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ObjectFit, ParentElement as _, PathBuilder, Pixels, Point, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, canvas,
    div, img, linear_color_stop, linear_gradient, point, px, rgb,
};
use jiff::Timestamp;
use std::cell::Cell;
use std::rc::Rc;
use ui::list_row::{RowMetrics, RowType};
use ui::motion;
use ui::theme::Colors;
use ui::tokens::{glyph, radius, row, space, text};
use ui::{
    ActiveTheme as _, Button, ButtonVariant, ControlSize, IconButton, IconName, ListRow, Status,
};

/// La largeur de la page, marges comprises.
const LARGEUR: Pixels = px(1140.);
/// Au-delà, les livrables se lisent dans la liste.
const FICHES: usize = 24;
/// Ce qu'on a déjà ouvert reste en grand tant qu'il tient là : le premier, et deux rangées de cartes.
const PLACES: usize = 7;
const LIVRAISONS: usize = 9;
const NOTES: usize = 9;
/// Une réponse plus longue cacherait à qui elle s'adresse.
const NOTE_COURTE: usize = 44;

/// Ce que l'accueil retient d'un dessin à l'autre.
#[derive(Default)]
pub(super) struct Accueil {
    pub vignettes: Vignettes,
    defilement: ScrollHandle,
    /// Où commencent les notes, dans la fenêtre.
    notes: Rc<Cell<Option<Pixels>>>,
    /// La fiche sous la souris : sa feuille sort de la pile.
    survolee: Option<String>,
    /// Un livrable est arrivé pendant qu'on se servait de Calque : l'accueil attend qu'on ait fini.
    attend: bool,
    /// Ce qu'on regardait quand l'accueil est venu tout seul.
    pub d_ou: Option<String>,
    /// Ce qu'on vient de retirer, avec ce que les réglages en disaient : de quoi l'annuler.
    pub juste_retires: Vec<Retire>,
}

/// Un livrable retiré de l'accueil : le dépôt qu'on y avait vu, et celui qu'on y gardait.
pub(super) struct Retire {
    cle: String,
    vu: Option<String>,
    garde: Option<String>,
}

/// Où en est un livrable, pour l'accueil.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Etape {
    /// Pas encore ouvert.
    Nouveau,
    /// Ouvert, et pas retiré.
    Garde,
    /// Retiré, ou d'avant.
    Parti,
}

/// Ce que l'accueil montre en grand, du plus récent au plus ancien. Rien de nouveau n'en manque ; le déjà
/// ouvert y reste jusqu'à ce que de plus récents prennent les places.
fn en_grand(etapes: impl IntoIterator<Item = Etape>) -> Vec<bool> {
    let mut prises = 0;
    (etapes.into_iter())
        .map(|etape| {
            let montre = match etape {
                Etape::Nouveau => true,
                Etape::Garde => prises < PLACES,
                Etape::Parti => false,
            };
            prises += usize::from(montre);
            montre
        })
        .collect()
}

/// Un livrable montré en grand.
struct Nouveau<'a> {
    sujet: &'a Sujet,
    /// Il n'a pas encore été ouvert.
    a_voir: bool,
    signe: Signe,
    rayon: Option<&'a str>,
    genre: Option<Genre>,
    sorte: Sorte,
    questions: usize,
}

impl Nouveau<'_> {
    /// Ce qui vient d'arriver se lance.
    fn se_lance(&self) -> bool {
        matches!(self.genre, Some(Genre::Jouer | Genre::Programme))
    }
}

/// Ce que l'agent demande : dans ce qu'il propose de regarder, tout n'est pas une question.
pub(super) fn questions(sujet: &Sujet) -> usize {
    (sujet.depots.first()).map_or(0, |depot| {
        (depot.depot.a_regarder.iter())
            .filter(|ligne| ligne.contains('?'))
            .count()
    })
}

pub(super) fn compter(combien: usize, un: &str, plusieurs: &str) -> String {
    format!("{combien} {}", if combien > 1 { plusieurs } else { un })
}

/// Une phrase d'une seule ligne, sans les marques d'un texte mis en forme.
fn en_ligne(texte: &str) -> String {
    let mots: Vec<&str> = texte.split_whitespace().collect();
    mots.join(" ").replace("**", "").replace('`', "")
}

/// Ce que dit une note, en quelques mots.
fn en_bref(note: &Retour) -> String {
    let dit = (note.reponses.iter().map(|reponse| reponse.reponse.as_str()))
        .chain(note.blocs.iter().map(|bloc| bloc.texte.as_str()))
        .chain(note.texte.lines())
        .map(en_ligne)
        .find(|ligne| !ligne.is_empty());
    match dit {
        Some(dit) if dit.chars().count() > NOTE_COURTE => {
            let debut: String = dit.chars().take(NOTE_COURTE - 1).collect();
            format!("“{}…”", debut.trim_end())
        }
        Some(dit) => format!("“{dit}”"),
        None if note.photos.is_empty() => "A note".to_string(),
        None => compter(note.photos.len(), "photo", "photos"),
    }
}

/// La note la plus récente qui attend une suite, parmi celles des vues montrées.
fn note_sans_suite(sujet: &Sujet) -> Option<&Retour> {
    (sujet.vues(None).iter())
        .flat_map(|vue| sujet.notes(&vue.depot.cle))
        .filter(|note| note.avis != Avis::Bon)
        .max_by_key(|note| note.quand())
}

impl Fenetre {
    /// Va à l'accueil, parce qu'on l'a demandé.
    pub(super) fn aller_a_l_accueil(&mut self, cx: &mut Context<Self>) {
        self.quitter_pour_l_accueil(cx);
        self.accueil.d_ou = None;
    }

    fn quitter_pour_l_accueil(&mut self, cx: &mut Context<Self>) {
        self.accueil.attend = false;
        self.accueil.survolee = None;
        self.accueil.juste_retires.clear();
        // Déjà sur l'accueil, on garde le chemin du retour.
        if let Some(cle) = self.ouvert.take() {
            self.accueil.d_ou = Some(cle);
        }
        self.onglet = Onglet::Accueil;
        self.tenu_dans_l_onglet = None;
        self.mode_d_emploi = None;
        self.note_en_cours = None;
        self.groupe_garde = None;
        self.message = None;
        self.lieu = None;
        (self.accueil.defilement).set_offset(Point::default());
        cx.notify();
    }

    /// Quelqu'un se sert de Calque : il l'a devant lui, il joue, ou il vient d'écrire. Une fenêtre réduite
    /// ne sert à personne.
    pub(super) fn on_s_en_sert(&self, window: &Window) -> bool {
        let ecrit = (self.derniere_ecriture).is_some_and(|quand| quand.elapsed() < REPIT);
        !systeme::est_reduite(window)
            && (ecrit || self.en_jeu().is_some() || systeme::est_devant(window))
    }

    /// Un agent vient de livrer, ou demande l'accueil.
    pub(super) fn vouloir_l_accueil(&mut self) {
        self.accueil.attend = true;
    }

    pub(super) fn ne_plus_vouloir_l_accueil(&mut self) {
        self.accueil.attend = false;
    }

    /// Remet Calque sur l'accueil si un livrable attend, dès que plus personne ne s'en sert.
    pub(super) fn revenir_seul(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.accueil.attend && !self.on_s_en_sert(window) {
            self.quitter_pour_l_accueil(cx);
        }
    }

    /// Le nom de ce qu'on regardait avant que l'accueil vienne tout seul.
    pub(super) fn d_ou_l_on_vient(&self, biblio: &Bibliotheque) -> Option<(String, String)> {
        let cle = self.accueil.d_ou.as_ref()?;
        Some((cle.clone(), biblio.sujet(cle)?.nom.clone()))
    }

    /// L'image d'un sujet. La première fois, elle se cherche à côté, et la page se redessine ensuite.
    fn vignette(&mut self, sujet: &Sujet, cx: &mut Context<Self>) -> Vignette {
        let Some(dernier) = sujet.depots.first() else {
            return Vignette::Aucune;
        };
        // Ses fichiers sont encore dans leur paquet.
        let replie = (dernier.depot.paquet.as_ref())
            .is_some_and(|paquet| paquet::etat(&dernier.dossier, paquet) != paquet::Etat::Deplie);
        if replie {
            return Vignette::EnCours;
        }
        if let Some(connue) = self.accueil.vignettes.demander(&dernier.dossier) {
            return connue;
        }
        let (dossier, depots) = (dernier.dossier.clone(), vignette::ou_chercher(sujet));
        let travail = (cx.background_executor()).spawn(async move { vignette::preparer(&depots) });
        cx.spawn(async move |this, cx| {
            let trouvee = travail.await;
            let _ = this.update(cx, |this, cx| {
                this.accueil.vignettes.ranger(&dossier, trouvee);
                cx.notify();
            });
        })
        .detach();
        Vignette::EnCours
    }

    /// Les livrables montrés en grand, du plus récent au plus ancien.
    fn sur_l_accueil<'a>(&self, biblio: &'a Bibliotheque, cx: &Context<Self>) -> Vec<&'a Sujet> {
        let reglages = reglages::lus(cx);
        let etapes = biblio.sujets.iter().map(|sujet| {
            let garde = |sujet: &Sujet| {
                (sujet.depots.first()).is_some_and(|depot| reglages.garde(&sujet.cle, &depot.cle))
            };
            match sujet {
                sujet if self.est_nouveau(sujet, cx) => Etape::Nouveau,
                sujet if garde(sujet) && !self.est_archive(sujet) => Etape::Garde,
                _ => Etape::Parti,
            }
        });
        (biblio.sujets.iter().zip(en_grand(etapes)))
            .filter_map(|(sujet, montre)| montre.then_some(sujet))
            .collect()
    }

    pub(super) fn est_sur_l_accueil(&self, sujet: &Sujet, cx: &Context<Self>) -> bool {
        (self.sur_l_accueil(&self.biblio, cx).iter()).any(|montre| montre.cle == sujet.cle)
    }

    /// Avant la 1.3.2, ouvrir un livrable le retirait de l'accueil : la première fois, les plus récents y
    /// reviennent.
    pub(super) fn garder_les_recents(&self, cx: &mut Context<Self>) {
        if reglages::lus(cx).gardes.is_some() || self.biblio.sujets.is_empty() {
            return;
        }
        let recents: Vec<(String, String)> = (self.biblio.sujets.iter())
            .filter(|sujet| !self.est_archive(sujet))
            .take(PLACES)
            .filter(|sujet| !self.est_nouveau(sujet, cx))
            .filter_map(|sujet| Some((sujet.cle.clone(), sujet.depots.first()?.cle.clone())))
            .collect();
        reglages::changer(cx, |reglages| {
            reglages.gardes = Some(recents.into_iter().collect());
        });
    }

    /// « Done » : on en a fini avec ces livrables.
    pub(super) fn retirer_de_l_accueil(&mut self, cles: &[String], cx: &mut Context<Self>) {
        let biblio = self.biblio.clone();
        let avant = reglages::lus(cx);
        self.accueil.juste_retires = (cles.iter())
            .map(|cle| Retire {
                cle: cle.clone(),
                vu: avant.vus.get(cle).cloned(),
                garde: (avant.gardes.as_ref()).and_then(|gardes| gardes.get(cle).cloned()),
            })
            .collect();
        reglages::changer(cx, |reglages| {
            for sujet in cles.iter().filter_map(|cle| biblio.sujet(cle)) {
                if let Some(dernier) = sujet.depots.first() {
                    reglages.marquer_vu(&sujet.cle, &dernier.cle);
                }
                reglages.ne_plus_garder(&sujet.cle);
            }
        });
        self.accueil.survolee = None;
        cx.notify();
    }

    /// Le dernier « Done » n'a pas eu lieu.
    fn annuler_le_retrait(&mut self, cx: &mut Context<Self>) {
        let avant = std::mem::take(&mut self.accueil.juste_retires);
        reglages::changer(cx, |reglages| {
            for Retire { cle, vu, garde } in avant {
                if let Some(garde) = garde {
                    reglages.garder(&cle, &garde);
                }
                match vu {
                    Some(vu) => reglages.vus.insert(cle, vu),
                    None => reglages.vus.remove(&cle),
                };
            }
        });
        cx.notify();
    }

    /// Fait revenir un livrable sur l'accueil. S'il est ouvert, on y va aussi : resté sous les yeux, il
    /// redeviendrait vu tout de suite.
    pub(super) fn remettre_sur_l_accueil(&mut self, cle: &str, cx: &mut Context<Self>) {
        reglages::changer(cx, |reglages| reglages.marquer_non_vu(cle));
        self.accueil.juste_retires.clear();
        if self.ouvert.as_deref() == Some(cle) {
            self.aller_a_l_accueil(cx);
        }
        // En haut de l'accueil, là où il revient.
        (self.accueil.defilement).set_offset(Point::default());
        cx.notify();
    }

    /// Ouvre un livrable neuf sur ce qu'il apporte. `joue` lance son niveau, ou son programme.
    fn ouvrir_le_nouveau(&mut self, cle: &str, joue: bool, cx: &mut Context<Self>) {
        self.versions.remove(cle);
        self.genres.remove(cle);
        self.montrer_dans_la_liste(cle);
        self.ouvrir_sujet(cle, cx);
        if !joue {
            return;
        }
        let biblio = self.biblio.clone();
        let programme = biblio.sujet(cle).and_then(|sujet| {
            (sujet.vues(None).into_iter())
                .find(|vue| vue.genre == Genre::Programme && sujet.genre() == Some(vue.genre))
        });
        match programme {
            Some(vue) => {
                self.choisir_vue(Genre::Programme, cx);
                if let [element, ..] = vue.elements {
                    self.lancer_a_part(&vue.depot.dossier, element, cx);
                }
            }
            None => {
                self.choisir_vue(Genre::Jouer, cx);
                self.jouer(cx);
            }
        }
    }

    /// Le dossier d'un sujet, et son signe. Sans dossier, le signe de ce qu'il montre.
    fn signe_de<'a>(&self, lignes: &[Ligne<'a>], sujet: &Sujet) -> (Signe, Option<&'a str>) {
        let ligne = lignes.iter().find(|ligne| ligne.contient(&sujet.cle));
        match ligne.and_then(|ligne| ligne.rayon) {
            Some(nom) => (signes::du_nom(nom), Some(nom)),
            None => {
                let icone = sujet.genre().map_or(IconName::File, |genre| genre.icone());
                let teinte = Teinte::Gris;
                (Signe { icone, teinte }, None)
            }
        }
    }

    pub(super) fn vue_accueil(
        &mut self,
        biblio: &Bibliotheque,
        liste: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let maintenant = Timestamp::now();
        let lignes = biblio.lignes();
        let nouveaux: Vec<Nouveau> = (self.sur_l_accueil(biblio, cx).into_iter())
            .map(|sujet| {
                let (signe, rayon) = self.signe_de(&lignes, sujet);
                Nouveau {
                    sujet,
                    a_voir: self.est_nouveau(sujet, cx),
                    signe,
                    rayon,
                    genre: a_ouvrir(&sujet.vues(None)).map(|vue| vue.genre),
                    sorte: sujet.sorte(),
                    questions: questions(sujet),
                }
            })
            .collect();
        let archive = |sujet: &Sujet| biblio.est_archive(sujet);
        let notes: Vec<(&Sujet, &Retour)> = (biblio.sujets.iter())
            .filter(|sujet| sujet.etat() == Etat::Note && !archive(sujet))
            .filter_map(|sujet| Some((sujet, note_sans_suite(sujet)?)))
            .collect();

        let marge = space::XXXL;
        let centre =
            window.viewport_size().width - if liste { super::liste::LARGEUR } else { px(0.) };
        let large = (centre.min(LARGEUR) - marge * 2.).max(px(320.));

        let tete = self.tete_de_l_accueil(&nouveaux, notes.len(), large, maintenant, window, cx);
        let mut page = div().w(large).flex().flex_col().child(tete);
        match nouveaux.split_first() {
            None => page = page.child(rien_de_nouveau(&couleurs)),
            Some((premier, autres)) => {
                page = page.child(self.vedette(premier, large, maintenant, window, cx));
                if !autres.is_empty() {
                    page = page.child(self.fiches(autres, large, maintenant, window, cx));
                }
            }
        }
        let cles: Vec<String> = nouveaux.iter().map(|neuf| neuf.sujet.cle.clone()).collect();
        let annuler = self.de_quoi_annuler(biblio, cx);
        if cles.len() > 1 || annuler.is_some() {
            page = page.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(space::MD)
                    .pt(space::XL)
                    .when(cles.len() > 1, |ligne| {
                        ligne.child(
                            Button::new("accueil.tout-retirer", "Clear the home screen")
                                .variant(ButtonVariant::Ghost)
                                .icon(IconName::CheckCheck)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.retirer_de_l_accueil(&cles, cx);
                                })),
                        )
                    })
                    .children(annuler),
            );
        }
        let cote_a_cote = large >= px(760.);
        let livraisons = self.livraisons(biblio, &archive, maintenant, cx);
        let notes = self.notes_sans_suite(&notes, maintenant, cx);
        let deux = div()
            .w_full()
            .pt(px(38.))
            .flex()
            .gap(px(40.))
            .when(!cote_a_cote, |deux| deux.flex_col())
            .child(livraisons.min_w_0().when(cote_a_cote, |section| {
                section.flex_grow(1.5).flex_basis(px(0.))
            }))
            .child(notes.min_w_0().when(cote_a_cote, |section| {
                section.flex_grow(1.).flex_basis(px(0.))
            }));
        div()
            .id("accueil")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .track_scroll(&self.accueil.defilement)
            .child(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .pt(px(30.))
                    .pb(px(56.))
                    .child(page.child(deux)),
            )
            .into_any_element()
    }

    /// Après un « Done », ce qui a quitté l'accueil et le bouton pour le rappeler.
    fn de_quoi_annuler(&self, biblio: &Bibliotheque, cx: &mut Context<Self>) -> Option<Div> {
        let couleurs = cx.theme().colors;
        let dit = match self.accueil.juste_retires.as_slice() {
            [] => return None,
            [seul] => format!("“{}” is off the home screen.", biblio.sujet(&seul.cle)?.nom),
            plusieurs => format!("{} deliverables are off the home screen.", plusieurs.len()),
        };
        Some(
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(space::MD)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(couleurs.text_secondary)
                        .child(dit),
                )
                .child(
                    Button::new("accueil.annuler", "Undo")
                        .icon(IconName::RotateCcw)
                        .on_click(cx.listener(|this, _, _, cx| this.annuler_le_retrait(cx))),
                ),
        )
    }

    /// Ce qui attend, en une phrase ; à droite, la pile dessinée et ce qu'elle dit.
    fn tete_de_l_accueil(
        &self,
        nouveaux: &[Nouveau],
        notes: usize,
        large: Pixels,
        maintenant: Timestamp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let couleurs = cx.theme().colors;
        // Ce qu'on a déjà ouvert reste en grand, mais n'attend plus.
        let nouveaux: Vec<&Nouveau> = nouveaux.iter().filter(|neuf| neuf.a_voir).collect();
        let questions: usize = nouveaux.iter().map(|neuf| neuf.questions).sum();
        let titre = match nouveaux.len() {
            0 => "You have seen everything".to_string(),
            combien => compter(combien, "deliverable to look at", "deliverables to look at"),
        };
        let mut phrase = temps::date_du_jour(maintenant);
        if let Some(dernier) = nouveaux.first() {
            let depuis = temps::depuis(dernier.sujet.date(), maintenant);
            phrase += &format!(", the last one arrived {depuis}");
        }
        let dessine = large >= px(760.) && nouveaux.len() + notes > 0;
        let en_mots = [
            (questions, "question for you", "questions for you"),
            (notes, "unanswered note", "unanswered notes"),
        ];
        let en_mots: Vec<String> = (en_mots.into_iter())
            .filter(|(combien, ..)| *combien > 0)
            .map(|(combien, un, plusieurs)| compter(combien, un, plusieurs))
            .collect();
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(space::XXXL)
            .pb(space::XXL)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(28.))
                            .line_height(px(34.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(titre),
                    )
                    .child(
                        div()
                            .pt(space::XS)
                            .text_size(text::LEAD.0)
                            .line_height(text::LEAD.1)
                            .text_color(couleurs.text_secondary)
                            .child(phrase)
                            .when(!dessine && !en_mots.is_empty(), |phrases| {
                                phrases.child(div().child(en_mots.join(", ")))
                            }),
                    ),
            )
            .when(dessine, |tete| {
                tete.child(self.pile(&nouveaux, questions, notes, window, cx))
            })
    }

    /// La pile : une feuille de calque par livrable à regarder, à la couleur de son dossier, posées
    /// au-dessus des notes sans suite. Un fil mène de chaque paquet à son nombre.
    fn pile(
        &self,
        nouveaux: &[&Nouveau],
        questions: usize,
        notes: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let couleurs = cx.theme().colors;
        let pile = Pile::de(nouveaux.len(), notes);
        let mut feuilles = Vec::new();
        for rang in 0..pile.notes.len() {
            feuilles.push(Feuille {
                y: pile.notes[rang],
                couleur: couleurs.hue(Status::Waiting).solid,
                sortie: 0.,
                dessin: (rang + 1 == pile.notes.len()).then_some(Dessin::Note),
            });
        }
        // La plus récente est sur le dessus.
        for (rang, neuf) in nouveaux.iter().take(pile.nouveaux.len()).enumerate().rev() {
            let sortie = transition(
                SharedString::from(format!("accueil.feuille.{}", neuf.sujet.cle)),
                if self.accueil.survolee.as_ref() == Some(&neuf.sujet.cle) {
                    1.
                } else {
                    0.
                },
                motion::slide(),
                window,
                cx,
            );
            feuilles.push(Feuille {
                y: pile.nouveaux[rang],
                couleur: neuf.signe.teinte.couleur(),
                sortie,
                dessin: (rang == 0).then_some(Dessin::Page),
            });
        }
        let trait_ = couleurs.wash(0.28);
        let fils = [
            pile.fil_des_questions.filter(|_| questions > 0),
            pile.fil_des_notes,
        ];
        let hauteur = pile.hauteur;
        let toile = canvas(
            |_, _, _| {},
            move |place, (), window, _| {
                dessiner_la_pile(place, &feuilles, &fils, trait_, window);
            },
        )
        .absolute()
        .inset_0()
        .size_full();
        let dire = |combien: usize, un: &str, plusieurs: &str| {
            div()
                .flex()
                .gap(px(7.))
                .child(
                    div()
                        .text_size(px(22.))
                        .line_height(px(28.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(combien.to_string()),
                )
                .child(
                    // Sur la même ligne d'écriture que le nombre, plus grand.
                    div()
                        .pt(px(3.))
                        .line_height(px(25.))
                        .text_color(couleurs.text_secondary)
                        .child(if combien > 1 { plusieurs } else { un }.to_string()),
                )
        };
        let poser = |y: f32| {
            div()
                .absolute()
                .left(px(Pile::MOTS))
                .top(px(y - 14.))
                .whitespace_nowrap()
        };
        div()
            .relative()
            .flex_none()
            .w(px(Pile::LARGEUR))
            .h(px(hauteur))
            .child(toile)
            .children(fils[0].map(|fil| {
                poser(fil.vers).child(dire(questions, "question for you", "questions for you"))
            }))
            .children(fils[1].map(|fil| {
                poser(fil.vers).child(
                    dire(notes, "unanswered note", "unanswered notes")
                        .id("accueil.voir-les-notes")
                        .role(Role::Button)
                        .aria_label(compter(notes, "unanswered note", "unanswered notes"))
                        .cursor_pointer()
                        .rounded(radius::CONTROL)
                        .px(space::SM)
                        .mx(-space::SM)
                        .hover(|style| style.bg(couleurs.wash(couleurs.state.hover)))
                        .on_click(cx.listener(|this, _, _, cx| this.montrer_les_notes(cx))),
                )
            }))
    }

    fn montrer_les_notes(&mut self, cx: &mut Context<Self>) {
        let defilement = &self.accueil.defilement;
        if let Some(notes) = self.accueil.notes.get() {
            let ici = defilement.offset();
            let monter = notes - defilement.bounds().top() - space::XXL;
            // La page s'arrête à sa fin, même si les notes n'arrivent pas tout en haut.
            let y = (ici.y - monter).max(-defilement.max_offset().y).min(px(0.));
            defilement.set_offset(point(ici.x, y));
            cx.notify();
        }
    }

    /// L'image d'un livrable, à la forme de l'accueil. Sans image, la couleur de son dossier.
    fn image_du_nouveau(
        &mut self,
        neuf: &Nouveau,
        large: Pixels,
        coins: Corners<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let couleurs = cx.theme().colors;
        let cadre = arrondir(div().relative().overflow_hidden(), coins);
        match self.vignette(neuf.sujet, cx) {
            Vignette::Prete(tailles) => {
                let vignette = tailles.vignette(large.as_f32() * window.scale_factor());
                // Une image ne se coupe pas aux coins de son cadre : elle a les siens.
                let image = arrondir(img(vignette.clone()), coins);
                cadre.child(image.size_full().object_fit(ObjectFit::Cover))
            }
            Vignette::EnCours => cadre.bg(couleurs.wash(0.05)),
            Vignette::Aucune => {
                let encre = neuf.signe.teinte.encre(&couleurs);
                cadre
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(linear_gradient(
                        155.,
                        linear_color_stop(encre.opacity(0.26), 0.),
                        linear_color_stop(encre.opacity(0.06), 1.),
                    ))
                    .child(neuf.sorte.trace(px(44.), encre.opacity(0.75)))
            }
        }
    }

    /// Le dernier arrivé, en grand.
    fn vedette(
        &mut self,
        neuf: &Nouveau,
        large: Pixels,
        maintenant: Timestamp,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let cle = neuf.sujet.cle.clone();
        let en_ligne_ = large >= px(720.);
        let image = if en_ligne_ {
            ((large - px(2.)) * 0.6).floor()
        } else {
            large - px(2.)
        };
        let dernier = neuf.sujet.depots.first();
        let (titre, change, fil) = dernier.map_or_else(Default::default, |depot| {
            (
                en_ligne(&depot.depot.titre),
                en_ligne(&depot.depot.change),
                depot.depot.fil.clone(),
            )
        });
        let joue = neuf.se_lance();
        let (a_ouvrir, a_voir, au_dos) = (cle.clone(), cle.clone(), cle.clone());
        let coin = radius::DIALOG - px(1.);
        let coins = Corners {
            top_left: coin,
            top_right: if en_ligne_ { px(0.) } else { coin },
            bottom_left: if en_ligne_ { coin } else { px(0.) },
            bottom_right: px(0.),
        };
        let illustration = self
            .image_du_nouveau(neuf, image, coins, window, cx)
            .id("accueil.vedette.image")
            .role(Role::Button)
            .aria_label(format!("Open “{}”", neuf.sujet.nom))
            .flex_none()
            .w(image)
            .min_h(image / vignette::FORME)
            .cursor_pointer()
            .when(!en_ligne_, |cadre| cadre.h(image / vignette::FORME))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.ouvrir_le_nouveau(&au_dos, false, cx);
            }));
        let panneau = div()
            .flex_1()
            .min_w_0()
            .p(space::XXL)
            .flex()
            .flex_col()
            .child(d_ou_ca_vient(neuf, maintenant, &couleurs))
            .child(
                div()
                    .pt(space::LG)
                    .text_size(px(21.))
                    .line_height(px(27.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(neuf.sujet.nom.clone()),
            )
            .when(!titre.is_empty(), |panneau| {
                panneau.child(
                    div()
                        .pt(space::XS)
                        .text_size(text::LEAD.0)
                        .line_height(text::LEAD.1)
                        .font_weight(FontWeight::MEDIUM)
                        .line_clamp(2)
                        .child(titre),
                )
            })
            .when(!change.is_empty(), |panneau| {
                panneau.child(
                    div()
                        .pt(space::MD)
                        .text_size(text::LEAD.0)
                        .line_height(text::LEAD.1)
                        .text_color(couleurs.text_secondary)
                        .child(
                            div()
                                .overflow_hidden()
                                .text_ellipsis()
                                .line_clamp(4)
                                .child(change),
                        ),
                )
            })
            .child(qui(&fil, neuf.questions, " for you", &couleurs).pt(space::LG))
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .gap(space::MD)
                    .pt(space::XL)
                    .child(
                        Button::new("accueil.vedette.ouvrir", if joue { "Play" } else { "Open" })
                            .variant(ButtonVariant::Primary)
                            .size(ControlSize::Large)
                            .icon(if joue {
                                IconName::Play
                            } else {
                                IconName::ArrowRight
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.ouvrir_le_nouveau(&a_ouvrir, joue, cx);
                            })),
                    )
                    .child(
                        Button::new("accueil.vedette.fini", "Done")
                            .size(ControlSize::Large)
                            .icon(IconName::Check)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.retirer_de_l_accueil(std::slice::from_ref(&a_voir), cx);
                            })),
                    ),
            );
        div()
            .id("accueil.vedette")
            .w_full()
            .rounded(radius::DIALOG)
            .border_1()
            .border_color(couleurs.hairline())
            .bg(couleurs.raised)
            .flex()
            .when(!en_ligne_, |carte| carte.flex_col())
            .on_hover(self.suivre_la_souris(cle, cx))
            .child(illustration)
            .child(panneau)
            .into_any_element()
    }

    fn suivre_la_souris(
        &self,
        cle: String,
        cx: &mut Context<Self>,
    ) -> impl Fn(&bool, &mut Window, &mut gpui_kit::App) + 'static {
        cx.listener(move |this, dessus: &bool, _, cx| {
            let avant = this.accueil.survolee.clone();
            if *dessus {
                this.accueil.survolee = Some(cle.clone());
            } else if avant.as_ref() == Some(&cle) {
                this.accueil.survolee = None;
            }
            if avant != this.accueil.survolee {
                cx.notify();
            }
        })
    }

    /// Les autres nouveaux, en cartes.
    fn fiches(
        &mut self,
        nouveaux: &[Nouveau],
        large: Pixels,
        maintenant: Timestamp,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let colonnes = match large {
            large if large >= px(840.) => 3.,
            large if large >= px(480.) => 2.,
            _ => 1.,
        };
        let ecart = space::XL;
        let cote = ((large - ecart * (colonnes - 1.)) / colonnes).floor();
        let mut grille = div().w_full().pt(ecart).flex().flex_wrap().gap(ecart);
        for neuf in nouveaux.iter().take(FICHES) {
            grille = grille.child(self.fiche(neuf, cote, maintenant, window, cx));
        }
        let restent = nouveaux.len().saturating_sub(FICHES);
        div()
            .w_full()
            .child(grille)
            .when(restent > 0, |bloc| {
                bloc.child(
                    div()
                        .pt(space::LG)
                        .text_color(couleurs.text_secondary)
                        .child(format!("And {restent} more, in the list.")),
                )
            })
            .into_any_element()
    }

    fn fiche(
        &mut self,
        neuf: &Nouveau,
        cote: Pixels,
        maintenant: Timestamp,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let sujet = neuf.sujet;
        let cle = sujet.cle.clone();
        let groupe = SharedString::from(format!("accueil.fiche.{cle}"));
        let dernier = sujet.depots.first();
        let (titre, fil) = dernier.map_or_else(Default::default, |depot| {
            (en_ligne(&depot.depot.titre), depot.depot.fil.clone())
        });
        let coin = radius::OVERLAY - px(1.);
        let coins = Corners {
            top_left: coin,
            top_right: coin,
            ..Corners::default()
        };
        let image = cote - px(2.);
        let illustration = self
            .image_du_nouveau(neuf, image, coins, window, cx)
            .w(image)
            .h((image / vignette::FORME).floor());
        let sur_l_image = || {
            div()
                .absolute()
                .top(px(10.))
                .h(px(24.))
                .px(px(9.))
                .flex()
                .items_center()
                .gap(px(5.))
                .rounded(radius::PILL)
                .bg(rgb(0x0f0f12))
                .text_color(rgb(0xffffff))
                .text_size(text::SMALL.0)
                .font_weight(FontWeight::MEDIUM)
        };
        let blanc: Hsla = rgb(0xffffff).into();
        // Un jeu se lance d'ici, sans passer par sa page.
        let lancer = neuf.se_lance().then(|| {
            let a_jouer = cle.clone();
            div()
                .id(SharedString::from(format!("accueil.jouer.{cle}")))
                .role(Role::Button)
                .aria_label(format!("Play “{}”", sujet.nom))
                .absolute()
                .right(px(10.))
                .bottom(px(10.))
                .size(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(radius::PILL)
                .border_1()
                .border_color(blanc.opacity(0.18))
                .bg(Hsla::from(rgb(0x141418)).opacity(0.55))
                .hover(|style| style.bg(Hsla::from(rgb(0x141418)).opacity(0.85)))
                .cursor_pointer()
                .occlude()
                .child(lecture(px(13.), blanc))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.ouvrir_le_nouveau(&a_jouer, true, cx);
                }))
        });
        let illustration = illustration.children(lancer);
        let (a_ouvrir, a_voir) = (cle.clone(), cle.clone());
        let vu = sur_l_image()
            .id(SharedString::from(format!("accueil.vu.{cle}")))
            .role(Role::Button)
            .aria_label(format!("Take “{}” off the home screen", sujet.nom))
            .right(px(10.))
            .opacity(0.)
            .group_hover(groupe.clone(), |style| style.opacity(0.9))
            .hover(|style| style.opacity(1.))
            .cursor_pointer()
            .occlude()
            .child(ui::icon(IconName::Check, glyph::XS, blanc))
            .child("Done")
            .on_click(cx.listener(move |this, _, _, cx| {
                this.retirer_de_l_accueil(std::slice::from_ref(&a_voir), cx);
            }));
        let dit = div()
            .flex_1()
            .p(px(14.))
            .pt(space::LG)
            .flex()
            .flex_col()
            .child(d_ou_ca_vient(neuf, maintenant, &couleurs))
            .child(
                div()
                    .pt(px(7.))
                    .truncate()
                    .text_size(text::LEAD.0)
                    .line_height(text::LEAD.1)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(sujet.nom.clone()),
            )
            .child(
                div()
                    .min_h(text::BODY.1 * 2.)
                    .text_color(couleurs.text_secondary)
                    .child(
                        div()
                            .overflow_hidden()
                            .text_ellipsis()
                            .line_clamp(2)
                            .child(titre),
                    ),
            )
            .child(qui(&fil, neuf.questions, "", &couleurs).pt(space::MD));
        div()
            .id(groupe.clone())
            .group(groupe)
            .role(Role::Button)
            .aria_label(format!("Open “{}”", sujet.nom))
            .relative()
            .w(cote)
            .flex_none()
            .flex()
            .flex_col()
            .rounded(radius::OVERLAY)
            .border_1()
            .border_color(couleurs.hairline())
            .bg(couleurs.raised)
            .cursor_pointer()
            .hover(|style| style.border_color(couleurs.wash(0.28)))
            .on_hover(self.suivre_la_souris(cle, cx))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.ouvrir_le_nouveau(&a_ouvrir, false, cx);
            }))
            .child(illustration)
            .child(dit)
            .child(vu)
            .into_any_element()
    }

    /// Un livrable dans une des deux listes du bas.
    fn passage(
        &self,
        id: String,
        sujet: &Sujet,
        dit: String,
        quand: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let cle = sujet.cle.clone();
        let non_vu = (self.peut_revenir_sur_l_accueil(sujet, cx)).then(|| {
            let cle = cle.clone();
            IconButton::new(
                format!("{id}.non-vu"),
                IconName::CircleDot,
                format!("Put “{}” back on the home screen", sujet.nom),
            )
            .size(ControlSize::Small)
            .on_click(cx.listener(move |this, _, _, cx| this.remettre_sur_l_accueil(&cle, cx)))
        });
        let ligne = ListRow::new(id, sujet.nom.clone());
        let ligne = match non_vu {
            Some(bouton) => ligne.actions(bouton),
            None => ligne,
        };
        ligne
            .metrics(RowMetrics {
                padding_left: space::MD,
                padding_right: space::MD,
                gap: px(10.),
                kind: RowType {
                    title: (text::BODY.0, row::TITLE_LINE),
                    title_weight: FontWeight::MEDIUM,
                    second: text::SMALL,
                },
                ..RowMetrics::of(ControlSize::Medium)
            })
            .leading(sujet.sorte().signe(SIGNE, &couleurs))
            .subtitle(dit)
            .trailing(quand)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.montrer_dans_la_liste(&cle);
                this.ouvrir_sujet(&cle, cx);
            }))
            .into_any_element()
    }

    fn livraisons(
        &self,
        biblio: &Bibliotheque,
        archive: &impl Fn(&Sujet) -> bool,
        maintenant: Timestamp,
        cx: &mut Context<Self>,
    ) -> Div {
        let couleurs = cx.theme().colors;
        let mut section = section(
            "Latest deliveries",
            "All of them, in the order they arrive.",
            &couleurs,
        );
        let mut jour_d_avant = String::new();
        let sujets = biblio.sujets.iter().filter(|sujet| !archive(sujet));
        for sujet in sujets.take(LIVRAISONS) {
            let (jour, heure) = temps::jour_et_heure(sujet.date(), maintenant);
            if jour != jour_d_avant {
                section = section.child(
                    div()
                        .px(space::MD)
                        .pt(px(10.))
                        .pb(space::XS)
                        .text_size(text::SMALL.0)
                        .line_height(text::SMALL.1)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(couleurs.text_tertiary)
                        .child(jour.clone()),
                );
                jour_d_avant = jour;
            }
            let dit = sujet.depots.first().map_or_else(String::new, |depot| {
                match en_ligne(&depot.depot.titre) {
                    titre if titre.is_empty() => depot.depot.fil.clone(),
                    titre => titre,
                }
            });
            let id = format!("accueil.livraison.{}", sujet.cle);
            section = section.child(self.passage(id, sujet, dit, heure, cx));
        }
        section
    }

    fn notes_sans_suite(
        &self,
        notes: &[(&Sujet, &Retour)],
        maintenant: Timestamp,
        cx: &mut Context<Self>,
    ) -> Div {
        let couleurs = cx.theme().colors;
        let ou = self.accueil.notes.clone();
        // Où elles commencent, pour y descendre d'un clic.
        let debut = canvas(
            move |place: Bounds<Pixels>, _, _| ou.set(Some(place.top())),
            |_, (), _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size(px(1.));
        let aide = if notes.is_empty() {
            "None: each one got a new delivery, or an “All good”."
        } else {
            "No delivery has come since you wrote them."
        };
        let mut section = section("Your unanswered notes", aide, &couleurs)
            .relative()
            .child(debut);
        for (sujet, note) in notes.iter().take(NOTES) {
            let quand = note.quand().map_or_else(String::new, |quand| {
                match temps::jour_et_heure(quand, maintenant) {
                    (jour, heure) if jour == "Today" => heure,
                    (jour, _) => jour.to_lowercase(),
                }
            });
            let dit = format!("{}, for {}", en_bref(note), note.fil);
            let id = format!("accueil.note.{}", sujet.cle);
            section = section.child(self.passage(id, sujet, dit, quand, cx));
        }
        let restent = notes.len().saturating_sub(NOTES);
        section.when(restent > 0, |section| {
            section.child(
                div()
                    .px(space::MD)
                    .pt(space::SM)
                    .text_size(text::SMALL.0)
                    .text_color(couleurs.text_tertiary)
                    .child(format!("And {restent} more.")),
            )
        })
    }
}

fn arrondir<E: gpui_kit::Styled>(element: E, coins: Corners<Pixels>) -> E {
    element
        .rounded_tl(coins.top_left)
        .rounded_tr(coins.top_right)
        .rounded_bl(coins.bottom_left)
        .rounded_br(coins.bottom_right)
}

fn section(titre: &'static str, aide: &'static str, couleurs: &Colors) -> Div {
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .px(space::MD)
                .text_size(text::TITLE.0)
                .line_height(text::TITLE.1)
                .font_weight(FontWeight::SEMIBOLD)
                .child(titre),
        )
        .child(
            div()
                .px(space::MD)
                .pb(space::SM)
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .text_color(couleurs.text_tertiary)
                .child(aide),
        )
}

/// Ce que c'est, son dossier, s'il attend encore, et depuis quand.
fn d_ou_ca_vient(neuf: &Nouveau, maintenant: Timestamp, couleurs: &Colors) -> Div {
    let encre = match neuf.sorte {
        Sorte::Jeu => neuf.sorte.encre(couleurs),
        _ => couleurs.text_secondary,
    };
    let point = || {
        div()
            .flex_none()
            .mx(px(2.))
            .size(px(2.))
            .rounded(radius::PILL)
            .bg(couleurs.text_tertiary)
    };
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(text::SMALL.0)
        .line_height(text::SMALL.1)
        .text_color(couleurs.text_tertiary)
        .child(neuf.sorte.signe(glyph::MD, couleurs))
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::MEDIUM)
                .text_color(encre)
                .child(neuf.sorte.nom()),
        )
        .children(neuf.rayon.map(|_| point()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .children(neuf.rayon.map(str::to_string)),
        )
        // Le rond de la liste : pas encore ouvert.
        .when(neuf.a_voir, |ligne| {
            ligne.child(
                div()
                    .flex_none()
                    .size(px(7.))
                    .rounded(radius::PILL)
                    .bg(couleurs.hue(Status::Progress).solid),
            )
        })
        .child(
            div()
                .flex_none()
                .child(temps::court(neuf.sujet.date(), maintenant)),
        )
}

/// Qui l'a livré, et combien de questions il pose.
fn qui(fil: &str, questions: usize, a_qui: &str, couleurs: &Colors) -> Div {
    let questions = (questions > 0)
        .then(|| format!(", {}{a_qui}", compter(questions, "question", "questions")));
    div()
        .truncate()
        .text_size(text::SMALL.0)
        .line_height(text::SMALL.1)
        .text_color(couleurs.text_tertiary)
        .child(format!("{fil}{}", questions.unwrap_or_default()))
}

/// Un triangle plein, posé un peu à droite pour paraître au milieu.
fn lecture(cote: Pixels, encre: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |place, (), window, _| {
            let mut trace = PathBuilder::fill();
            let vers = |x: f32, y: f32| place.origin + point(cote * x, cote * y);
            trace.move_to(vers(0.24, 0.1));
            trace.line_to(vers(0.95, 0.5));
            trace.line_to(vers(0.24, 0.9));
            trace.close();
            if let Ok(trace) = trace.build() {
                window.paint_path(trace, encre);
            }
        },
    )
    .size(cote)
}

fn rien_de_nouveau(couleurs: &Colors) -> Div {
    let vert = couleurs.hue(Status::Success);
    div()
        .w_full()
        .p(px(26.))
        .flex()
        .items_center()
        .gap(px(18.))
        .rounded(radius::DIALOG)
        .border_1()
        .border_color(couleurs.hairline())
        .bg(couleurs.raised)
        .child(
            div()
                .flex_none()
                .size(px(44.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(radius::PILL)
                .bg(vert.tint)
                .child(ui::icon(IconName::Check, px(20.), vert.solid)),
        )
        .child(
            div()
                .child(
                    div()
                        .text_size(text::TITLE.0)
                        .line_height(text::TITLE.1)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Nothing new"),
                )
                .child(
                    div()
                        .text_color(couleurs.text_secondary)
                        .child("The next deliverable will show up here on its own."),
                ),
        )
}

/// Un fil, d'une feuille à son nombre : il part de sa pointe droite, à `de`, et arrive à `vers`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fil {
    de: f32,
    vers: f32,
}

/// La place de chaque feuille, en hauteur : son centre, compté depuis le haut du dessin.
#[derive(Debug, PartialEq)]
struct Pile {
    /// De la plus récente, sur le dessus, à la plus ancienne.
    nouveaux: Vec<f32>,
    /// De la plus basse à la plus haute.
    notes: Vec<f32>,
    hauteur: f32,
    fil_des_questions: Option<Fil>,
    fil_des_notes: Option<Fil>,
}

impl Pile {
    /// Une feuille est un carré vu de côté : la moitié de sa largeur, et de sa hauteur à l'écran.
    const FEUILLE: (f32, f32) = (52., 19.);
    /// Le milieu des feuilles. À gauche, il reste la place d'en sortir une.
    const MILIEU: f32 = 72.;
    /// Où commencent les nombres, et la largeur de tout le dessin.
    const MOTS: f32 = 158.;
    const LARGEUR: f32 = 298.;
    /// La hauteur que prennent les nouveaux, d'une feuille à l'autre.
    const ETAGES: f32 = 46.;
    /// Au plus, ce qui sépare deux feuilles.
    const ECART: f32 = 10.;
    const ENTRE_LES_PAQUETS: f32 = 17.;
    /// Deux nombres ne se touchent pas.
    const ENTRE_LES_MOTS: f32 = 32.;
    /// Au-delà, les feuilles ne se distinguent plus.
    const FEUILLES: usize = 16;

    fn de(nouveaux: usize, notes: usize) -> Self {
        let (nouveaux, notes) = (nouveaux.min(Self::FEUILLES), notes.min(3));
        let haut = Self::FEUILLE.1 + 3.;
        let pas = (Self::ETAGES / nouveaux.saturating_sub(1).max(1) as f32).min(Self::ECART);
        let places: Vec<f32> = (0..nouveaux).map(|rang| haut + pas * rang as f32).collect();
        let suite = places
            .last()
            .map_or(haut, |bas| bas + Self::ENTRE_LES_PAQUETS);
        let des_notes: Vec<f32> = (0..notes)
            .rev()
            .map(|rang| suite + 5. * rang as f32)
            .collect();
        let bas = des_notes.first().or(places.last()).copied().unwrap_or(haut);
        let milieu = |places: &[f32]| Some((places.first()? + places.last()?) / 2.);
        let (questions, notes) = (milieu(&places), milieu(&des_notes));
        let vers_les_notes = match (questions, notes) {
            (Some(questions), Some(notes)) => Some(notes.max(questions + Self::ENTRE_LES_MOTS)),
            _ => notes,
        };
        let fin = vers_les_notes.map_or(0., |mots| mots + 14.);
        Self {
            hauteur: (bas + haut).max(fin),
            fil_des_questions: questions.map(|de| Fil { de, vers: de }),
            fil_des_notes: notes.zip(vers_les_notes).map(|(de, vers)| Fil { de, vers }),
            nouveaux: places,
            notes: des_notes,
        }
    }
}

/// Ce qu'on devine sur la feuille du dessus de chaque paquet.
#[derive(Clone, Copy, PartialEq)]
enum Dessin {
    /// Une image et deux lignes : un livrable.
    Page,
    /// Des lignes à la main.
    Note,
}

struct Feuille {
    y: f32,
    couleur: Hsla,
    /// À quel point elle sort de la pile, de 0 à 1.
    sortie: f32,
    dessin: Option<Dessin>,
}

fn dessiner_la_pile(
    place: Bounds<Pixels>,
    feuilles: &[Feuille],
    fils: &[Option<Fil>],
    trait_: Hsla,
    window: &mut Window,
) {
    let ici = |x: f32, y: f32| point(place.origin.x + px(x), place.origin.y + px(y));
    let (a, b) = Pile::FEUILLE;
    let mut tracer = |trace: PathBuilder, couleur: Hsla| {
        if let Ok(chemin) = trace.build() {
            window.paint_path(chemin, couleur);
        }
    };
    for feuille in feuilles {
        // Elle glisse vers l'avant, dans son propre plan.
        let (dx, dy) = (-0.32 * a * feuille.sortie, 0.32 * b * feuille.sortie);
        let sur = |u: f32, v: f32| {
            ici(
                Pile::MILIEU + dx + (u - v) * a,
                feuille.y + dy + (u + v - 1.) * b,
            )
        };
        // Un carré aux coins ronds, de `u` et `v` à leurs opposés.
        let carre = |trace: &mut PathBuilder, [u, v, u2, v2]: [f32; 4], r: f32| {
            trace.move_to(sur(u + r, v));
            trace.line_to(sur(u2 - r, v));
            trace.curve_to(sur(u2, v + r), sur(u2, v));
            trace.line_to(sur(u2, v2 - r));
            trace.curve_to(sur(u2 - r, v2), sur(u2, v2));
            trace.line_to(sur(u + r, v2));
            trace.curve_to(sur(u, v2 - r), sur(u, v2));
            trace.line_to(sur(u, v + r));
            trace.curve_to(sur(u + r, v), sur(u, v));
            trace.close();
        };
        let entiere = [0., 0., 1., 1.];
        let mut fond = PathBuilder::fill();
        carre(&mut fond, entiere, 0.09);
        tracer(fond, feuille.couleur.opacity(0.17 + 0.3 * feuille.sortie));
        let mut bord = PathBuilder::stroke(px(1.));
        carre(&mut bord, entiere, 0.09);
        tracer(bord, feuille.couleur.opacity(0.85));
        // Les lignes suivent un bord de la feuille : `v` avance d'une ligne à l'autre.
        let lignes: &[(f32, f32, f32)] = match feuille.dessin {
            Some(Dessin::Page) => {
                let mut image = PathBuilder::fill();
                carre(&mut image, [0.14, 0.14, 0.86, 0.54], 0.04);
                tracer(image, feuille.couleur.opacity(0.5));
                &[(0.14, 0.86, 0.68), (0.14, 0.62, 0.82)]
            }
            Some(Dessin::Note) => &[(0.16, 0.8, 0.3), (0.16, 0.84, 0.5), (0.16, 0.56, 0.7)],
            None => &[],
        };
        for (debut, fin, v) in lignes {
            let mut ligne = PathBuilder::stroke(px(1.));
            ligne.move_to(sur(*debut, *v));
            ligne.line_to(sur(*fin, *v));
            tracer(ligne, feuille.couleur.opacity(0.9));
        }
    }
    for fil in fils.iter().flatten() {
        let depart = Pile::MILIEU + a + 5.;
        let mut trace = PathBuilder::stroke(px(1.));
        trace.move_to(ici(depart, fil.de));
        // Il descend en biais quand le nombre est plus bas que ses feuilles.
        let coude = depart + (fil.vers - fil.de).abs().min(14.);
        trace.line_to(ici(coude, fil.vers));
        trace.line_to(ici(Pile::MOTS - 10., fil.vers));
        tracer(trace, trait_);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_livrable_ouvert_reste_en_grand_jusqu_a_ce_que_d_autres_prennent_sa_place() {
        use Etape::{Garde, Nouveau, Parti};
        // Ouvert, il garde la première place ; retiré, il s'en va, et rien d'ancien ne prend la sienne.
        assert_eq!(en_grand([Garde, Nouveau]), [true, true]);
        assert_eq!(en_grand([Parti, Garde, Parti]), [false, true, false]);
        // Il part quand assez de plus récents sont arrivés. Rien de nouveau ne se perd.
        let mut etapes = vec![Nouveau; PLACES - 1];
        etapes.push(Garde);
        assert!(en_grand(etapes.clone()).iter().all(|montre| *montre));
        etapes.insert(0, Nouveau);
        etapes.push(Nouveau);
        let montres = en_grand(etapes);
        assert!(!montres[PLACES] && montres[PLACES + 1]);
    }

    #[test]
    fn la_pile_tient_dans_son_dessin() {
        for nouveaux in 0..40 {
            for notes in 0..12 {
                let pile = Pile::de(nouveaux, notes);
                assert_eq!(pile.nouveaux.is_empty(), nouveaux == 0);
                assert_eq!(pile.fil_des_notes.is_some(), notes > 0);
                for y in pile.nouveaux.iter().chain(&pile.notes) {
                    assert!(*y >= Pile::FEUILLE.1 && *y + Pile::FEUILLE.1 < pile.hauteur);
                }
                // La plus récente est au-dessus de tout, et les notes sont sous les livrables.
                assert!(pile.nouveaux.is_sorted());
                if let (Some(bas), Some(note)) = (pile.nouveaux.last(), pile.notes.last()) {
                    assert!(note > bas);
                }
                if let (Some(un), Some(autre)) = (pile.fil_des_questions, pile.fil_des_notes) {
                    assert!(autre.vers - un.vers >= Pile::ENTRE_LES_MOTS);
                    assert!(autre.vers + 14. <= pile.hauteur);
                }
                assert!(pile.hauteur <= 130., "{}", pile.hauteur);
            }
        }
    }

    #[test]
    fn une_note_se_dit_en_quelques_mots() {
        let mut note = Retour::nouveau("d", "Lieux", Genre::Page);
        assert_eq!(en_bref(&note), "A note");
        note.photos = vec!["a.png".into(), "b.png".into()];
        assert_eq!(en_bref(&note), "2 photos");
        note.texte = "\n  **Trop** sombre\nEt puis".into();
        assert_eq!(en_bref(&note), "“Trop sombre”");
        note.texte = "mot ".repeat(40);
        let bref = en_bref(&note);
        assert!(bref.ends_with("mot…”") && bref.chars().count() <= NOTE_COURTE + 4);
    }
}
