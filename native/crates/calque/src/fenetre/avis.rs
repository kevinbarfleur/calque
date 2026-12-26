//! La colonne de droite : ce que le dépôt montré apporte, et l'avis qu'on en donne.
//!
//! L'avis s'écrit ici, avec des photos collées ou prises dans la vue, et ce qu'on a répondu dans les pages
//! (`reponses`). Il est gardé au fur et à mesure (`brouillons`). L'envoyer l'enregistre à côté du sujet, le
//! met dans le presse-papiers et ouvre le fil concerné : il n'y a plus qu'à coller.

use super::entete::{BoutonsDeFenetre, DansLEntete as _, Deplace as _, HAUTEUR, vide};
use super::reponses::une_reponse;
use super::{Ancienne, Brouillon, Fenetre, Message, Montre, Photo};
use crate::bibliotheque::{Bibliotheque, DepotLu, Etat, Sujet, VueMontree};
use crate::depot::Genre;
use crate::images::Lecture;
use crate::retours::{self, Avis, Devant, Nouveau, Ou, Retour};
use crate::web::Web;
use crate::{brouillons, images, systeme, temps};
use gpui_kit::component::input::Paste;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, ClipboardEntry, ClipboardItem, Context, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, Pixels, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, div, img, px,
};
use jiff::Timestamp;
use std::io::Write as _;
use std::sync::Arc;
use std::time::Duration;
use ui::tokens::{radius, space, text};
use ui::{
    ActiveTheme as _, Button, ButtonVariant, ControlSize, IconButton, IconName, ListRow, Status,
    TextField,
};

const LARGEUR: Pixels = px(348.);
/// Combien de photos un avis peut porter : de quoi faire le tour d'un niveau.
const PHOTOS_MAX: usize = 20;
/// Le texte s'écrit sur le disque après ce délai, pas à chaque lettre.
const DELAI: Duration = Duration::from_millis(500);
/// Le temps de lire ce que dit la barre du niveau.
const ANNONCE: Duration = Duration::from_secs(4);

/// Ce qui désigne le brouillon d'un dépôt.
pub(super) fn cle_du_brouillon(sujet: &Sujet, depot: &DepotLu) -> String {
    format!("{}/{}", sujet.cle, depot.cle)
}

impl Fenetre {
    /// Met dans le champ le brouillon du dépôt montré, et range celui d'avant.
    pub(super) fn preparer_le_brouillon(
        &mut self,
        montre: Option<&Montre>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cle = montre
            .and_then(|montre| Some((montre.sujet, montre.vue?)))
            .map(|(sujet, vue)| cle_du_brouillon(sujet, vue.depot));
        if cle == self.brouillon_montre {
            return;
        }
        self.ecrire_le_brouillon();
        let texte = cle
            .as_ref()
            .and_then(|cle| self.brouillons.get(cle))
            .map(|brouillon| brouillon.texte.clone())
            .unwrap_or_default();
        self.champ
            .update(cx, |champ, cx| champ.set_value(texte, window, cx));
        self.brouillon_montre = cle;
    }

