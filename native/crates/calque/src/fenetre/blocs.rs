//! Les notes sur les blocs d'une page.
//!
//! Dans une page, chaque bloc propose « Note » sous la souris (`web/annoter.js`). Le clic ouvre une carte dans
//! la colonne de droite, où l'on écrit ; la page y met un numéro. La colonne montre toutes les cartes de la
//! vue, dans l'ordre où on lit les pages : cliquer sur l'une fait défiler la page jusqu'à son bloc, et on
//! corrige sur place. Une carte ouverte sans rien écrire n'est nulle part sur le disque.

use super::note::Place;
use super::reponses::pages;
use super::{Fenetre, Montre};
use crate::depot::Genre;
use crate::retours::{Bloc, ranger_les_blocs};
use crate::web::Cible;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Focusable as _, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, canvas, div, point, px,
};
use std::path::PathBuf;
use ui::tokens::{radius, space, text};
use ui::{ActiveTheme as _, ControlSize, IconButton, IconName, Status, TextField};

/// Le numéro d'un bloc, le même que dans la page.
const NUMERO: Pixels = px(20.);

/// Le bloc sur lequel on écrit.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct BlocOuvert {
    place: Place,
    bloc: Bloc,
    /// Sa carte n'est pas encore à l'écran : la colonne y descend une fois.
    a_montrer: bool,
}

/// Un endroit à montrer dans une page qui n'est pas encore ouverte.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct AViser {
    dossier: PathBuf,
    page: String,
    cible: Cible,
}

fn vers(bloc: &Bloc) -> Cible {
    Cible::Bloc {
        ancre: bloc.ancre.clone(),
        extrait: bloc.extrait.clone(),
    }
}

/// Les blocs à montrer, celui qu'on vient d'ouvrir compris, dans l'ordre des pages.
fn avec_celui_qu_on_ouvre(ecrits: &[Bloc], ouvert: Option<&Bloc>, pages: &[String]) -> Vec<Bloc> {
    let mut blocs = ecrits.to_vec();
    if let Some(ouvert) = ouvert
        && !blocs.iter().any(|bloc| bloc.est_le_meme(ouvert))
    {
        blocs.push(Bloc {
            texte: String::new(),
            ..ouvert.clone()
        });
    }
    ranger_les_blocs(&mut blocs, |page| rang(pages, page));
    blocs
}

/// La place d'une page parmi les boutons de la vue. Une page ouverte depuis une autre vient après.
fn rang(pages: &[String], page: &str) -> usize {
    pages
        .iter()
        .position(|autre| autre == page)
        .unwrap_or(usize::MAX)
}

impl Fenetre {
    fn pages_de(&self, place: &Place) -> Vec<String> {
        let depot = (self.biblio.sujet(&place.sujet))
            .and_then(|sujet| sujet.depots.iter().find(|depot| depot.cle == place.depot));
        depot.map_or_else(Vec::new, |depot| {
            pages(depot)
                .into_iter()
                .map(|(fichier, _)| fichier)
                .collect()
        })
    }

    /// Le bloc sur lequel on écrit, s'il est à cette place.
    fn bloc_ouvert_a(&self, place: &Place) -> Option<&Bloc> {
        (self.bloc_ouvert.as_ref())
            .filter(|ouvert| ouvert.place == *place)
            .map(|ouvert| &ouvert.bloc)
    }

    /// Les blocs annotés d'une vue, dans l'ordre de leurs numéros.
    pub(super) fn blocs(&self, place: &Place) -> Vec<Bloc> {
        let ecrits = self.note(place).map_or(&[][..], |note| &note.blocs);
        avec_celui_qu_on_ouvre(ecrits, self.bloc_ouvert_a(place), &self.pages_de(place))
    }

    /// Une page demande à écrire sur un de ses blocs.
    pub(super) fn annoter(
        &mut self,
        place: Place,
        bloc: Bloc,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if bloc.ancre.is_empty() || place.vue != Genre::Page {
            return;
        }
        crate::reglages::changer(cx, |reglages| reglages.avis = true);
        let connu = (self.blocs(&place).into_iter()).find(|autre| autre.est_le_meme(&bloc));
        self.ouvrir_le_bloc(place, connu.unwrap_or(bloc), window, cx);
    }

    /// Ouvre sa carte, prête à écrire.
    fn ouvrir_le_bloc(
        &mut self,
        place: Place,
        bloc: Bloc,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.champ_du_bloc.update(cx, |champ, cx| {
            champ.set_value(bloc.texte.clone(), window, cx);
            let fin = bloc.texte.len();
            champ.set_selected_range(fin..fin, cx);
        });
        self.bloc_ouvert = Some(BlocOuvert {
            place,
            bloc,
            a_montrer: true,
        });
        let champ = self.champ_du_bloc.focus_handle(cx);
        window.focus(&champ, cx);
        cx.notify();
    }

