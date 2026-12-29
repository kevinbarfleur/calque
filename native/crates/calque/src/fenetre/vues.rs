//! Les autres vues : le niveau jouable, la fiche, le programme. Et ce que le centre dit quand il n'a
//! rien à montrer. Les pages, les films et la musique sont dans `pages`.

use super::mode_d_emploi::Chapitre;
use super::{Depliage, Fenetre, Montre};
use crate::bibliotheque::{Bibliotheque, VueMontree};
use crate::depot::{Element, Genre};
use crate::images::Lecture;
use crate::paquet;
use crate::systeme;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ObjectFit,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Window, canvas, div, img, px,
};
use live::{Keyboard, State};
use std::path::Path;
use std::sync::atomic::Ordering;
use ui::markdown::ChatMarkdown;
use ui::tokens::{radius, space, text};
use ui::{
    ActiveTheme as _, Button, ButtonVariant, ControlSize, Elevate as _, Elevation, Glyph, IconName,
    Pill, Status,
};

/// La plus grande largeur d'une fiche : au-delà, les lignes se lisent mal.
const LARGEUR_DE_LECTURE: f32 = 800.;

/// La plus grande hauteur des boutons d'une vue : quatre rangées, et le haut de la cinquième, qui dit
/// que la suite défile.
const HAUTEUR_DU_CHOIX: f32 = 148.;

impl Fenetre {
    /// La vue choisie du sujet ouvert.
    pub(super) fn vue(
        &mut self,
        montre: &Montre,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(vue) = montre.vue else {
            let problemes = montre
                .sujet
                .depots
                .first()
                .map(|depot| depot.problemes.join("\n"))
                .filter(|problemes| !problemes.is_empty())
                .map(SharedString::from);
            return self.dire("This delivery holds nothing to show.", problemes, cx);
        };
        if let Some((titre, detail)) = self.en_route(vue) {
            return self.dire(titre, Some(detail), cx);
        }
        if vue.genre.est_une_image() {
            return self.vue_planche(montre, vue, window, cx);
        }
        let element = &vue.elements[montre.rang];
        let contenu = match vue.genre {
            Genre::Jouer => self.vue_jouer(montre, vue, element, window, cx),
            Genre::Fiche => self.vue_fiche(vue, element, cx),
            Genre::Programme => self.vue_programme(vue, element, window, cx),
            _ => self.vue_page(vue, element, window, cx),
        };
        let choix = (vue.elements.len() > 1).then(|| self.choix(vue, montre.rang, cx));
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .children(choix)
            .child(contenu)
            .into_any_element()
    }

