//! Les dossiers de la liste : les montrer, y ranger un sujet, leur donner un nom.
//!
//! Tout reste dans la colonne de gauche, menus et champ compris : un niveau ou une page passe devant tout
//! ce que Calque dessine ailleurs.

use super::Fenetre;
use crate::bibliotheque::{Bibliotheque, Etat, Sujet};
use crate::rayons::{ARCHIVES, RayonMontre, Rayons, cle_du_rayon, est_les_archives, nom_valable};
use crate::reglages;
use crate::signes::{self, Signe, Teinte};
use crate::sortes::Sorte;
use crate::temps;
use gpui_kit::component::input::InputEvent;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AppContext as _, Bounds, ClickEvent, Context, Div, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Point, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, point, px, size,
};
use jiff::Timestamp;
use std::sync::Arc;
use ui::list_row::{RowMetrics, RowType};
use ui::menu::Action;
use ui::motion;
use ui::theme::Colors;
use ui::tokens::{dot, glyph, radius, row, space, text};
use ui::{
    ActiveTheme as _, ControlSize, DisclosureMark, Elevate as _, Elevation, FieldSize, IconButton,
    IconName, ListRow, Menu, MenuItem, Placement, Side, Status, TextField,
};

/// La tuile derrière l'icône d'un dossier.
const TUILE: Pixels = px(22.);
/// Le bord gauche et la largeur des menus : ils ne dépassent pas de la colonne.
const MENU: (Pixels, Pixels) = (px(8.), px(262.));
/// Au-delà, un nom élargirait le menu.
const NOM_DANS_UN_MENU: usize = 30;

/// Un sujet qu'on tient sous la souris.
pub(super) struct SujetTenu {
    pub cle: String,
    pub nom: SharedString,
    pub sorte: Sorte,
}

/// L'étiquette qui suit la souris.
pub(super) struct Etiquette {
    nom: SharedString,
    sorte: Sorte,
    /// Où la ligne a été prise.
    prise: Point<Pixels>,
}

impl Render for Etiquette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let couleurs = cx.theme().colors;
        div()
            .pl(self.prise.x + px(12.))
            .pt(self.prise.y + px(8.))
            .font_family(ui::fonts::SANS)
            .text_size(text::BODY.0)
            .line_height(text::BODY.1)
            .text_color(couleurs.text)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .px(space::MD)
                    .py(space::XS)
                    .rounded(radius::TRACK)
                    .elevated(Elevation::Popover, &couleurs)
                    .child(self.sorte.signe(SIGNE, &couleurs))
                    .child(self.nom.clone()),
            )
    }
}

/// Le nom qu'on est en train d'écrire.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Nommage {
    /// Un nouveau dossier, et le sujet qui l'attend.
    Nouveau(Option<String>),
    /// Un dossier qui change de nom.
    Renomme(String),
}

/// La ligne qu'un menu change.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Vise {
    Sujet(String),
    Rayon(String),
}

/// Le menu ouvert, et ce qui l'a ouvert : la ligne, ou son bouton « … ». Le clavier vient de là, et y retourne.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct MenuDeLigne {
    vise: Vise,
    par: SharedString,
}

/// L'icône d'un dossier, sur sa tuile.
pub(super) fn tuile(signe: Signe, couleurs: &Colors) -> Div {
    tuile_de(TUILE, signe, couleurs)
}

/// La même, à une autre taille.
pub(super) fn tuile_de(cote: Pixels, signe: Signe, couleurs: &Colors) -> Div {
    div()
        .flex_none()
        .size(cote)
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::CONTROL)
        .bg(signe.teinte.voile())
        .child(ui::icon(
            signe.icone,
            (cote * 0.6).round(),
            signe.teinte.encre(couleurs),
        ))
}

/// La flèche d'un dossier, et ce qui la sépare de sa tuile.
const FLECHE: (Pixels, Pixels) = (px(14.), space::MD);
/// Avant la flèche.
const MARGE: Pixels = px(5.);
/// Où commence la ligne d'un sujet, dans son dossier.
const DEDANS: Pixels = px(46.);
/// Le côté du signe d'un sujet.
pub(super) const SIGNE: Pixels = px(15.);
/// Entre deux dossiers.
const ENTRE_DOSSIERS: Pixels = px(7.);
/// Le rond de ce qui est nouveau, et le vide que le trait laisse autour.
const ROND: (Pixels, Pixels) = (px(7.), px(3.));

/// Une ligne de dossier : un titre, avec sa flèche et sa tuile.
fn mesures() -> RowMetrics {
    let ordinaires = RowMetrics::of(ControlSize::Medium);
    RowMetrics {
        min_height: px(32.),
        padding_left: MARGE,
        padding_right: space::MD,
        gap: space::MD,
        kind: RowType {
            title: (text::LEAD.0, row::TITLE_LINE),
            ..ordinaires.kind
        },
        ..ordinaires
    }
}