    /// On vient de taper sur un bloc : la note suit.
    pub(super) fn suivre_le_champ_du_bloc(&mut self, cx: &mut Context<Self>) {
        let Some(BlocOuvert { place, bloc, .. }) = self.bloc_ouvert.clone() else {
            return;
        };
        let texte = self.champ_du_bloc.read(cx).value().to_string();
        let ecrit = self.note(&place).is_some_and(|note| {
            (note.blocs.iter()).any(|autre| autre.est_le_meme(&bloc) && autre.texte == texte)
        });
        if !ecrit {
            self.ecrire_sur_le_bloc(&place, &bloc, &texte, cx);
        }
    }

    fn ecrire_sur_le_bloc(
        &mut self,
        place: &Place,
        bloc: &Bloc,
        texte: &str,
        cx: &mut Context<Self>,
    ) {
        let pages = self.pages_de(place);
        self.message = None;
        self.changer_la_note(
            place,
            |note| note.annoter(bloc, texte, |page| rang(&pages, page)),
            cx,
        );
    }

    /// Enlève ce qui est écrit sur un bloc, et son numéro dans la page.
    fn retirer_le_bloc(&mut self, place: &Place, bloc: &Bloc, cx: &mut Context<Self>) {
        if (self.bloc_ouvert_a(place)).is_some_and(|ouvert| ouvert.est_le_meme(bloc)) {
            self.bloc_ouvert = None;
        }
        if !bloc.texte.is_empty() {
            self.ecrire_sur_le_bloc(place, bloc, "", cx);
        }
        self.rappeler_a_la_page();
        cx.notify();
    }

    /// La vue montrée a changé : on n'écrit plus sur ce bloc-là.
    pub(super) fn quitter_le_bloc(&mut self, ici: Option<&Place>) {
        if (self.bloc_ouvert.as_ref()).is_some_and(|ouvert| Some(&ouvert.place) != ici) {
            self.bloc_ouvert = None;
        }
    }

    /// Montre un endroit d'une page de la vue. Si elle n'est pas ouverte, elle s'ouvre d'abord.
    pub(super) fn montrer_dans_la_page(
        &mut self,
        page: &str,
        cible: Cible,
        cx: &mut Context<Self>,
    ) {
        let biblio = self.biblio.clone();
        let Some(Montre {
            vue: Some(vue),
            rang: ici,
            ..
        }) = self.montre(&biblio)
        else {
            return;
        };
        if vue.genre != Genre::Page {
            return;
        }
        let dossier = vue.depot.dossier.clone();
        let la = pages(vue.depot)
            .iter()
            .position(|(fichier, _)| fichier == page);
        match la {
            Some(la) if la != ici => {
                self.a_viser = Some(AViser {
                    dossier,
                    page: page.to_string(),
                    cible,
                });
                self.choisir_element(Genre::Page, la, cx);
            }
            _ => {
                if let Some(web) = &self.web {
                    web.viser(&dossier, page, &cible);
                }
            }
        }
    }

    /// Une page vient de s'ouvrir : c'est peut-être celle où l'on voulait aller.
    pub(super) fn viser_si_c_est_elle(&mut self) {
        if let Some(AViser {
            dossier,
            page,
            cible,
        }) = (self.a_viser.take_if(|viser| {
            self.page_ouverte.as_ref() == Some(&(viser.dossier.clone(), viser.page.clone()))
        })) && let Some(web) = &self.web
        {
            web.viser(&dossier, &page, &cible);
        }
    }

    /// Dit à la page ouverte quels blocs sont annotés, et leurs numéros.
    pub(super) fn numeroter_la_page(&self, place: &Place, dossier: &std::path::Path, page: &str) {
        let Some(web) = &self.web else {
            return;
        };
        let blocs = self.blocs(place);
        let numeros: Vec<(usize, &Bloc)> = (blocs.iter().enumerate())
            .filter(|(_, bloc)| bloc.page == page)
            .map(|(rang, bloc)| (rang + 1, bloc))
            .collect();
        let ici = (self.bloc_ouvert_a(place)).filter(|bloc| bloc.page == page);
        web.numeroter(
            dossier,
            page,
            &numeros,
            ici.map_or("", |bloc| bloc.ancre.as_str()),
        );
    }

    /// Les cartes des blocs annotés, sous ce qu'on écrit sur toute la vue.
    pub(super) fn tes_blocs(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some((place, _)) = self.dans_le_champ.clone() else {
            return Vec::new();
        };
        let ouvert = self.bloc_ouvert_a(&place).cloned();
        (self.blocs(&place).into_iter().enumerate())
            .map(|(rang, bloc)| {
                let ici = ouvert
                    .as_ref()
                    .is_some_and(|ouvert| ouvert.est_le_meme(&bloc));
                self.carte_du_bloc(&place, rang + 1, bloc, ici, cx)
            })
            .collect()
    }

