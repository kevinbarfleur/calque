//! Les dossiers de la liste : les montrer, y ranger un sujet, leur donner un nom.
//!
//! Tout reste dans la colonne de gauche, menus et champ compris : un niveau ou une page passe devant tout
//! ce que Calque dessine ailleurs.

use super::Fenetre;
use crate::bibliotheque::{Bibliotheque, Etat, Sujet};
use crate::rayons::{ARCHIVES, RayonMontre, Rayons, cle_du_rayon, est_les_archives, nom_valable};
use crate::reglages;
use crate::signes::{self, Signe, Teinte};
use gpui_kit::component::input::InputEvent;
use gpui_kit::{
    AnyElement, AppContext as _, ClickEvent, Context, Div, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Point, Render, SharedString, Styled as _, Window, div, point, px,
};
use jiff::Timestamp;
use std::sync::Arc;
use ui::list_row::RowMetrics;
use ui::menu::Action;
use ui::motion;
use ui::theme::Colors;
use ui::tokens::{dot, glyph, radius, space, text};
use ui::{
    ActiveTheme as _, ControlSize, DisclosureMark, Elevate as _, Elevation, FieldSize, Glyph,
    IconButton, IconName, ListRow, Menu, MenuItem, Placement, SectionLabel, Side, Status,
    TextField,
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
    pub icone: IconName,
}

/// L'étiquette qui suit la souris.
pub(super) struct Etiquette {
    nom: SharedString,
    icone: IconName,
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
                    .child(Glyph::ROW.icon(self.icone, couleurs.text_secondary))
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
    div()
        .flex_none()
        .size(TUILE)
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::CONTROL)
        .bg(signe.teinte.voile())
        .child(Glyph::ROW.icon(signe.icone, signe.teinte.encre(couleurs)))
}