/// Un sujet dans son dossier : une ligne basse, sans tuile, pour que le dossier reste ce qu'on voit
/// d'abord.
pub(super) fn mesures_d_un_sujet() -> RowMetrics {
    RowMetrics {
        min_height: px(28.),
        padding_left: space::MD,
        padding_right: space::MD,
        ..RowMetrics::of(ControlSize::Medium)
    }
}

/// Le signe de la sorte, devant le nom. Il s'éclaire avec lui : sous la souris, et quand c'est nouveau.
pub(super) fn signe_de_la_ligne(
    sorte: Sorte,
    ligne: &SharedString,
    nouveau: bool,
    couleurs: &Colors,
) -> AnyElement {
    let vif = match sorte {
        Sorte::Jeu => sorte.encre(couleurs),
        _ => couleurs.text_secondary,
    };
    let encre = if nouveau { vif } else { sorte.encre(couleurs) };
    (sorte.trace(SIGNE, encre))
        .group_hover(ligne.clone(), move |style| style.text_color(vif))
        .into_any_element()
}

/// Le bord gauche d'un sujet rangé : un trait gris qui descend sous la tuile de son dossier, et un rond
/// sur ce trait s'il est nouveau. Les deux se placent au pixel de l'écran, l'un d'après l'autre : le rond
/// est toujours au milieu du trait.
fn attache(nouveau: bool) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |place, (), window, cx| {
            let couleurs = cx.theme().colors;
            let echelle = window.scale_factor();
            let pixels = |cote: Pixels| (cote.as_f32() * echelle).round();
            let Attache { trait_, rond } = Attache::a(echelle);
            let milieu = pixels(place.origin.x + MARGE + FLECHE.0 + FLECHE.1 + TUILE / 2.);
            // Le vide entre deux lignes appartient à celle du haut : le trait ne s'y coupe pas.
            let (haut, bas) = (pixels(place.top()), pixels(place.bottom() + space::ROW_GAP));
            let gauche = milieu - (trait_ / 2.).floor();
            let mut poser = |x: f32, y: f32, large: f32, haut: f32, arrondi: f32, couleur| {
                let coin = point(px(x / echelle), px(y / echelle));
                let taille = size(px(large / echelle), px(haut / echelle));
                let quad = gpui_kit::fill(Bounds::new(coin, taille), couleur);
                window.paint_quad(quad.corner_radii(px(arrondi / echelle)));
            };
            let gris = couleurs.hairline();
            if !nouveau {
                poser(gauche, haut, trait_, bas - haut, 0., gris);
                return;
            }
            let dessus = ((pixels(place.top()) + pixels(place.bottom()) - rond) / 2.).floor();
            let vide = pixels(ROND.1);
            poser(gauche, haut, trait_, dessus - vide - haut, 0., gris);
            poser(
                gauche - (rond - trait_) / 2.,
                dessus,
                rond,
                rond,
                rond / 2.,
                couleurs.hue(Status::Progress).solid,
            );
            let reprise = dessus + rond + vide;
            poser(gauche, reprise, trait_, bas - reprise, 0., gris);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .w(DEDANS)
    .h_full()
}

/// La largeur du trait et celle du rond, en pixels de l'écran.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Attache {
    trait_: f32,
    rond: f32,
}

impl Attache {
    /// Tous les deux pairs, ou tous les deux impairs : sinon, le rond dépasserait d'un côté.
    fn a(echelle: f32) -> Self {
        let trait_ = echelle.floor().max(1.);
        let rond = (ROND.0.as_f32() * echelle).round();
        let decale = (rond - trait_) % 2. != 0.;
        Self {
            trait_,
            rond: if decale { rond + 1. } else { rond },
        }
    }
}

/// Combien de nouveaux, au bout d'une ligne.
pub(super) fn pastille(combien: usize, couleurs: &Colors) -> Div {
    let bleu = couleurs.hue(Status::Progress);
    div()
        .flex_none()
        .min_w(px(20.))
        .px(space::SM)
        .rounded(radius::PILL)
        .bg(bleu.tint)
        .text_center()
        .text_size(text::LABEL.0)
        .line_height(text::LABEL.1)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(bleu.solid)
        .child(combien.to_string())
}

/// « Combat », ou « Combat, 2 nouveaux » : ce qu'entend quelqu'un qui ne voit pas la pastille.
pub(super) fn avec_ses_nouveaux(nom: &str, combien: usize) -> String {
    match combien {
        0 => nom.to_string(),
        1 => format!("{nom}, 1 new"),
        _ => format!("{nom}, {combien} new"),
    }
}

/// Combien il y en a, au bout d'une ligne.
pub(super) fn compte(combien: usize, couleurs: &Colors) -> Div {
    div()
        .text_size(text::SMALL.0)
        .line_height(text::SMALL.1)
        .text_color(couleurs.text_tertiary)
        .child(combien.to_string())
}