    fn carte_du_bloc(
        &mut self,
        place: &Place,
        numero: usize,
        bloc: Bloc,
        ici: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let bleu = couleurs.hue(Status::Progress).solid;
        let retirer = {
            let (place, bloc) = (place.clone(), bloc.clone());
            IconButton::new(
                format!("bloc.{numero}.retirer"),
                IconName::X,
                format!("Remove note {numero}"),
            )
            .size(ControlSize::Small)
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.retirer_le_bloc(&place, &bloc, cx);
            }))
        };
        let pastille = div()
            .flex_none()
            .min_w(NUMERO)
            .h(NUMERO)
            .px(px(5.))
            .rounded(NUMERO / 2.)
            .rounded_bl(px(3.))
            .bg(bleu)
            .flex()
            .items_center()
            .justify_center()
            .text_size(text::MICRO.0)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(couleurs.surface)
            .child(numero.to_string());
        let ou = match (bloc.titre.is_empty(), bloc.extrait.is_empty()) {
            (true, _) => bloc.extrait.clone(),
            (false, true) => bloc.titre.clone(),
            (false, false) => format!("{}: {}", bloc.titre, bloc.extrait),
        };
        let tete = div()
            .flex()
            .items_center()
            .gap(space::MD)
            .child(pastille)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(couleurs.text_secondary)
                    .child(ou),
            )
            .child(retirer);
        let a_montrer = ici
            && (self.bloc_ouvert.as_mut())
                .is_some_and(|ouvert| std::mem::take(&mut ouvert.a_montrer));
        let defilement = self.defilement_de_la_note.clone();
        let (aller, cible, page) = (place.clone(), vers(&bloc), bloc.page.clone());
        let texte = bloc.texte.clone();
        div()
            .id(SharedString::from(format!("bloc.{numero}")))
            .relative()
            .p(space::LG)
            .rounded(radius::CARD)
            .bg(couleurs.wash(0.05))
            .border_1()
            .border_color(if ici { bleu } else { bleu.opacity(0.) })
            .flex()
            .flex_col()
            .gap(space::SM)
            .role(Role::Button)
            .aria_label(format!("Go to note {numero}"))
            .when(!ici, |carte| {
                carte
                    .cursor_pointer()
                    .hover(|style| style.bg(couleurs.wash(0.08)))
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                if !ici {
                    this.ouvrir_le_bloc(aller.clone(), bloc.clone(), window, cx);
                    this.rappeler_a_la_page();
                }
                this.montrer_dans_la_page(&page, cible.clone(), cx);
            }))
            .child(tete)
            .map(|carte| {
                if ici {
                    carte.child(
                        // Cliquer dans le champ place le curseur, et rien d'autre.
                        div()
                            .id("bloc.champ")
                            .on_click(|_, _, cx| cx.stop_propagation())
                            .child(
                                TextField::multiline("bloc.texte", "Note", &self.champ_du_bloc)
                                    .placeholder("Your note…"),
                            ),
                    )
                } else {
                    carte.child(div().line_clamp(8).child(texte))
                }
            })
            // La colonne descend jusqu'à la carte qu'on vient d'ouvrir, si elle n'y est pas déjà.
            .when(a_montrer, |carte| {
                carte.child(
                    canvas(
                        move |carte, window, _| {
                            let zone = defilement.bounds();
                            let marge = space::XL;
                            let trop_bas = carte.bottom() + marge - zone.bottom();
                            let trop_haut = zone.top() + marge - carte.top();
                            let de = if trop_haut > px(0.) {
                                trop_haut
                            } else if trop_bas > px(0.) {
                                -trop_bas
                            } else {
                                return;
                            };
                            let ici = defilement.offset();
                            defilement.set_offset(point(ici.x, ici.y + de));
                            window.request_animation_frame();
                        },
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
            })
            .into_any_element()
    }
}

/// Un bloc et ce qu'on y a écrit, dans une note qu'on relit d'ailleurs.
pub(super) fn un_bloc(bloc: &Bloc, cx: &Context<Fenetre>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(space::HAIR)
        .child(
            div()
                .truncate()
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .text_color(cx.theme().colors.text_secondary)
                .child(format!("“{}”", bloc.extrait)),
        )
        .child(div().line_clamp(6).child(bloc.texte.clone()))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_numeros_suivent_la_lecture() {
        let bloc = |page: &str, rang: usize| Bloc {
            page: page.into(),
            ancre: format!("p{rang}"),
            rang,
            texte: "ici".into(),
            ..Bloc::default()
        };
        let pages = ["a.html".to_string(), "b.html".to_string()];
        let ecrits = [bloc("b.html", 1), bloc("a.html", 7)];
        let dire = |ouvert: Option<&Bloc>| {
            (avec_celui_qu_on_ouvre(&ecrits, ouvert, &pages).iter())
                .map(|bloc| format!("{} {}", bloc.page, bloc.rang))
                .collect::<Vec<_>>()
        };
        assert_eq!(dire(None), ["a.html 7", "b.html 1"]);
        // Celui qu'on ouvre a déjà son numéro, à sa place.
        let nouveau = bloc("a.html", 3);
        assert_eq!(dire(Some(&nouveau)), ["a.html 3", "a.html 7", "b.html 1"]);
        assert_eq!(dire(Some(&ecrits[1])), ["a.html 7", "b.html 1"]);
        // Une page ouverte depuis une autre vient à la fin.
        let ailleurs = bloc("c.html", 0);
        assert_eq!(dire(Some(&ailleurs))[2], "c.html 0");
    }
}
