//! Les pages, les films et la musique : montrés au centre par le moteur de pages de Windows
//! (`web`), ou ouverts à part quand ce n'est pas possible.

use super::{Fenetre, RYTHME_DU_JEU};
use crate::bibliotheque::VueMontree;
use crate::depot::{Element, Genre};
use crate::systeme;
use crate::web::{Contenu, Etat, Evenement, Teintes, Web};
use gpui_kit::{
    AnyElement, Bounds, Context, Hsla, IntoElement, ParentElement as _, Pixels, Rgba, SharedString,
    Styled as _, Window, canvas, div,
};
use ui::tokens::space;
use ui::{ActiveTheme as _, Button, ButtonVariant, ControlSize, IconName, Scheme};

fn en_nombre(couleur: Hsla) -> u32 {
    let couleur = Rgba::from(couleur);
    let octet = |part: f32| (part.clamp(0., 1.) * 255.).round() as u32;
    octet(couleur.r) << 16 | octet(couleur.g) << 8 | octet(couleur.b)
}

impl Fenetre {
    /// Une page, un film ou une musique.
    pub(super) fn vue_page(
        &mut self,
        vue: VueMontree,
        element: &Element,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let present = element
            .fichier
            .as_ref()
            .filter(|fichier| vue.depot.chemin(fichier).is_file());
        let (Some(fichier), Some(fenetre)) = (present, systeme::poignee(window)) else {
            return self.a_ouvrir(vue, element, None, cx);
        };
        let theme = cx.theme();
        let teintes = Teintes {
            fond: en_nombre(theme.colors.surface),
            texte: en_nombre(theme.colors.text),
            sombre: theme.scheme == Scheme::Dark,
        };
        let contenu = Contenu {
            genre: vue.genre,
            dossier: vue.depot.dossier.clone(),
            fichier: fichier.clone(),
            titre: element.titre.clone(),
            texte: element.texte.clone(),
        };
        if self.web.is_none() {
            let (raccourcis, paroles) = (self.raccourcis.clone(), self.paroles.clone());
            self.web = Some(Web::ouvrir(fenetre, self.muet, move |evenement| {
                let _ = match evenement {
                    Evenement::Raccourci(raccourci) => raccourcis.unbounded_send(raccourci).is_ok(),
                    Evenement::Parole(parole) => paroles.unbounded_send(parole).is_ok(),
                };
            }));
            self.surveiller_la_page(window, cx);
        }
        let etat = self.web.as_mut().map(|web| {
            web.aller(&contenu, teintes);
            web.etat()
        });
        match etat {
            Some(Etat::Rate(raison) | Etat::Absent(raison)) => {
                let raison = format!("Elle ne peut pas se montrer ici : {raison}.");
                self.a_ouvrir(vue, element, Some(raison.into()), cx)
            }
            etat => self.page_montree(vue, element, etat == Some(Etat::Pret), cx),
        }
    }