    /// Retient ce qui est dans le champ, et l'écrit un peu plus tard.
    pub(super) fn retenir_le_brouillon(&mut self, cx: &mut Context<Self>) {
        let Some(cle) = self.brouillon_montre.clone() else {
            return;
        };
        let texte = self.champ.read(cx).value().to_string();
        self.brouillons.entry(cle.clone()).or_default().texte = texte;
        if self.a_ecrire.replace(cle).is_some() {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DELAI).await;
            let _ = this.update(cx, |this, _| this.ecrire_le_brouillon());
        })
        .detach();
    }

    /// Écrit tout de suite ce qui doit l'être.
    pub(super) fn ecrire_le_brouillon(&mut self) {
        let Some(cle) = self.a_ecrire.take() else {
            return;
        };
        let texte = self
            .brouillons
            .get(&cle)
            .map_or("", |brouillon| &brouillon.texte);
        if let Err(erreur) = brouillons::ecrire(&brouillons::racine(), &cle, texte) {
            log::warn!("l'avis commencé n'a pas pu être gardé : {erreur}");
        }
    }

    /// Retrouve les avis commencés la dernière fois.
    pub(super) fn retrouver_les_brouillons(&self, window: &mut Window, cx: &mut Context<Self>) {
        let travail = cx.background_executor().spawn(async {
            brouillons::relire(&brouillons::racine())
                .into_iter()
                .map(|garde| {
                    let photos = garde.photos.into_iter().filter_map(|(chemin, ou)| {
                        let photo = std::fs::read(&chemin)
                            .map_err(|erreur| erreur.to_string())
                            .and_then(|octets| preparer_la_photo(octets, ou))
                            .inspect_err(|erreur| log::warn!("{} : {erreur}", chemin.display()))
                            .ok()?;
                        Some(Photo {
                            fichier: Some(chemin),
                            ..photo
                        })
                    });
                    let brouillon = Brouillon {
                        texte: garde.texte,
                        photos: photos.collect(),
                        touchees: garde
                            .reponses
                            .iter()
                            .map(|dite| dite.page.clone())
                            .collect(),
                        reponses: garde.reponses,
                    };
                    (garde.cle, brouillon)
                })
                .collect::<Vec<_>>()
        });
        cx.spawn_in(window, async move |this, cx| {
            let retrouves = travail.await;
            let _ = this.update_in(cx, |this, window, cx| {
                for (cle, brouillon) in retrouves {
                    // Ce qui vient d'être écrit compte plus que ce qu'on retrouve.
                    if this.brouillons.get(&cle).is_some_and(|b| !b.est_vide()) {
                        continue;
                    }
                    if this.brouillon_montre.as_ref() == Some(&cle) {
                        let texte = brouillon.texte.clone();
                        this.champ
                            .update(cx, |champ, cx| champ.set_value(texte, window, cx));
                    }
                    this.brouillons.insert(cle, brouillon);
                }
                // Une page a pu s'ouvrir avant qu'on les retrouve.
                this.rappeler_a_la_page();
                cx.notify();
            });
        })
        .detach();
    }

    /// Un avis est commencé sur ce dépôt.
    pub(super) fn a_un_brouillon(&self, sujet: &Sujet, depot: &DepotLu) -> bool {
        self.brouillons
            .get(&cle_du_brouillon(sujet, depot))
            .is_some_and(|brouillon| !brouillon.est_vide())
    }

    pub(super) fn brouillon(&self) -> Option<&Brouillon> {
        self.brouillons.get(self.brouillon_montre.as_ref()?)
    }

    /// Ajoute quelques mots à la fin de l'avis en cours, et donne le clavier au champ : il n'y a plus
    /// qu'à continuer la phrase.
    pub(super) fn ajouter_au_brouillon(
        &mut self,
        mots: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        crate::reglages::changer(cx, |reglages| reglages.avis = true);
        self.champ.update(cx, |champ, cx| {
            let avant = champ.value();
            let separateur = if avant.is_empty() || avant.ends_with('\n') {
                ""
            } else {
                "\n"
            };
            // Remplacer tout le texte ramènerait le curseur au début.
            champ.set_selected_range(avant.len()..avant.len(), cx);
            champ.insert(format!("{separateur}{mots}"), window, cx);
        });
        // Le champ ne prévient que de ce qu'on y tape.
        self.retenir_le_brouillon(cx);
        let champ = self.champ.focus_handle(cx);
        window.focus(&champ, cx);
        cx.notify();
    }

    /// Commence une ligne de l'avis par le moment du film ou du morceau : « À 0 min 47 : ».
    pub(super) fn noter_le_moment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let biblio = self.biblio.clone();
        let ici = self.montre(&biblio).and_then(|montre| self.ici(&montre));
        if let Some(Ou::Devant(devant)) = ici
            && devant.secondes.is_some()
        {
            let debut = devant.to_string().replacen('à', "À", 1);
            self.ajouter_au_brouillon(&format!("{debut} : "), window, cx);
        }
    }

    /// Joint une image à l'avis en cours, avec l'endroit où elle a été prise.
    fn joindre(&mut self, octets: Vec<u8>, ou: Option<Ou>, cx: &mut Context<Self>) {
        let Some(cle) = self.brouillon_montre.clone() else {
            return;
        };
        let deja = self
            .brouillons
            .get(&cle)
            .map_or(0, |brouillon| brouillon.photos.len());
        if deja >= PHOTOS_MAX {
            self.rater_la_photo(format!("Un avis porte {PHOTOS_MAX} photos au plus."), cx);
            return;
        }
        let travail = cx.background_executor().spawn({
            let cle = cle.clone();
            async move {
                let mut photo = preparer_la_photo(octets, ou)?;
                photo.fichier = brouillons::ajouter_une_photo(
                    &brouillons::racine(),
                    &cle,
                    &photo.png,
                    photo.ou.as_ref(),
                )
                .inspect_err(|erreur| log::warn!("photo non gardée : {erreur}"))
                .ok();
                Ok(photo)
            }
        });
        cx.spawn(async move |this, cx| {
            let photo: Result<Photo, String> = travail.await;
            let _ = this.update(cx, |this, cx| match photo {
                Ok(photo) => {
                    let ou = match &photo.ou {
                        Some(Ou::Niveau(ici)) if !ici.pres_de.is_empty() => {
                            format!(", près de « {} »", ici.pres_de)
                        }
                        _ => " à ton avis".to_string(),
                    };
                    let photos = &mut this.brouillons.entry(cle).or_default().photos;
                    photos.push(photo);
                    let faite = format!("Photo {} jointe{ou}.", photos.len());
                    this.message = None;
                    this.annoncer(Message::fait(faite), cx);
                }
                Err(erreur) => {
                    this.rater_la_photo(format!("La photo n'a pas pu être jointe : {erreur}"), cx);
                }
            });
        })
        .detach();
    }

    fn rater_la_photo(&mut self, pourquoi: String, cx: &mut Context<Self>) {
        let message = Message::rate(pourquoi);
        self.message = Some(message.clone());
        self.annoncer(message, cx);
    }

    /// Le dit dans la barre du niveau, quelques secondes : en jouant, on ne regarde pas l'avis, et sa
    /// colonne peut être rangée.
    fn annoncer(&mut self, message: Message, cx: &mut Context<Self>) {
        self.annonce = Some(message.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(ANNONCE).await;
            let _ = this.update(cx, |this, cx| {
                // Une autre photo a pu être prise entre-temps.
                if this.annonce.as_ref() == Some(&message) {
                    this.annonce = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Colle les images du presse-papiers. Rend faux s'il n'y en a pas.
    fn coller_des_images(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(contenu) = cx.read_from_clipboard() else {
            return false;
        };
        let mut colle = false;
        for entree in contenu.entries {
            match entree {
                ClipboardEntry::Image(image) => {
                    self.joindre(image.bytes, None, cx);
                    colle = true;
                }
                ClipboardEntry::ExternalPaths(chemins) => {
                    for chemin in chemins.paths() {
                        if let Ok(octets) = std::fs::read(chemin)
                            && image::guess_format(&octets).is_ok()
                        {
                            self.joindre(octets, None, cx);
                            colle = true;
                        }
                    }
                }
                ClipboardEntry::String(_) => {}
            }
        }
        colle
    }

    /// Photographie la zone du centre, et joint la photo à l'avis.
    pub(super) fn photographier_la_vue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let photo = self
            .zone
            .get()
            .and_then(|zone| systeme::sur_ecran(window, zone))
            .ok_or_else(|| "les photos ne marchent que sous Windows".to_string())
            .and_then(systeme::photographier);
        match photo {
            Ok(png) => {
                // En jouant, ouvrir la colonne de l'avis changerait la taille du niveau.
                if !self.on_joue() {
                    crate::reglages::changer(cx, |reglages| reglages.avis = true);
                }
                let biblio = self.biblio.clone();
                let ou = self.montre(&biblio).and_then(|montre| self.ici(&montre));
                self.joindre(png, ou, cx);
            }
            Err(erreur) => self.rater_la_photo(format!("Pas de photo : {erreur}"), cx),
        }
    }

    /// Où on en est, si c'est le jeu qu'on regarde ; sinon ce qui est montré, et où en est le film
    /// ou le morceau. Seul dans sa vue, un dessin ou un morceau n'a pas besoin d'être nommé.
    fn ici(&self, montre: &Montre) -> Option<Ou> {
        let vue = montre.vue?;
        if vue.genre == Genre::Jouer {
            return self.endroit(montre);
        }
        let plusieurs = vue.elements.len() > 1;
        let devant = Devant {
            titre: plusieurs
                .then(|| vue.nom_de_l_element(montre.rang))
                .unwrap_or_default(),
            secondes: self.web.as_ref().and_then(Web::moment),
        };
        (devant != Devant::default()).then_some(Ou::Devant(devant))
    }

    /// Enregistre l'avis, le copie, et ouvre le fil.
    fn envoyer(&mut self, avis: Avis, window: &mut Window, cx: &mut Context<Self>) {
        let biblio = self.biblio.clone();
        let Some(montre) = self.montre(&biblio) else {
            return;
        };
        let (sujet, Some(vue)) = (montre.sujet, montre.vue) else {
            return;
        };
        let brouillon = self.brouillon().cloned().unwrap_or_default();
        if avis == Avis::AReprendre && brouillon.est_vide() {
            self.message = Some(Message::rate("Écris d'abord ton avis."));
            cx.notify();
            return;
        }
        let fil = vue.depot.depot.fil.clone();
        // Le niveau dont parle l'avis : celui qui tourne, ou le dernier qui a tourné.
        let cible = self.cible(&montre);
        let jeu = self
            .jeu
            .as_ref()
            .filter(|jeu| Some(&jeu.cible) == cible.as_ref());
        let nouveau = Nouveau {
            depot: vue.depot.cle.clone(),
            fil: fil.clone(),
            avis,
            texte: brouillon.texte,
            reponses: brouillon.reponses,
            vue: Some(vue.genre),
            photos: brouillon
                .photos
                .iter()
                .map(|photo| (photo.png.to_vec(), photo.ou.clone()))
                .collect(),
            // Le moment de l'envoi ne dirait rien : le morceau a continué pendant qu'il écrivait.
            ou: self.ici(&montre).and_then(Ou::sans_moment),
            images_par_seconde: jeu
                .and_then(|jeu| jeu.cadence)
                .map(|cadence| cadence.frames),
            journal: (cible.is_some() && cible == self.dernier_lance).then(crate::jeu::journal),
        };
        let retour = match retours::enregistrer(&sujet.dossier, &nouveau, Timestamp::now()) {
            Ok(retour) => retour,
            Err(erreur) => {
                log::error!("avis non enregistré : {erreur}");
                self.message = Some(Message::rate(format!(
                    "Ton avis n'a pas pu être enregistré : {erreur}"
                )));
                cx.notify();
                return;
            }
        };
        log::info!("avis enregistré : {}", retour.dossier.display());
        let message = retours::en_message(&sujet.nom, &vue.depot.depot.titre, &retour);
        cx.write_to_clipboard(ClipboardItem::new_string(message));
        self.message = Some(match biblio.lien_du_fil(&fil) {
            Some(lien) => {
                cx.open_url(lien);
                Message::fait(format!(
                    "Enregistré et copié. Le fil {fil} s'ouvre : colle avec Ctrl + V, puis envoie."
                ))
            }
            None => Message::fait(format!(
                "Enregistré et copié. Colle-le à {fil}, ou demande-lui de lire tes avis."
            )),
        });
        if let Some(cle) = &self.brouillon_montre {
            self.brouillons.remove(cle);
            self.a_ecrire = None;
            brouillons::oublier(&brouillons::racine(), cle);
        }
        self.champ
            .update(cx, |champ, cx| champ.set_value(String::new(), window, cx));
        // La liste se range tout de suite, sans attendre la prochaine lecture du dossier.
        let mut biblio = Bibliotheque::clone(&biblio);
        if let Some(sujet) = biblio
            .sujets
            .iter_mut()
            .find(|autre| autre.cle == sujet.cle)
        {
            sujet.retours.insert(0, retour);
        }
        self.biblio = Arc::new(biblio);
        self.rappeler_a_la_page();
        cx.notify();
    }

    pub(super) fn colonne_avis(
        &mut self,
        biblio: &Bibliotheque,
        montre: &Montre,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let Some(vue) = montre.vue else {
            return div().into_any_element();
        };
        let maintenant = Timestamp::now();
        let lien = biblio.lien_du_fil(&vue.depot.depot.fil).map(str::to_string);
        let quand = temps::long(vue.depot.date, maintenant);
        div()
            .w(LARGEUR)
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(couleurs.surface)
            .border_l_1()
            .border_color(couleurs.hairline())
            .child(
                div()
                    .h(HAUTEUR)
                    .flex_none()
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(couleurs.hairline())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .pl(space::XL)
                            .deplace()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(vue.depot.depot.fil.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(text::MICRO.0)
                                    .line_height(text::MICRO.1)
                                    .text_color(couleurs.text_secondary)
                                    .child(quand),
                            ),
                    )
                    .children(lien.map(|lien| {
                        IconButton::new(
                            "avis.fil",
                            IconName::MessageSquare,
                            format!("Ouvrir le fil {}", vue.depot.depot.fil),
                        )
                        .on_click(move |_, _, cx| cx.open_url(&lien))
                        .dans_l_entete()
                    }))
                    .child(vide(space::SM))
                    .child(BoutonsDeFenetre),
            )
            .child(
                div()
                    .id("avis")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(space::XL)
                    .py(space::XL)
                    .flex()
                    .flex_col()
                    .gap(space::XXL)
                    .children(self.version_ancienne(montre, cx))
                    .child(self.ce_qui_arrive(vue, cx))
                    .child(self.ton_avis(montre, vue, window, cx))
                    .children(self.echanges(montre.sujet, maintenant, cx))
                    .children(self.les_versions(montre.sujet, vue, maintenant, cx)),
            )
            .into_any_element()
    }

    /// Le rappel qu'on regarde une ancienne version.
    fn version_ancienne(&self, montre: &Montre, cx: &mut Context<Self>) -> Option<AnyElement> {
        let couleurs = cx.theme().colors;
        self.versions.get(&montre.sujet.cle)?;
        let sujet = montre.sujet.cle.clone();
        let teinte = couleurs.hue(Status::Waiting);
        Some(
            div()
                .p(space::LG)
                .rounded(radius::CARD)
                .bg(teinte.tint)
                .flex()
                .flex_col()
                .gap(space::MD)
                .child("Ce n'est pas la dernière version.")
                .child(div().flex().child(
                    Button::new("versions.derniere", "Voir la dernière").on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.versions.remove(&sujet);
                            cx.notify();
                        },
                    )),
                ))
                .into_any_element(),
        )
    }

    /// Le titre du dépôt, ce qui a changé, ce qu'il faut regarder, et ce qui manque.
    fn ce_qui_arrive(&self, vue: VueMontree, cx: &mut Context<Self>) -> AnyElement {
        let couleurs = cx.theme().colors;
        let depot = &vue.depot.depot;
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .when(!depot.titre.is_empty(), |bloc| {
                bloc.child(
                    div()
                        .text_size(text::TITLE.0)
                        .line_height(text::TITLE.1)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(depot.titre.clone()),
                )
            })
            .when(!depot.change.is_empty(), |bloc| {
                bloc.child(paragraphe("Ce qui a changé", depot.change.clone(), cx))
            })
            .when(!depot.a_regarder.is_empty(), |bloc| {
                bloc.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space::XS)
                        .child(intitule("À regarder", cx))
                        .children(depot.a_regarder.iter().map(|chose| {
                            div()
                                .flex()
                                .gap(space::MD)
                                .child(
                                    div()
                                        .flex_none()
                                        .text_color(couleurs.text_tertiary)
                                        .child("•"),
                                )
                                .child(div().min_w_0().child(chose.clone()))
                        })),
                )
            })
            .when(!vue.depot.problemes.is_empty(), |bloc| {
                bloc.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space::XS)
                        .text_size(text::SMALL.0)
                        .line_height(text::SMALL.1)
                        .text_color(couleurs.hue(Status::Danger).solid)
                        .children(
                            vue.depot
                                .problemes
                                .iter()
                                .map(|probleme| div().child(format!("Dans ce dépôt, {probleme}."))),
                        ),
                )
            })
            .into_any_element()
    }

    fn ton_avis(
        &mut self,
        montre: &Montre,
        vue: VueMontree,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let fil = vue.depot.depot.fil.clone();
        let photos: Vec<Photo> = self
            .brouillon()
            .map(|brouillon| brouillon.photos.clone())
            .unwrap_or_default();
        let message = self.message.clone();
        div()
            .flex()
            .flex_col()
            .gap(space::MD)
            .child(intitule(format!("Ton avis, pour {fil}"), cx))
            .children(self.tes_reponses(cx))
            .child(
                div()
                    // Ctrl + V avec une image dans le presse-papiers joint l'image ; avec du texte,
                    // le champ le colle comme d'habitude.
                    .capture_action(cx.listener(|this, _: &Paste, _, cx| {
                        if this.coller_des_images(cx) {
                            cx.stop_propagation();
                        }
                    }))
                    .child(
                        TextField::multiline("avis.texte", "Ton avis", &self.champ)
                            .placeholder("Ce qui va, ce qui ne va pas…"),
                    ),
            )
            .children(part_avec_l_avis(self.ici(montre)).map(|phrase| {
                div()
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(couleurs.text_tertiary)
                    .child(phrase)
            }))
            .when(!photos.is_empty(), |bloc| {
                bloc.child(
                    div().flex().flex_wrap().gap(space::MD).children(
                        photos
                            .iter()
                            .enumerate()
                            .map(|(rang, photo)| self.photo_jointe(rang, photo, cx)),
                    ),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::SM)
                    .child(
                        Button::new("avis.photo", "Photo de la vue")
                            .size(ControlSize::Small)
                            .icon(IconName::Camera)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.photographier_la_vue(window, cx);
                            })),
                    )
                    .child(
                        Button::new("avis.coller", "Coller une image")
                            .size(ControlSize::Small)
                            .icon(IconName::ClipboardPaste)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.coller_des_images(cx) {
                                    this.message = Some(Message::rate(
                                        "Il n'y a pas d'image dans le presse-papiers.",
                                    ));
                                    cx.notify();
                                }
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::SM)
                    .pt(space::XS)
                    .child(
                        Button::new("avis.envoyer", format!("Envoyer à {fil}"))
                            .variant(ButtonVariant::Primary)
                            .icon(IconName::Send)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.envoyer(Avis::AReprendre, window, cx);
                            })),
                    )
                    .child(
                        Button::new("avis.bon", "C'est bon")
                            .icon(IconName::Check)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.envoyer(Avis::Bon, window, cx);
                            })),
                    ),
            )
            .children(message.map(|message| {
                div()
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(if message.rate {
                        couleurs.hue(Status::Danger).solid
                    } else {
                        couleurs.hue(Status::Success).solid
                    })
                    .child(message.texte)
            }))
            .into_any_element()
    }

    fn photo_jointe(&self, rang: usize, photo: &Photo, cx: &mut Context<Self>) -> AnyElement {
        let couleurs = cx.theme().colors;
        div()
            .id(("photo", rang))
            .relative()
            .w(px(96.))
            .h(px(60.))
            .rounded(radius::CONTROL)
            .overflow_hidden()
            .bg(couleurs.placeholder())
            .child(
                img(photo.vignette.clone())
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
            .child(
                div().absolute().top(px(2.)).right(px(2.)).child(
                    IconButton::new(
                        format!("photo.{rang}.retirer"),
                        IconName::X,
                        "Retirer cette photo",
                    )
                    .size(ControlSize::Small)
                    .variant(ui::IconButtonVariant::Floating)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(brouillon) = this
                            .brouillon_montre
                            .clone()
                            .and_then(|cle| this.brouillons.get_mut(&cle))
                            && rang < brouillon.photos.len()
                        {
                            let photo = brouillon.photos.remove(rang);
                            if let Some(fichier) = photo.fichier {
                                brouillons::retirer_une_photo(&fichier);
                            }
                        }
                        cx.notify();
                    })),
                ),
            )
            .into_any_element()
    }

    /// Les avis déjà donnés sur le sujet.
    fn echanges(
        &mut self,
        sujet: &Sujet,
        maintenant: Timestamp,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if sujet.retours.is_empty() {
            return None;
        }
        let couleurs = cx.theme().colors;
        let avis: Vec<AnyElement> = sujet
            .retours
            .iter()
            .take(12)
            .map(|retour| self.un_avis(retour, maintenant, cx))
            .collect();
        Some(
            div()
                .flex()
                .flex_col()
                .gap(space::MD)
                .child(intitule("Tes avis", cx))
                .children(avis)
                .text_color(couleurs.text)
                .into_any_element(),
        )
    }

    fn un_avis(
        &mut self,
        retour: &Retour,
        maintenant: Timestamp,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let quand = retour
            .quand()
            .map(|quand| temps::long(quand, maintenant))
            .unwrap_or_default();
        let bon = retour.avis == Avis::Bon;
        let texte = match (bon, retour.texte.is_empty()) {
            (true, true) => "C'est bon.".to_string(),
            (true, false) => format!("C'est bon. {}", retour.texte),
            _ => retour.texte.clone(),
        };
        let photos: Vec<AnyElement> = retour
            .photos
            .iter()
            .enumerate()
            .filter_map(|(rang, nom)| {
                let chemin = retour.dossier.join(nom);
                let Lecture::Prete(tailles) = self.image(&chemin, cx) else {
                    return None;
                };
                Some(
                    div()
                        .id(SharedString::from(format!("avis.{}.{rang}", retour.cle)))
                        .w(px(72.))
                        .h(px(45.))
                        .rounded(radius::CONTROL)
                        .overflow_hidden()
                        .cursor_pointer()
                        .child(
                            img(tailles.vignette(160.).clone())
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                        )
                        .on_click(move |_, _, cx| cx.open_with_system(&chemin))
                        .into_any_element(),
                )
            })
            .collect();
        div()
            .p(space::LG)
            .rounded(radius::CARD)
            .bg(couleurs.wash(0.05))
            .flex()
            .flex_col()
            // Une question et sa réponse se tiennent ; d'une question à l'autre, il faut de l'air.
            .gap(if retour.reponses.is_empty() {
                space::XS
            } else {
                space::MD
            })
            .child(
                div()
                    .text_size(text::MICRO.0)
                    .line_height(text::MICRO.1)
                    .text_color(couleurs.text_secondary)
                    .child(format!("Pour {}, {quand}", retour.fil)),
            )
            .children(retour.reponses.iter().map(|dite| une_reponse(dite, cx)))
            .when(!texte.is_empty(), |bloc| bloc.child(texte))
            .when(!photos.is_empty(), |bloc| {
                bloc.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(space::SM)
                        .pt(space::XS)
                        .children(photos),
                )
            })
            .into_any_element()
    }

    /// Les dépôts du sujet, du plus récent au plus ancien.
    fn les_versions(
        &self,
        sujet: &Sujet,
        vue: VueMontree,
        maintenant: Timestamp,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if sujet.depots.len() < 2 {
            return None;
        }
        let couleurs = cx.theme().colors;
        Some(
            div()
                .flex()
                .flex_col()
                .gap(space::XS)
                .child(intitule("Versions", cx))
                .children(sujet.depots.iter().enumerate().map(|(rang, depot)| {
                    let cle = depot.cle.clone();
                    let sujet_cle = sujet.cle.clone();
                    let nom = if depot.depot.titre.is_empty() {
                        depot.depot.fil.clone()
                    } else {
                        depot.depot.titre.clone()
                    };
                    let genre = depot.depot.vues.first().map(|vue| vue.genre);
                    let etat = sujet.etat_du_depot(&depot.cle);
                    let commence = self.a_un_brouillon(sujet, depot);
                    ListRow::new(format!("version.{}", depot.cle), nom)
                        .second_line(
                            div()
                                .truncate()
                                .text_size(text::SMALL.0)
                                .line_height(text::SMALL.1)
                                .text_color(couleurs.text_secondary)
                                .child(format!(
                                    "{}, {}{}",
                                    depot.depot.fil,
                                    temps::long(depot.date, maintenant),
                                    match etat {
                                        _ if commence => ", avis commencé",
                                        Etat::Bon => ", bon",
                                        _ => "",
                                    }
                                )),
                        )
                        .selected(depot.cle == vue.depot.cle)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            // La dernière version est ce qu'on voit sans rien choisir.
                            if rang == 0 {
                                this.versions.remove(&sujet_cle);
                            } else {
                                this.versions.insert(
                                    sujet_cle.clone(),
                                    Ancienne {
                                        depot: cle.clone(),
                                        choisie: true,
                                    },
                                );
                            }
                            if let Some(genre) = genre {
                                this.choisir_vue(genre, cx);
                            }
                            cx.notify();
                        }))
                }))
                .into_any_element(),
        )
    }
}