/// Une ligne de dossier : son icône est centrée sur celles des sujets, et son nom commence où commencent
/// les leurs.
fn mesures() -> RowMetrics {
    let ordinaires = RowMetrics::of(ControlSize::Medium);
    let marge = ordinaires.padding_left - (TUILE - glyph::LG) / 2.;
    RowMetrics {
        min_height: px(34.),
        padding_left: marge,
        padding_right: space::MD,
        gap: ordinaires.padding_left + glyph::LG + ordinaires.gap - marge - TUILE,
        ..ordinaires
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

/// Ce qui est à voir d'abord, puis le reste ; du plus récent au plus ancien.
fn ce_qui_presse_devant(fenetre: &Fenetre, sujets: &mut [&Sujet]) {
    sujets.sort_by_key(|sujet| fenetre.groupe(sujet) != Etat::AVoir);
}

impl Fenetre {
    /// La liste, dès qu'elle a un dossier : ce qui n'est rangé nulle part, puis chaque dossier.
    pub(super) fn liste_rangee(
        &self,
        biblio: &Bibliotheque,
        rayons: &[RayonMontre],
        maintenant: Timestamp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let couleurs = cx.theme().colors;
        let mut libres: Vec<&Sujet> = biblio.sans_rayon().collect();
        ce_qui_presse_devant(self, &mut libres);
        let mut liste = Vec::new();
        if !libres.is_empty() {
            let combien = libres.len();
            let lignes: Vec<AnyElement> = (libres.into_iter())
                .map(|sujet| self.ligne(sujet, true, maintenant, cx))
                .collect();
            liste.push(
                self.zone_de_depot("liste.sans-dossier", None, cx)
                    .pb(space::SM)
                    .child(
                        SectionLabel::new("liste.libres", "Sans dossier")
                            .trailing(compte(combien, &couleurs)),
                    )
                    .children(lignes)
                    .into_any_element(),
            );
        }
        for rayon in rayons {
            liste.push(self.rayon(rayon, maintenant, window, cx));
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
        maintenant: Timestamp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let cle = rayon.cle();
        let ouvert = rayon_ouvert(&cle, cx);
        let pli = SharedString::from(format!("liste.dossier.{cle}.pli"));
        // En se repliant, il montre encore ses sujets le temps du mouvement.
        let contenu = motion::reveal::draws(pli.clone(), ouvert, window, cx).then(|| {
            let mut sujets = rayon.sujets.clone();
            ce_qui_presse_devant(self, &mut sujets);
            let lignes: Vec<AnyElement> = (sujets.into_iter())
                .map(|sujet| self.ligne(sujet, true, maintenant, cx))
                .collect();
            let vide = lignes.is_empty().then(|| {
                div()
                    .pl(px(34.))
                    .pr(space::MD)
                    .py(space::SM)
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(couleurs.text_tertiary)
                    .child("Vide pour l'instant. Glisse un livrable ici.")
            });
            div()
                .flex()
                .flex_col()
                .gap(space::ROW_GAP)
                .pb(space::SM)
                .children(lignes)
                .children(vide)
                .into_any_element()
        });
        let contenu = motion::reveal(pli, ouvert, window, cx, |_, _| {
            contenu.unwrap_or_else(|| div().into_any_element())
        });
        let tete = match &self.nommage {
            Some(Nommage::Renomme(renomme)) if *renomme == cle => self.champ_du_nom(cx),
            _ => self.tete_du_rayon(rayon, &cle, ouvert, cx),
        };
        self.zone_de_depot(format!("liste.rayon.{cle}"), Some(rayon.nom), cx)
            .child(tete)
            .children(contenu)
            .into_any_element()
    }

    fn tete_du_rayon(
        &self,
        rayon: &RayonMontre,
        cle: &str,
        ouvert: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let nouveaux = (rayon.sujets.iter())
            .filter(|sujet| self.est_nouveau(sujet, cx))
            .count();
        let dedans = self.mode_d_emploi.is_none()
            && (rayon.sujets.iter()).any(|sujet| self.ouvert.as_ref() == Some(&sujet.cle));
        let id = SharedString::from(format!("liste.dossier.{cle}"));
        let chevron =
            |nom: &'static str| DisclosureMark::new(nom, ouvert).color(couleurs.text_tertiary);
        // Replié, il dit qu'il y a du nouveau à l'intérieur.
        let point = (nouveaux > 0 && !ouvert).then(|| {
            div()
                .flex_none()
                .size(dot::MEDIUM)
                .rounded(radius::PILL)
                .bg(couleurs.hue(Status::Progress).solid)
        });
        let annonce = match nouveaux {
            0 => rayon.nom.to_string(),
            1 => format!("{}, 1 nouveau", rayon.nom),
            _ => format!("{}, {nouveaux} nouveaux", rayon.nom),
        };
        let (vise, plie) = (Vise::Rayon(cle.to_string()), cle.to_string());
        let ligne = ListRow::new(id.clone(), rayon.nom.to_string())
            .announce(annonce)
            .metrics(mesures())
            .leading(tuile(signes::du_nom(rayon.nom), &couleurs))
            .emphasized(true)
            .expanded(ouvert)
            .beside(dedans && !ouvert)
            .accessory(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .children(point)
                    .child(compte(rayon.sujets.len(), &couleurs))
                    .child(chevron("chevron")),
            )
            .actions(
                div()
                    .flex()
                    .items_center()
                    .gap(space::XS)
                    .child(self.bouton_du_menu(&id, rayon.nom, vise.clone(), cx))
                    .child(chevron("chevron-survole")),
            )
            .on_click(cx.listener(move |_, _, _, cx| {
                basculer(&plie, cx);
                cx.notify();
            }));
        self.avec_menu(&id, vise, ligne, cx)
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
                Vise::Sujet(_) => format!("Ranger « {nom} »"),
                Vise::Rayon(_) => format!("Changer le dossier « {nom} »"),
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
                (sujet.nom.clone(), menu_d_un_sujet(cle, ou, rayons, cx))
            }),
            Vise::Rayon(cle) => (rayons.iter().find(|rayon| rayon.cle() == *cle))
                .map(|rayon| (rayon.nom.to_string(), menu_d_un_rayon(rayon, cx))),
        };
        match contenu {
            Some((nom, entrees)) => (menu.trigger(par.clone())).content("liste.menu", nom, entrees),
            None => menu,
        }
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
            .pl(mesures.padding_left)
            .pr(space::XS)
            .py(px(3.))
            .child(div().pt(px(3.)).child(tuile(signe, &couleurs)))
            .child(
                div().flex_1().min_w_0().child(
                    TextField::new("liste.nom-du-dossier", "Nom du dossier", &self.nom_du_rayon)
                        .size(FieldSize::Compact)
                        .placeholder("Nom du dossier")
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
                return self.refuser_le_nom(format!("« {nom} » existe déjà."), cx);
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
                log::error!("la liste n'a pas pu être rangée : {erreur}");
                self.rangement_rate = Some(format!("Ce n'est pas rangé. {erreur}").into());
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
        if (self.biblio.rayon_de(sujet)).is_some_and(est_les_archives) {
            return false;
        }
        let reglages = reglages::lus(cx);
        match reglages.vus.get(&sujet.cle) {
            Some(vu) => *vu != dernier.cle,
            None => (reglages.vus_depuis).is_some_and(|depuis| dernier.date > depuis),
        }
    }

    /// Le dossier du sujet ouvert s'ouvre avec lui, sauf si on l'a replié à la main.
    pub(super) fn montrer_dans_la_liste(&self, sujet: &Sujet, cx: &mut Context<Self>) {
        if let Some(rayon) = self.biblio.rayon_de(sujet).map(cle_du_rayon)
            && !reglages::lus(cx).rayons.contains_key(&rayon)
        {
            plier(&rayon, true, cx);
        }
    }

    /// Retient que le dernier dépôt du sujet ouvert a été vu.
    pub(super) fn retenir_ce_qu_on_voit(&self, sujet: &Sujet, cx: &mut Context<Self>) {
        let Some(dernier) = sujet.depots.first() else {
            return;
        };
        if self.versions.contains_key(&sujet.cle)
            || reglages::lus(cx).vus.get(&sujet.cle) == Some(&dernier.cle)
        {
            return;
        }
        reglages::changer(cx, |reglages| {
            reglages.vus.insert(sujet.cle.clone(), dernier.cle.clone());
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
        Action::new("nouveau", "Nouveau dossier…")
            .on_select(move |window, cx| {
                let _ = ici.update(cx, |this, cx| {
                    this.nommer(Nommage::Nouveau(Some(sujet.clone())), window, cx);
                });
            })
            .into(),
    );
    let mut autres: Vec<MenuItem> = Vec::new();
    if ou.is_some() {
        autres.push(vers("aucun".into(), "Sans dossier".into(), None).into());
    }
    if !ou.as_deref().is_some_and(est_les_archives) {
        let archiver = vers("archives".into(), "Archiver".into(), Some(ARCHIVES.into()));
        autres.push(archiver.into());
    }
    vec![
        MenuItem::section("dossiers", Some("Ranger dans".into()), dossiers),
        MenuItem::section("autres", None, autres),
    ]
}

fn menu_d_un_rayon(rayon: &RayonMontre, cx: &mut Context<Fenetre>) -> Vec<MenuItem> {
    let (ici, la) = (cx.weak_entity(), cx.weak_entity());
    let (cle, nom) = (rayon.cle(), rayon.nom.to_string());
    let sujets = Vec::from_iter(rayon.sujets.iter().map(|sujet| sujet.cle.clone()));
    vec![
        Action::new("renommer", "Renommer")
            .on_select(move |window, cx| {
                let _ = ici.update(cx, |this, cx| {
                    this.nommer(Nommage::Renomme(cle.clone()), window, cx);
                });
            })
            .into(),
        Action::new("supprimer", "Supprimer le dossier")
            .subtitle("Ses livrables restent dans la liste.")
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
            icone: self.icone,
            prise,
        })
    }
}