    /// La page : ses commandes, et sa zone en dessous.
    fn page_montree(
        &mut self,
        vue: VueMontree,
        element: &Element,
        prete: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let titre: SharedString = match (prete, element.titre.is_empty()) {
            (false, _) => "Ouverture…".into(),
            // Avec plusieurs éléments, leurs boutons disent déjà lequel est montré.
            (true, false) if vue.elements.len() == 1 => element.titre.clone().into(),
            _ => element
                .texte
                .lines()
                .next()
                .unwrap_or_default()
                .to_string()
                .into(),
        };
        let calque = cx.entity().downgrade();
        let zone = canvas(
            move |place, window, cx| {
                let _ = calque.update(cx, |this, _| this.poser_la_page(place, window));
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
        .size_full();
        let ailleurs = self.bouton_ailleurs(vue, element, cx);
        let est_une_page = vue.genre == Genre::Page;
        let se_joue = matches!(vue.genre, Genre::Film | Genre::Musique);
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
                            .text_color(couleurs.text_secondary)
                            .child(titre),
                    )
                    .children(se_joue.then(|| {
                        Button::new("page.moment", "Noter le moment")
                            .icon(IconName::Clock)
                            .disabled(!prete)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.noter_le_moment(window, cx);
                            }))
                    }))
                    .child(
                        Button::new("page.photo", "Photo pour ton avis")
                            .icon(IconName::Camera)
                            .disabled(!prete)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.photographier_la_vue(window, cx);
                            })),
                    )
                    .children(est_une_page.then(|| {
                        Button::new("page.recharger", "Recharger")
                            .icon(IconName::RotateCcw)
                            .on_click(cx.listener(|this, _, _, _| {
                                if let Some(web) = &this.web {
                                    web.recharger();
                                }
                            }))
                    }))
                    .child(ailleurs),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .bg(couleurs.surface)
                    .child(zone),
            )
            .into_any_element()
    }

    fn bouton_ailleurs(
        &self,
        vue: VueMontree,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Button {
        let chemin = element.fichier.as_ref().map(|nom| vue.depot.chemin(nom));
        let adresse = element.adresse.clone();
        let nom = match vue.genre {
            Genre::Page => "Ouvrir dans ton navigateur",
            Genre::Film => "Ouvrir dans ton lecteur",
            _ => "Écouter dans ton lecteur",
        };
        Button::new("ouvrir", nom)
            .icon(IconName::ExternalLink)
            .on_click(cx.listener(move |_, _, _, cx| match (&adresse, &chemin) {
                // Une adresse en ligne ne peut être qu'une page web.
                (Some(adresse), _) if adresse.starts_with("https://") => cx.open_url(adresse),
                (_, Some(chemin)) => cx.open_with_system(chemin),
                _ => {}
            }))
    }

    /// Une carte au centre, pour ce qui s'ouvre avec le programme habituel de l'ordinateur.
    fn a_ouvrir(
        &mut self,
        vue: VueMontree,
        element: &Element,
        pourquoi: Option<SharedString>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // La page d'avant ne reste pas sur cette carte.
        if let Some(web) = &mut self.web {
            web.cacher();
        }
        let present = element.adresse.is_some()
            || element
                .fichier
                .as_ref()
                .is_some_and(|fichier| vue.depot.chemin(fichier).is_file());
        let rate = pourquoi.is_some();
        let sous = pourquoi.unwrap_or_else(|| {
            match (present, vue.genre) {
                (false, _) => "Le fichier n'est pas encore sur cet ordinateur.",
                (_, Genre::Page) if element.adresse.is_some() => {
                    "Elle est en ligne : elle s'ouvre dans ton navigateur."
                }
                (_, Genre::Page) => "Elle s'ouvre dans ton navigateur.",
                (_, Genre::Film) => "Il s'ouvre dans ton lecteur de films.",
                _ => "Elle s'ouvre dans ton lecteur de musique.",
            }
            .into()
        });
        let ailleurs = self
            .bouton_ailleurs(vue, element, cx)
            .size(ControlSize::Large)
            .disabled(!present);
        let boutons = if rate {
            let encore = Button::new("page.reessayer", "Réessayer")
                .variant(ButtonVariant::Primary)
                .size(ControlSize::Large)
                .icon(IconName::RotateCcw)
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(web) = &mut this.web {
                        web.reessayer();
                    }
                    cx.notify();
                }));
            vec![encore, ailleurs]
        } else {
            vec![ailleurs.variant(ButtonVariant::Primary)]
        };
        self.a_lancer(vue.genre, element, None, boutons, sous, cx)
    }

    /// Redessine quand la page a changé d'état, et la garde sur sa zone.
    fn surveiller_la_page(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let mut connu = None;
            loop {
                cx.background_executor().timer(RYTHME_DU_JEU).await;
                let encore = this.update_in(cx, |this, window, cx| {
                    let Some(web) = &this.web else {
                        return false;
                    };
                    let etat = Some(web.etat());
                    if etat != connu {
                        connu = etat;
                        cx.notify();
                    }
                    this.replacer_la_page(window);
                    true
                });
                if !matches!(encore, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn poser_la_page(&mut self, zone: Bounds<Pixels>, window: &Window) {
        self.zone.set(Some(zone));
        if let (Some(web), Some(ecran)) = (&mut self.web, systeme::sur_ecran(window, zone)) {
            web.poser(ecran);
        }
    }

    /// Remet la page sur sa zone sans rien redessiner : la fenêtre a bougé.
    pub(super) fn replacer_la_page(&mut self, window: &Window) {
        if self.web.as_ref().is_some_and(Web::est_montre)
            && let Some(zone) = self.zone.get()
        {
            self.poser_la_page(zone, window);
        }
    }
}