fn intitule(texte: impl Into<SharedString>, cx: &Context<Fenetre>) -> AnyElement {
    div()
        .text_size(text::SMALL.0)
        .line_height(text::SMALL.1)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().colors.text_secondary)
        .child(texte.into())
        .into_any_element()
}

fn paragraphe(
    titre: &'static str,
    texte: impl Into<SharedString>,
    cx: &Context<Fenetre>,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(space::XS)
        .child(intitule(titre, cx))
        .child(div().child(texte.into()))
        .into_any_element()
}

/// Ce que l'avis dira du jeu sans qu'on ait à l'écrire.
fn part_avec_l_avis(ici: Option<Ou>) -> Option<SharedString> {
    match ici? {
        Ou::Niveau(_) => Some("L'endroit où tu es part avec ton avis.".into()),
        Ou::Jeu(etape) => Some(format!("{etape} part avec ton avis.").into()),
        Ou::Devant(_) => None,
    }
}

/// Met une image au format PNG, avec une petite version à montrer dans la colonne.
fn preparer_la_photo(octets: Vec<u8>, ou: Option<Ou>) -> Result<Photo, String> {
    let dossier = std::env::temp_dir();
    // L'image passe par la même lecture que les autres : mêmes formats, mêmes refus.
    let mut provisoire = dossier.join(format!("calque-photo-{}", std::process::id()));
    provisoire.set_extension(format!("{:x}", octets.as_ptr() as usize));
    std::fs::File::create(&provisoire)
        .and_then(|mut fichier| fichier.write_all(&octets))
        .map_err(|erreur| erreur.to_string())?;
    let lecture = images::lire(&provisoire);
    let _ = std::fs::remove_file(&provisoire);
    let tailles = match lecture {
        Lecture::Prete(tailles) => tailles,
        Lecture::Ratee(erreur) => return Err(erreur.to_string()),
        Lecture::EnCours => return Err("lecture inachevée".to_string()),
    };
    let png = if image::guess_format(&octets).ok() == Some(image::ImageFormat::Png) {
        octets
    } else {
        let mut png = Vec::new();
        image::load_from_memory(&octets)
            .and_then(|image| {
                image.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            })
            .map_err(|erreur| erreur.to_string())?;
        png
    };
    Ok(Photo {
        png: Arc::new(png),
        vignette: tailles.vignette(220.).clone(),
        ou,
        fichier: None,
    })
}