/// Les jeux d'abord, puis ce qui est nouveau, puis le reste ; du plus récent au plus ancien.
fn dans_l_ordre(fenetre: &Fenetre, sujets: &mut [&Sujet], cx: &Context<Fenetre>) {
    sujets.sort_by_key(|sujet| {
        let jeu = sujet.sorte() == Sorte::Jeu;
        (!jeu, !fenetre.est_nouveau(sujet, cx))
    });
}

/// Ce qui n'est rangé nulle part a aussi son titre, qui ne se plie pas.
fn tete_sans_dossier(nouveaux: usize, combien: usize, couleurs: &Colors) -> AnyElement {
    let signe = Signe {
        icone: IconName::Inbox,
        teinte: Teinte::Gris,
    };
    div()
        .flex_none()
        .h(px(32.))
        .pl(MARGE + FLECHE.0 + FLECHE.1)
        .pr(space::MD)
        .flex()
        .items_center()
        .gap(space::MD)
        .child(tuile(signe, couleurs))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(text::LEAD.0)
                .font_weight(FontWeight::SEMIBOLD)
                .child("No folder"),
        )
        .child(au_bout(nouveaux, combien, couleurs))
        .into_any_element()
}

/// Au bout d'un titre : ce qu'il y a de nouveau dedans, sinon combien il y en a.
fn au_bout(nouveaux: usize, combien: usize, couleurs: &Colors) -> Div {
    if nouveaux > 0 {
        pastille(nouveaux, couleurs)
    } else {
        compte(combien, couleurs)
    }
}

impl Fenetre {
    /// La liste, dès qu'elle a un dossier : ce qui n'est rangé nulle part, puis chaque dossier.
    pub(super) fn liste_rangee(
        &self,
        biblio: &Bibliotheque,
        rayons: &[RayonMontre],
        filtree: bool,
        maintenant: Timestamp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let couleurs = cx.theme().colors;
        let mut libres: Vec<&Sujet> = (biblio.sans_rayon())
            .filter(|sujet| self.liste_montre(biblio, sujet))
            .collect();
        dans_l_ordre(self, &mut libres, cx);
        let mut liste = Vec::new();
        if !libres.is_empty() {
            let nouveaux = self.combien_de_nouveaux(&libres, cx);
            let combien = libres.len();
            let lignes: Vec<AnyElement> = (libres.into_iter())
                .map(|sujet| self.sujet_range(sujet, maintenant, cx))
                .collect();
            liste.push(
                self.zone_de_depot("liste.sans-dossier", None, cx)
                    .pb(ENTRE_DOSSIERS)
                    .child(tete_sans_dossier(nouveaux, combien, &couleurs))
                    .children(lignes)
                    .into_any_element(),
            );
        }
        for rayon in rayons {
            liste.push(self.rayon(rayon, filtree, maintenant, window, cx));
        }
        // Le bas de la liste : y lâcher un sujet le sort de son dossier.
        liste.push(
            self.zone_de_depot("liste.fond", None, cx)
                .flex_1()
                .min_h(space::XXL)
                .into_any_element(),
        );
        liste
    }