    /// Les éléments de la vue, quand il y en a plusieurs : un bouton chacun, avec son nom en entier.
    fn choix(&self, vue: VueMontree, rang: usize, cx: &mut Context<Self>) -> AnyElement {
        let couleurs = cx.theme().colors;
        let genre = vue.genre;
        div()
            .id("choix")
            .flex_none()
            .w_full()
            .max_h(px(HAUTEUR_DU_CHOIX))
            .flex()
            .flex_wrap()
            .gap(space::XS)
            .px(space::LG)
            .py(space::SM)
            .border_b_1()
            .border_color(couleurs.hairline())
            .overflow_y_scroll()
            .children((0..vue.elements.len()).map(|index| {
                Pill::new(format!("choix.{index}"), vue.nom_de_l_element(index))
                    .selected(index == rang)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.cliquer_sur_un_element(genre, index, cx);
                    }))
            }))
            .into_any_element()
    }

    fn vue_jouer(
        &mut self,
        montre: &Montre,
        vue: VueMontree,
        element: &Element,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let cible = self.cible(montre);
        if cible.is_some() && self.en_jeu() == cible.as_ref() {
            return self.niveau_en_marche(montre, cx);
        }
        let couleurs = cx.theme().colors;
        let affiche = self.affiche(vue, element, window, cx);
        // Une photo de la vue a besoin de sa place.
        let zone = self.zone.clone();
        let mesure = canvas(move |place, _, _| zone.set(Some(place)), |_, (), _, _| {})
            .absolute()
            .inset_0()
            .size_full();
        let titre = if element.titre.is_empty() {
            montre.sujet.nom.clone()
        } else {
            element.titre.clone()
        };
        let erreur = self
            .erreur_du_jeu
            .as_ref()
            .filter(|(rate, _)| Some(rate) == cible.as_ref())
            .map(|(_, erreur)| erreur.clone());
        let empeche = self.empechement(vue, element);
        let peut = empeche.is_none();
        let sous = match self.en_face(montre) {
            Some(vers) => format!(
                "The game opens here. Ctrl + Tab goes to “{}” and back to the game, Shift + Esc gives you back the \
                    mouse.",
                vers.nom()
            ),
            None => "The game opens here. Shift + Esc gives you back the mouse.".to_string(),
        };
        let carte = div()
            .w(px(440.))
            .occlude()
            .p(space::XXL)
            .rounded(radius::DIALOG)
            .elevated(Elevation::Floating, &couleurs)
            .flex()
            .flex_col()
            .gap(space::LG)
            .child(
                div()
                    .text_size(text::HEADLINE.0)
                    .line_height(text::HEADLINE.1)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(titre),
            )
            .when(!element.texte.is_empty(), |carte| {
                carte.child(
                    div()
                        .text_color(couleurs.text_secondary)
                        .child(element.texte.clone()),
                )
            })
            .child(
                div().flex().child(
                    Button::new("jouer", "Play")
                        .variant(ButtonVariant::Primary)
                        .size(ControlSize::Large)
                        .icon(IconName::Play)
                        .disabled(!peut)
                        .on_click(cx.listener(|this, _, _, cx| this.jouer(cx))),
                ),
            )
            .child(
                div()
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(couleurs.text_tertiary)
                    .child(empeche.unwrap_or_else(|| sous.into())),
            )
            .children(erreur.map(|erreur| {
                div()
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(couleurs.hue(Status::Danger).solid)
                    .child(erreur)
            }));
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .bg(couleurs.wash(0.04))
            .child(mesure)
            .children(affiche)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(carte),
            )
            .into_any_element()
    }

    /// Où en est le paquet du dépôt, tant que ses fichiers ne sont pas tous à leur place.
    fn en_route(&self, vue: VueMontree) -> Option<(&'static str, SharedString)> {
        const ARRIVE: &str = "This deliverable has arrived, Calque is unpacking it";
        let paquet = vue.depot.depot.paquet.as_ref()?;
        Some(match self.depliages.get(&vue.depot.dossier) {
            Some(Depliage::Rate(erreur)) => {
                ("This deliverable could not be unpacked", erreur.clone())
            }
            Some(Depliage::EnCours { fait, total }) => {
                let part = fait.load(Ordering::Relaxed) * 100 / (*total).max(1);
                (ARRIVE, format!("{} %", part.min(100)).into())
            }
            None => match paquet::etat(&vue.depot.dossier, paquet) {
                paquet::Etat::Deplie => return None,
                paquet::Etat::ADeplier => (ARRIVE, SharedString::default()),
                paquet::Etat::EnRoute { arrives } => (
                    "This deliverable is still on its way",
                    format!("{arrives} pieces of {} have arrived.", paquet.morceaux).into(),
                ),
            },
        })
    }

    /// Pourquoi l'élément ne peut pas être lancé, s'il ne peut pas l'être.
    fn empechement(&self, vue: VueMontree, element: &Element) -> Option<SharedString> {
        systeme::trouver_programme(&vue.depot.dossier, &element.programme)
            .is_none()
            .then(|| "The program is not on this computer yet.".into())
    }

    /// L'image montrée derrière le bouton « Jouer ».
    fn affiche(
        &mut self,
        vue: VueMontree,
        element: &Element,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let chemin = vue.depot.chemin(element.affiche.as_ref()?);
        let Lecture::Prete(tailles) = self.image(&chemin, cx) else {
            return None;
        };
        let largeur = window.viewport_size().width.as_f32() * window.scale_factor();
        Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    img(tailles.vignette(largeur).clone())
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                )
                .into_any_element(),
        )
    }

    /// Le niveau qui tourne ou qui s'ouvre : une barre de commandes, et sa zone en dessous.
    fn niveau_en_marche(&mut self, montre: &Montre, cx: &mut Context<Self>) -> AnyElement {
        let couleurs = cx.theme().colors;
        let jeu = self.jeu.as_ref().filter(|jeu| jeu.etat != State::Starting);
        let demarre = jeu.is_none();
        let depasse = self.versions.contains_key(&montre.sujet.cle);
        let etat: SharedString = match jeu {
            None => "The game is opening…".into(),
            Some(jeu) if jeu.est_sourd() => {
                "This game cannot take you to a place on the map: it begins at its starting point."
                    .into()
            }
            Some(jeu) if jeu.clavier == Keyboard::Game => match self.en_face(montre) {
                Some(vers) => format!(
                    "Ctrl + P: photo. Ctrl + Tab: “{}”. Shift + Esc: mouse.",
                    vers.nom()
                )
                .into(),
                None => "You are playing. Ctrl + P: photo. Shift + Esc: mouse.".into(),
            },
            Some(_) => "Click in the game to play.".into(),
        };
        let (etat, teinte) = match &self.annonce {
            Some(annonce) => (
                annonce.texte.clone(),
                if annonce.rate {
                    couleurs.hue(Status::Danger).solid
                } else {
                    couleurs.hue(Status::Success).solid
                },
            ),
            None => (etat, couleurs.text_secondary),
        };
        let cadence = jeu
            .and_then(|jeu| jeu.cadence)
            .map(|cadence| format!("{} fps", cadence.frames));
        let vue = cx.entity().downgrade();
        let zone = canvas(
            move |place, window, cx| {
                let _ = vue.update(cx, |this, cx| {
                    this.poser_le_jeu(place, window);
                    if this.a_lancer.is_some() {
                        cx.defer_in(window, Self::lancer);
                    }
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
        .size_full();
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(space::MD)
                    .px(space::LG)
                    .py(space::SM)
                    .border_b_1()
                    .border_color(couleurs.hairline())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(teinte)
                            .child(etat),
                    )
                    .children(cadence.map(|cadence| {
                        div()
                            .flex_none()
                            .text_size(text::SMALL.0)
                            .line_height(text::SMALL.1)
                            .text_color(couleurs.text_tertiary)
                            .child(cadence)
                    }))
                    .when(depasse, |barre| {
                        barre.child(
                            Button::new("niveau.derniere", "Play the latest version")
                                .icon(IconName::Play)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.jouer_la_derniere(cx);
                                })),
                        )
                    })
                    .child(
                        Button::new("niveau.photo", "Photo for your note")
                            .icon(IconName::Camera)
                            .disabled(demarre)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.photographier_la_vue(window, cx);
                            })),
                    )
                    .child(
                        Button::new("niveau.relancer", "Restart")
                            .icon(IconName::RotateCcw)
                            .on_click(cx.listener(|this, _, _, cx| this.jouer(cx))),
                    )
                    .child(
                        Button::new("niveau.arreter", "Stop")
                            .icon(IconName::Square)
                            .on_click(cx.listener(|this, _, _, cx| this.arreter_le_jeu(cx))),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .bg(gpui_kit::black())
                    .child(zone)
                    .when(demarre, |zone| {
                        zone.flex()
                            .items_center()
                            .justify_center()
                            .text_color(gpui_kit::white().opacity(0.7))
                            .child("The game is opening…")
                    }),
            )
            .into_any_element()
    }

    /// Quitte la version regardée pour la dernière, et y joue tout de suite.
    fn jouer_la_derniere(&mut self, cx: &mut Context<Self>) {
        if let Some(sujet) = &self.ouvert {
            self.versions.remove(sujet);
        }
        self.jouer(cx);
    }

    fn vue_fiche(
        &mut self,
        vue: VueMontree,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(fichier) = &element.fichier else {
            // Une fiche courte peut tenir dans le dépôt lui-même.
            return self.texte_a_lire("fiche.texte".into(), element.texte.clone().into(), cx);
        };
        let chemin = vue.depot.chemin(fichier);
        let lue = self
            .fiches
            .entry(chemin.clone())
            .or_insert_with(|| match std::fs::read_to_string(&chemin) {
                Ok(texte) => Ok(texte.trim_start_matches('\u{feff}').to_string().into()),
                Err(erreur) => Err(erreur.to_string().into()),
            })
            .clone();
        match lue {
            Ok(texte) => self.texte_a_lire(chemin.display().to_string().into(), texte, cx),
            Err(erreur) => self.dire(format!("“{fichier}” cannot be read."), Some(erreur), cx),
        }
    }

    fn texte_a_lire(
        &self,
        cle: SharedString,
        texte: SharedString,
        _: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id(SharedString::from(format!("lecture.{cle}")))
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .child(
                div()
                    .w_full()
                    .max_w(px(LARGEUR_DE_LECTURE))
                    .mx_auto()
                    .px(space::XXXL)
                    .py(space::XXL)
                    .child(
                        ChatMarkdown::new(cle, texte)
                            .raw_html(false)
                            .on_link(|adresse, _, cx| cx.open_url(adresse)),
                    ),
            )
            .into_any_element()
    }

    fn vue_programme(
        &mut self,
        vue: VueMontree,
        element: &Element,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let affiche = self.affiche(vue, element, window, cx);
        let empeche = self.empechement(vue, element);
        let (dossier, a_lancer) = (vue.depot.dossier.clone(), element.clone());
        let peut = empeche.is_none();
        let sous = empeche.unwrap_or_else(|| "It opens in its own window.".into());
        self.a_lancer(
            Genre::Programme,
            element,
            affiche,
            vec![
                Button::new("programme.lancer", "Launch")
                    .variant(ButtonVariant::Primary)
                    .size(ControlSize::Large)
                    .icon(IconName::Play)
                    .disabled(!peut)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.lancer_a_part(&dossier, &a_lancer, cx);
                    })),
            ],
            sous,
            cx,
        )
    }

    /// Lance un programme dans sa propre fenêtre.
    pub(super) fn lancer_a_part(
        &mut self,
        dossier: &Path,
        element: &Element,
        cx: &mut Context<Self>,
    ) {
        if let Some(programme) = systeme::trouver_programme(dossier, &element.programme)
            && let Err(erreur) = systeme::lancer_a_part(&programme, &element.arguments)
        {
            log::error!("{}: {erreur}", programme.display());
            self.message = Some(super::Message::rate(format!(
                "The program did not start: {erreur}"
            )));
            cx.notify();
        }
    }

    /// Une carte au centre, avec ses boutons.
    pub(super) fn a_lancer(
        &self,
        genre: Genre,
        element: &Element,
        affiche: Option<AnyElement>,
        boutons: Vec<Button>,
        sous: SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let titre = if element.titre.is_empty() {
            genre.nom().to_string()
        } else {
            element.titre.clone()
        };
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .bg(couleurs.wash(0.04))
            .children(affiche)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .w(px(440.))
                            .occlude()
                            .p(space::XXL)
                            .rounded(radius::DIALOG)
                            .elevated(Elevation::Floating, &couleurs)
                            .flex()
                            .flex_col()
                            .gap(space::LG)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(space::MD)
                                    .child(
                                        Glyph::CONTROL.icon(genre.icone(), couleurs.text_secondary),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .text_size(text::HEADLINE.0)
                                            .line_height(text::HEADLINE.1)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(titre),
                                    ),
                            )
                            .when(!element.texte.is_empty(), |carte| {
                                carte.child(
                                    div()
                                        .text_color(couleurs.text_secondary)
                                        .child(element.texte.clone()),
                                )
                            })
                            .child(div().flex().flex_wrap().gap(space::SM).children(boutons))
                            .child(
                                div()
                                    .text_size(text::SMALL.0)
                                    .line_height(text::SMALL.1)
                                    .text_color(couleurs.text_tertiary)
                                    .child(sous),
                            ),
                    ),
            )
            .into_any_element()
    }

    /// Une phrase au milieu du centre, et ce qui l'explique.
    pub(super) fn dire(
        &self,
        texte: impl Into<SharedString>,
        detail: Option<SharedString>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(space::SM)
            .px(space::XXXL)
            .text_center()
            .child(
                div()
                    .text_color(couleurs.text_secondary)
                    .child(texte.into()),
            )
            .children(detail.map(|detail| {
                div()
                    .max_w(px(560.))
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(couleurs.text_tertiary)
                    .child(detail)
            }))
            .into_any_element()
    }

    /// Le centre sans sujet : pas encore lu, ou rien dedans. C'est là qu'on apprend à un agent à s'en
    /// servir.
    pub(super) fn rien_a_voir(&self, biblio: &Bibliotheque, cx: &mut Context<Self>) -> AnyElement {
        if self.empreinte.is_none() {
            return self.dire("Reading the deliverables…", None, cx);
        }
        let couleurs = cx.theme().colors;
        let petit = |texte: SharedString, teinte| {
            div()
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .text_color(teinte)
                .child(texte)
        };
        let problemes = biblio.problemes.join("\n");
        let racine = self.racine.display();
        let ou = if self.racine.is_dir() {
            format!("The deliverables are stored in {racine}.")
        } else {
            format!(
                "The deliverables will be stored in {racine}, a folder that does not exist yet."
            )
        };
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(560.))
                    .flex()
                    .flex_col()
                    .gap(space::LG)
                    .child(
                        div()
                            .text_size(text::HEADLINE.0)
                            .line_height(text::HEADLINE.1)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Nothing to see yet"),
                    )
                    .child(div().text_color(couleurs.text_secondary).child(
                        "Your agents put here what they deliver to you. You try it, and you answer them in the \
                            same place. So that an agent knows how to use it, paste this message where you \
                            talk to it about your game:",
                    ))
                    .child(self.message_a_copier(cx))
                    .child(
                        div()
                            .flex()
                            .gap(space::MD)
                            .child(
                                Button::new("accueil.mode-d-emploi", "How it works")
                                    .icon(IconName::BookOpen)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.ouvrir_le_mode_d_emploi(Chapitre::default(), cx);
                                    })),
                            )
                            .child(
                                Button::new("accueil.dossier", "Choose the folder")
                                    .icon(IconName::FolderOpen)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.choisir_le_dossier(cx);
                                    })),
                            ),
                    )
                    .when(!problemes.is_empty(), |carte| {
                        carte.child(petit(problemes.into(), couleurs.hue(Status::Danger).solid))
                    })
                    .child(petit(ou.into(), couleurs.text_tertiary)),
            )
            .into_any_element()
    }
}