    /// Un endroit où lâcher un sujet. `rayon` : le dossier qui le prend, ou aucun.
    fn zone_de_depot(
        &self,
        id: impl Into<SharedString>,
        rayon: Option<&str>,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<Div> {
        let couleurs = cx.theme().colors;
        let voile = rayon.map_or(couleurs.wash(couleurs.state.hover), |nom| {
            signes::du_nom(nom).teinte.voile()
        });
        let rayon = rayon.map(str::to_string);
        div()
            .id(id.into())
            .flex_none()
            .flex()
            .flex_col()
            .gap(space::ROW_GAP)
            .rounded(radius::CARD)
            .drag_over::<SujetTenu>(move |style, _, _, _| style.bg(voile))
            .on_drop(cx.listener(move |this, tenu: &SujetTenu, _, cx| {
                this.ranger_le_sujet(&tenu.cle, rayon.as_deref(), cx);
            }))
    }

    /// Un dossier : sa ligne, et ses sujets s'il est ouvert.
    fn rayon(
        &self,
        rayon: &RayonMontre,
        filtree: bool,
        maintenant: Timestamp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let cle = rayon.cle();
        // Une liste triée montre tout ce qu'elle a gardé : rien ne s'y plie.
        let ouvert = filtree || rayon_ouvert(&cle, cx);
        let pli = SharedString::from(format!("liste.dossier.{cle}.pli"));
        // En se repliant, il montre encore ses sujets le temps du mouvement.
        let contenu = motion::reveal::draws(pli.clone(), ouvert, window, cx).then(|| {
            let mut sujets = rayon.sujets.clone();
            dans_l_ordre(self, &mut sujets, cx);
            let lignes: Vec<AnyElement> = (sujets.into_iter())
                .map(|sujet| self.sujet_range(sujet, maintenant, cx))
                .collect();
            let vide = lignes.is_empty().then(|| {
                div()
                    .pl(DEDANS + space::MD)
                    .pr(space::MD)
                    .py(space::SM)
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(couleurs.text_tertiary)
                    .child("Empty for now. Drag a deliverable here.")
            });
            div()
                .flex()
                .flex_col()
                .gap(space::ROW_GAP)
                .pb(space::XS)
                .children(lignes)
                .children(vide)
                .into_any_element()
        });
        let contenu = motion::reveal(pli, ouvert, window, cx, |_, _| {
            contenu.unwrap_or_else(|| div().into_any_element())
        });
        let tete = match &self.nommage {
            Some(Nommage::Renomme(renomme)) if *renomme == cle => self.champ_du_nom(cx),
            _ => self.tete_du_rayon(rayon, &cle, ouvert, filtree, cx),
        };
        self.zone_de_depot(format!("liste.rayon.{cle}"), Some(rayon.nom), cx)
            .mb(ENTRE_DOSSIERS)
            .child(tete)
            .children(contenu)
            .into_any_element()
    }

    fn tete_du_rayon(
        &self,
        rayon: &RayonMontre,
        cle: &str,
        ouvert: bool,
        filtree: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let nouveaux = self.combien_de_nouveaux(&rayon.sujets, cx);
        let dedans = self.mode_d_emploi.is_none()
            && (rayon.sujets.iter()).any(|sujet| self.ouvert.as_ref() == Some(&sujet.cle));
        let id = SharedString::from(format!("liste.dossier.{cle}"));
        let tete = div()
            .flex()
            .items_center()
            .gap(FLECHE.1)
            .child(
                div()
                    .flex_none()
                    .w(FLECHE.0)
                    .flex()
                    .justify_center()
                    .children((!filtree).then(|| {
                        DisclosureMark::new("fleche", ouvert).color(couleurs.text_tertiary)
                    })),
            )
            .child(tuile(signes::du_nom(rayon.nom), &couleurs));
        let (vise, plie) = (Vise::Rayon(cle.to_string()), cle.to_string());
        let ligne = ListRow::new(id.clone(), rayon.nom.to_string())
            .announce(avec_ses_nouveaux(rayon.nom, nouveaux))
            .metrics(mesures())
            .leading(tete)
            .emphasized(true)
            .accessory(au_bout(nouveaux, rayon.sujets.len(), &couleurs));
        if filtree {
            return ligne.into_any_element();
        }
        let ligne = ligne
            .expanded(ouvert)
            .beside(dedans && !ouvert)
            .actions(self.bouton_du_menu(&id, rayon.nom, vise.clone(), cx))
            .on_click(cx.listener(move |_, _, _, cx| {
                basculer(&plie, cx);
                cx.notify();
            }));
        self.avec_menu(&id, vise, ligne, cx)
    }

    /// Un sujet sous le nom de son dossier, attaché au trait. Il se prend à la souris.
    fn sujet_range(
        &self,
        sujet: &Sujet,
        maintenant: Timestamp,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let nouveau = self.est_nouveau(sujet, cx);
        let joue = (self.jeu.as_ref()).is_some_and(|jeu| jeu.cible.sujet == sujet.cle);
        let marque = match self.groupe(sujet) {
            Etat::Note => Some((IconName::StickyNote, Status::Waiting)),
            Etat::Bon => Some((IconName::Check, Status::Success)),
            Etat::AVoir => None,
        };
        let age = temps::court(sujet.date(), maintenant);
        let bout = div()
            .flex()
            .items_center()
            .gap(space::MD)
            // Son niveau est ouvert, même quand on regarde autre chose.
            .when(joue, |bout| {
                bout.child(
                    div()
                        .flex_none()
                        .size(dot::MEDIUM)
                        .rounded(radius::PILL)
                        .bg(couleurs.hue(Status::Success).solid),
                )
            })
            .children(
                marque
                    .map(|(icone, statut)| ui::icon(icone, glyph::XS, couleurs.hue(statut).solid)),
            )
            .child(age.clone());
        let dernier = sujet.depots.first();
        let dit = dernier.map_or_else(String::new, |depot| {
            format!("{}, {}", depot.depot.titre, depot.depot.fil)
        });
        let sorte = sujet.sorte();
        let dit = format!("{}. {dit}", sorte.nom());
        let id = SharedString::from(format!("liste.sujet.{}", sujet.cle));
        let vise = Vise::Sujet(sujet.cle.clone());
        let cle = sujet.cle.clone();
        let ligne = ListRow::new(id.clone(), sujet.nom.clone())
            .metrics(mesures_d_un_sujet())
            .quiet(true)
            .leading(signe_de_la_ligne(sorte, &id, nouveau, &couleurs))
            .subtitle(dit)
            .one_line()
            .value(age)
            .accessory(bout)
            .actions(self.bouton_du_menu(&id, &sujet.nom, vise.clone(), cx))
            .unread(nouveau)
            .selected(self.est_choisi(sujet))
            .on_click(cx.listener(move |this, _, _, cx| this.ouvrir_sujet(&cle, cx)));
        let tenu = SujetTenu {
            cle: sujet.cle.clone(),
            nom: sujet.nom.clone().into(),
            sorte,
        };
        div()
            .id(SharedString::from(format!("{id}.prise")))
            .group(id.clone())
            .on_drag(tenu, |tenu, prise, _, cx| tenu.etiquette(prise, cx))
            .relative()
            .flex_none()
            .pl(DEDANS)
            .child(attache(nouveau))
            .child(self.avec_menu(&id, vise, ligne, cx))
            .into_any_element()
    }

    pub(super) fn combien_de_nouveaux(&self, sujets: &[&Sujet], cx: &Context<Self>) -> usize {
        (sujets.iter())
            .filter(|sujet| self.est_nouveau(sujet, cx))
            .count()
    }

    /// Le bouton « … » d'une ligne, sous la souris.
    pub(super) fn bouton_du_menu(
        &self,
        ligne: &str,
        nom: &str,
        vise: Vise,
        cx: &mut Context<Self>,
    ) -> IconButton {
        let id = SharedString::from(format!("{ligne}.menu"));
        IconButton::new(
            id.clone(),
            IconName::Ellipsis,
            match vise {
                Vise::Sujet(_) => format!("Organise “{nom}”"),
                Vise::Rayon(_) => format!("Change the folder “{nom}”"),
            },
        )
        .size(ControlSize::Small)
        .on_click(cx.listener(move |this, clic: &ClickEvent, _, cx| {
            this.ouvrir_le_menu(vise.clone(), id.clone(), clic.position().y, cx);
        }))
    }

    /// La ligne, avec son menu au clic droit.
    pub(super) fn avec_menu(
        &self,
        id: &SharedString,
        vise: Vise,
        ligne: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let par = id.clone();
        div()
            .id(SharedString::from(format!("{id}.zone")))
            .on_mouse_down(
                gpui_kit::MouseButton::Right,
                cx.listener(move |this, clic: &gpui_kit::MouseDownEvent, _, cx| {
                    this.ouvrir_le_menu(vise.clone(), par.clone(), clic.position.y, cx);
                }),
            )
            .child(ligne)
            .into_any_element()
    }

    fn ouvrir_le_menu(
        &mut self,
        vise: Vise,
        par: SharedString,
        hauteur: Pixels,
        cx: &mut Context<Self>,
    ) {
        self.ancre_du_menu.point(point(MENU.0, hauteur));
        self.menu_de_la_liste = Some(MenuDeLigne { vise, par });
        cx.notify();
    }

    /// Le menu de la liste. Toujours là : il se referme en douceur.
    pub(super) fn menu_de_la_liste(
        &self,
        biblio: &Bibliotheque,
        rayons: &[RayonMontre],
        cx: &mut Context<Self>,
    ) -> Menu {
        let ici = cx.weak_entity();
        let menu = Menu::new("liste.menu")
            .open(self.menu_de_la_liste.is_some())
            .anchor(&self.ancre_du_menu)
            .placement(Placement::new(Side::Bottom))
            .min_width(MENU.1)
            .on_close(move |_, _, cx| {
                let _ = ici.update(cx, |this, cx| {
                    this.menu_de_la_liste = None;
                    cx.notify();
                });
            });
        let Some(MenuDeLigne { vise, par }) = &self.menu_de_la_liste else {
            return menu;
        };
        let contenu = match vise {
            Vise::Sujet(cle) => (biblio.sujet(cle)).map(|sujet| {
                let ou = biblio.rayon_de(sujet).map(cle_du_rayon);
                let mut entrees = menu_d_un_sujet(cle, ou, rayons, cx);
                if let Some(vu) = self.vu_ou_pas(sujet, cx) {
                    entrees.insert(0, MenuItem::section("vu", None, vec![vu.into()]));
                }
                (sujet.nom.clone(), entrees)
            }),
            Vise::Rayon(cle) => (rayons.iter().find(|rayon| rayon.cle() == *cle))
                .map(|rayon| (rayon.nom.to_string(), menu_d_un_rayon(rayon, cx))),
        };
        match contenu {
            Some((nom, entrees)) => (menu.trigger(par.clone())).content("liste.menu", nom, entrees),
            None => menu,
        }
    }

    /// Retirer un sujet de l'accueil, ou l'y remettre. Rien pour ce qui est archivé.
    fn vu_ou_pas(&self, sujet: &Sujet, cx: &mut Context<Self>) -> Option<Action> {
        let (ici, cle) = (cx.weak_entity(), sujet.cle.clone());
        if self.est_sur_l_accueil(sujet, cx) {
            return Some(
                Action::new("vu", "Take off the home screen").on_select(move |_, cx| {
                    let _ = ici.update(cx, |this, cx| {
                        this.retirer_de_l_accueil(std::slice::from_ref(&cle), cx);
                    });
                }),
            );
        }
        (self.peut_revenir_sur_l_accueil(sujet, cx)).then(|| {
            Action::new("non-vu", "Put back on the home screen").on_select(move |_, cx| {
                let _ = ici.update(cx, |this, cx| this.remettre_sur_l_accueil(&cle, cx));
            })
        })
    }

    /// Demande un nom, pour un nouveau dossier ou pour un dossier à renommer.
    pub(super) fn nommer(&mut self, quoi: Nommage, window: &mut Window, cx: &mut Context<Self>) {
        let biblio = self.biblio.clone();
        let nom = match &quoi {
            Nommage::Nouveau(_) => String::new(),
            Nommage::Renomme(cle) => (biblio.rayons().iter())
                .find(|rayon| rayon.cle() == *cle)
                .map_or_else(String::new, |rayon| rayon.nom.to_string()),
        };
        self.nommage = Some(quoi);
        self.nom_refuse = None;
        self.nom_du_rayon.update(cx, |champ, cx| {
            champ.set_value(nom, window, cx);
            champ.focus(window, cx);
            champ.select_all(window, cx);
        });
        cx.notify();
    }

    /// Ce que dit le champ pendant qu'on y écrit.
    pub(super) fn suivre_le_nom(
        &mut self,
        evenement: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match evenement {
            InputEvent::Change => {
                self.nom_refuse = None;
                cx.notify();
            }
            // Cliquer ailleurs garde ce qui est écrit, si c'est un nom.
            InputEvent::Blur if self.nommage.is_some() => {
                let garde = self.valider_le_nom(cx);
                if !garde {
                    self.laisser_le_nom(window, cx);
                }
            }
            _ => {}
        }
    }

    /// Le champ, à la place de la ligne du dossier. Son icône change pendant qu'on écrit.
    pub(super) fn champ_du_nom(&self, cx: &mut Context<Self>) -> AnyElement {
        let couleurs = cx.theme().colors;
        let nom = self.nom_du_rayon.read(cx).value();
        let signe = if nom.trim().is_empty() {
            Signe {
                icone: IconName::Folder,
                teinte: Teinte::Gris,
            }
        } else {
            signes::du_nom(&nom)
        };
        let mesures = mesures();
        let (ici, la) = (cx.weak_entity(), cx.weak_entity());
        div()
            .flex_none()
            .flex()
            .items_start()
            .gap(mesures.gap)
            .pl(MARGE + FLECHE.0 + FLECHE.1)
            .pr(space::XS)
            .py(px(3.))
            .child(div().pt(px(3.)).child(tuile(signe, &couleurs)))
            .child(
                div().flex_1().min_w_0().child(
                    TextField::new("liste.nom-du-dossier", "Folder name", &self.nom_du_rayon)
                        .size(FieldSize::Compact)
                        .placeholder("Folder name")
                        .error(self.nom_refuse.clone())
                        .on_submit(move |_, window, cx| {
                            let _ = ici.update(cx, |this, cx| {
                                if this.valider_le_nom(cx) {
                                    window.focus(&this.focus, cx);
                                }
                            });
                        })
                        .on_cancel(move |window, cx| {
                            let _ = la.update(cx, |this, cx| this.laisser_le_nom(window, cx));
                        }),
                ),
            )
            .into_any_element()
    }

    fn laisser_le_nom(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.nommage = None;
        self.nom_refuse = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Prend le nom écrit. Faux s'il ne va pas : le champ dit pourquoi, et reste ouvert.
    fn valider_le_nom(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(quoi) = self.nommage.clone() else {
            return true;
        };
        let nom = match nom_valable(&self.nom_du_rayon.read(cx).value()) {
            Ok(nom) => nom,
            Err(erreur) => return self.refuser_le_nom(erreur, cx),
        };
        let biblio = self.biblio.clone();
        let cle = cle_du_rayon(&nom);
        let montre = |cherche: &str| {
            let rayons = biblio.rayons();
            let rayon = rayons.iter().find(|rayon| rayon.cle() == cherche)?;
            Some(rayon.sujets.clone())
        };
        let pris = montre(&cle).is_some();
        match quoi {
            // Il existe déjà : le sujet qu'on voulait ranger y va, et rien ne se perd.
            Nommage::Nouveau(Some(sujet)) => {
                self.ranger_le_sujet(&sujet, Some(&nom), cx);
                plier(&cle, true, cx);
            }
            Nommage::Nouveau(None) if !pris => {
                self.changer_les_rayons(|rayons| rayons.creer(&nom), cx);
                plier(&cle, true, cx);
            }
            Nommage::Renomme(ancien) if !pris || ancien == cle => {
                let sujets = montre(&ancien).unwrap_or_default();
                self.changer_les_rayons(|rayons| rayons.renommer(&ancien, &nom, &sujets), cx);
                let ouvert = rayon_ouvert(&ancien, cx);
                plier(&cle, ouvert, cx);
            }
            Nommage::Nouveau(None) | Nommage::Renomme(_) => {
                return self.refuser_le_nom(format!("“{nom}” already exists."), cx);
            }
        }
        self.nommage = None;
        self.nom_refuse = None;
        cx.notify();
        true
    }

    fn refuser_le_nom(&mut self, erreur: String, cx: &mut Context<Self>) -> bool {
        self.nom_refuse = Some(erreur.into());
        cx.notify();
        false
    }

    /// Met un sujet dans un dossier, ou dans aucun.
    pub(super) fn ranger_le_sujet(
        &mut self,
        cle: &str,
        rayon: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let biblio = self.biblio.clone();
        let Some(sujet) = biblio.sujet(cle) else {
            return;
        };
        if biblio.rayon_de(sujet).map(cle_du_rayon) == rayon.map(cle_du_rayon) {
            return;
        }
        self.changer_les_rayons(
            |rayons| rayons.ranger(&[sujet], rayon.unwrap_or_default()),
            cx,
        );
    }

    /// Change le classement, ici et dans son fichier.
    fn changer_les_rayons(&mut self, changement: impl FnOnce(&mut Rayons), cx: &mut Context<Self>) {
        match Rayons::changer(&self.racine, changement) {
            Ok(rayons) => {
                Arc::make_mut(&mut self.biblio).rayons = rayons;
                // Une lecture commencée avant ne le défait pas.
                self.ecritures += 1;
                self.rangement_rate = None;
            }
            Err(erreur) => {
                log::error!("the list could not be organised: {erreur}");
                self.rangement_rate = Some(format!("It was not moved. {erreur}").into());
            }
        }
        cx.notify();
    }

    /// Ouvre le dossier d'un sujet, pour qu'il se voie dans la liste.
    pub(super) fn deplier_le_rayon_de(&self, cle: &str, cx: &mut Context<Self>) {
        let rayon = (self.biblio.sujet(cle))
            .and_then(|sujet| self.biblio.rayon_de(sujet))
            .map(cle_du_rayon);
        if let Some(rayon) = rayon {
            plier(&rayon, true, cx);
        }
    }

    /// Son dernier dépôt n'a pas encore été ouvert. Ce qui est archivé n'attend plus personne.
    pub(super) fn est_nouveau(&self, sujet: &Sujet, cx: &Context<Self>) -> bool {
        let Some(dernier) = sujet.depots.first() else {
            return false;
        };
        !self.est_archive(sujet) && !reglages::lus(cx).a_vu(&sujet.cle, &dernier.cle, dernier.date)
    }

    pub(super) fn est_archive(&self, sujet: &Sujet) -> bool {
        (self.biblio.rayon_de(sujet)).is_some_and(est_les_archives)
    }

    /// Il n'est plus sur l'accueil, et peut y revenir.
    pub(super) fn peut_revenir_sur_l_accueil(&self, sujet: &Sujet, cx: &Context<Self>) -> bool {
        !sujet.depots.is_empty() && !self.est_archive(sujet) && !self.est_sur_l_accueil(sujet, cx)
    }

    /// Le dossier du sujet ouvert s'ouvre avec lui, sauf si on l'a replié à la main.
    pub(super) fn montrer_dans_la_liste(&self, sujet: &Sujet, cx: &mut Context<Self>) {
        if let Some(rayon) = self.biblio.rayon_de(sujet).map(cle_du_rayon)
            && !reglages::lus(cx).rayons.contains_key(&rayon)
        {
            plier(&rayon, true, cx);
        }
    }

    /// Retient que le dernier dépôt du sujet ouvert a été vu. S'il était nouveau, il garde sa place sur
    /// l'accueil : l'ouvrir ne l'en retire pas.
    pub(super) fn retenir_ce_qu_on_voit(&self, sujet: &Sujet, cx: &mut Context<Self>) {
        let Some(dernier) = sujet.depots.first() else {
            return;
        };
        if self.versions.contains_key(&sujet.cle)
            || reglages::lus(cx).vus.get(&sujet.cle) == Some(&dernier.cle)
        {
            return;
        }
        let nouveau = self.est_nouveau(sujet, cx);
        reglages::changer(cx, |reglages| {
            reglages.marquer_vu(&sujet.cle, &dernier.cle);
            if nouveau {
                reglages.garder(&sujet.cle, &dernier.cle);
            }
        });
    }
}

/// Un dossier reste replié tant qu'on ne l'a pas ouvert : la liste tient alors en quelques lignes.
fn rayon_ouvert(cle: &str, cx: &gpui_kit::App) -> bool {
    (reglages::lus(cx).rayons.get(cle)).is_some_and(|ouvert| *ouvert)
}

fn plier(cle: &str, ouvert: bool, cx: &mut gpui_kit::App) {
    if rayon_ouvert(cle, cx) != ouvert {
        reglages::changer(cx, |reglages| {
            reglages.rayons.insert(cle.to_string(), ouvert);
        });
    }
}

fn basculer(cle: &str, cx: &mut gpui_kit::App) {
    let ouvert = rayon_ouvert(cle, cx);
    plier(cle, !ouvert, cx);
}

/// Où ranger un sujet. `ou` : le dossier où il est.
fn menu_d_un_sujet(
    cle: &str,
    ou: Option<String>,
    rayons: &[RayonMontre],
    cx: &mut Context<Fenetre>,
) -> Vec<MenuItem> {
    let ici = cx.weak_entity();
    let vers = |id: String, titre: String, rayon: Option<String>| {
        let (ici, sujet) = (ici.clone(), cle.to_string());
        Action::new(id, titre).on_select(move |_, cx| {
            let _ = ici.update(cx, |this, cx| {
                this.ranger_le_sujet(&sujet, rayon.as_deref(), cx);
            });
        })
    };
    let mut dossiers: Vec<MenuItem> = (rayons.iter())
        .filter(|rayon| !est_les_archives(rayon.nom))
        .map(|rayon| {
            let ici = ou.as_deref() == Some(rayon.cle().as_str());
            vers(rayon.cle(), court(rayon.nom), Some(rayon.nom.to_string()))
                .checked(ici)
                .into()
        })
        .collect();
    let (ici, sujet) = (cx.weak_entity(), cle.to_string());
    dossiers.push(
        Action::new("nouveau", "New folder…")
            .on_select(move |window, cx| {
                let _ = ici.update(cx, |this, cx| {
                    this.nommer(Nommage::Nouveau(Some(sujet.clone())), window, cx);
                });
            })
            .into(),
    );
    let mut autres: Vec<MenuItem> = Vec::new();
    if ou.is_some() {
        autres.push(vers("aucun".into(), "No folder".into(), None).into());
    }
    if !ou.as_deref().is_some_and(est_les_archives) {
        let archiver = vers("archives".into(), "Archive".into(), Some(ARCHIVES.into()));
        autres.push(archiver.into());
    }
    vec![
        MenuItem::section("dossiers", Some("Move to".into()), dossiers),
        MenuItem::section("autres", None, autres),
    ]
}

fn menu_d_un_rayon(rayon: &RayonMontre, cx: &mut Context<Fenetre>) -> Vec<MenuItem> {
    let (ici, la) = (cx.weak_entity(), cx.weak_entity());
    let (cle, nom) = (rayon.cle(), rayon.nom.to_string());
    let sujets = Vec::from_iter(rayon.sujets.iter().map(|sujet| sujet.cle.clone()));
    vec![
        Action::new("renommer", "Rename")
            .on_select(move |window, cx| {
                let _ = ici.update(cx, |this, cx| {
                    this.nommer(Nommage::Renomme(cle.clone()), window, cx);
                });
            })
            .into(),
        Action::new("supprimer", "Delete the folder")
            .subtitle("Its deliverables stay in the list.")
            .on_select(move |_, cx| {
                let _ = la.update(cx, |this, cx| {
                    let biblio = this.biblio.clone();
                    let sujets = Vec::from_iter(sujets.iter().filter_map(|cle| biblio.sujet(cle)));
                    this.changer_les_rayons(|rayons| rayons.enlever(&nom, &sujets), cx);
                });
            })
            .into(),
    ]
}

fn court(nom: &str) -> String {
    if nom.chars().count() <= NOM_DANS_UN_MENU {
        return nom.to_string();
    }
    let debut: String = nom.chars().take(NOM_DANS_UN_MENU - 1).collect();
    format!("{}…", debut.trim_end())
}

impl SujetTenu {
    /// L'étiquette de ce sujet, une fois la ligne prise en `prise`.
    pub(super) fn etiquette(
        &self,
        prise: Point<Pixels>,
        cx: &mut gpui_kit::App,
    ) -> gpui_kit::Entity<Etiquette> {
        cx.new(|_| Etiquette {
            nom: self.nom.clone(),
            sorte: self.sorte,
            prise,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_rond_est_au_milieu_du_trait_a_toutes_les_echelles() {
        for echelle in [1., 1.1, 1.25, 1.5, 1.75, 2., 2.25, 2.5, 3.] {
            let Attache { trait_, rond } = Attache::a(echelle);
            let depasse = (rond - trait_) / 2.;
            assert_eq!(
                depasse,
                depasse.floor(),
                "à {echelle}, autant de chaque côté"
            );
            assert!(trait_ >= 1. && rond > trait_ * 2.);
        }
    }
}
