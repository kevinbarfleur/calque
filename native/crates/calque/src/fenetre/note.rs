//! La colonne de droite : ce que le dépôt montré apporte, et la note qu'on y laisse.
//!
//! Chaque vue d'un dépôt a sa note : ce qu'on écrit, des photos collées ou prises dans la vue, ce qu'on a
//! répondu dans ses pages (`reponses`), ou écrit sur leurs blocs (`blocs`), ou « C'est bon ». Elle s'enregistre à côté du sujet pendant qu'on
//! écrit (`retours`), et reste là. Rien n'est envoyé : on dit à son agent de lire ses notes, et il les
//! demande à Calque.

use super::blocs::un_bloc;
use super::entete::{BoutonsDeFenetre, Deplace as _, HAUTEUR, vide};
use super::reponses::une_reponse;
use super::{Ancienne, Fenetre, Message, Montre};
use crate::bibliotheque::{Etat, Sujet, VueMontree};
use crate::depot::Genre;
use crate::images::Lecture;
use crate::jeu::Cible;
use crate::retours::{self, Avis, Devant, Ou, Retour};
use crate::web::Web;
use crate::{brouillons, systeme, temps};
use gpui_kit::component::input::Paste;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, ClipboardEntry, Context, Focusable as _, FontWeight, InteractiveElement as _,
    IntoElement, ObjectFit, ParentElement as _, Pixels, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, div, img, px,
};
use jiff::Timestamp;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use ui::tokens::{radius, space, text};
use ui::{
    ActiveTheme as _, Button, ButtonVariant, ControlSize, IconButton, IconName, ListRow, Status,
    TextField,
};

const LARGEUR: Pixels = px(348.);
/// Combien de photos une note peut porter : de quoi faire le tour d'un niveau.
const PHOTOS_MAX: usize = 20;
/// Une note s'écrit sur le disque après ce délai, pas à chaque lettre.
const DELAI: Duration = Duration::from_millis(500);
/// Le temps de lire ce que dit la barre du niveau.
const ANNONCE: Duration = Duration::from_secs(4);
/// Combien d'autres notes du sujet se montrent.
const AUTRES_NOTES: usize = 12;

/// À quoi une note est accrochée : une vue d'un dépôt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Place {
    pub sujet: String,
    pub depot: String,
    pub vue: Genre,
}

impl Place {
    fn de(montre: &Montre) -> Option<Self> {
        let vue = montre.vue?;
        Some(Self {
            sujet: montre.sujet.cle.clone(),
            depot: vue.depot.cle.clone(),
            vue: vue.genre,
        })
    }

    /// Cette note parle de ce jeu-là.
    fn parle_de(&self, cible: &Cible) -> bool {
        self.vue == Genre::Jouer && cible.sujet == self.sujet && cible.depot == self.depot
    }
}

impl Fenetre {
    pub(super) fn note(&self, place: &Place) -> Option<&Retour> {
        self.biblio
            .sujet(&place.sujet)?
            .note(&place.depot, place.vue)
    }

    /// La note de la vue montrée.
    pub(super) fn note_montree(&self) -> Option<&Retour> {
        self.note(&self.dans_le_champ.as_ref()?.0)
    }

    /// Met dans le champ la note de la vue montrée. Ce qu'on tape y est déjà.
    pub(super) fn preparer_la_note(
        &mut self,
        montre: Option<&Montre>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let place = montre.and_then(Place::de);
        self.quitter_le_bloc(place.as_ref());
        let a_montrer = place.map(|place| {
            let texte = self.note(&place).map(|note| note.texte.clone());
            (place, texte.unwrap_or_default())
        });
        if a_montrer == self.dans_le_champ {
            return;
        }
        let texte = a_montrer.as_ref().map(|(_, texte)| texte.clone());
        self.champ.update(cx, |champ, cx| {
            champ.set_value(texte.unwrap_or_default(), window, cx);
        });
        self.dans_le_champ = a_montrer;
    }

    /// On vient de taper : la note suit.
    pub(super) fn suivre_le_champ(&mut self, cx: &mut Context<Self>) {
        let Some((place, _)) = self.dans_le_champ.take() else {
            return;
        };
        let texte = self.champ.read(cx).value().to_string();
        let ici = self.ou_on_est().and_then(Ou::sans_moment);
        self.dans_le_champ = Some((place.clone(), texte.clone()));
        self.message = None;
        self.changer_la_note(
            &place,
            |note| note.ecrire_le_texte(&texte, ici.as_ref()),
            cx,
        );
    }

    /// Change une note, et l'écrit un peu plus tard.
    pub(super) fn changer_la_note(
        &mut self,
        place: &Place,
        changer: impl FnOnce(&mut Retour),
        cx: &mut Context<Self>,
    ) {
        let cadence = (self.jeu.as_ref())
            .filter(|jeu| place.parle_de(&jeu.cible))
            .and_then(|jeu| jeu.cadence);
        let biblio = Arc::make_mut(&mut self.biblio);
        let Some(sujet) = biblio.sujet_a_changer(&place.sujet) else {
            return;
        };
        let etat = sujet.etat();
        let Some(note) = sujet.note_a_ecrire(&place.depot, place.vue) else {
            return;
        };
        changer(note);
        if let Some(cadence) = cadence {
            note.images_par_seconde = Some(cadence.frames);
        }
        // Sa ligne ne s'en va pas sous les yeux de celui qui écrit.
        if self.ouvert.as_ref() == Some(&place.sujet) {
            self.groupe_garde
                .get_or_insert_with(|| (place.sujet.clone(), etat));
        }
        self.note_en_cours = Some((place.sujet.clone(), place.depot.clone()));
        self.derniere_ecriture = Some(Instant::now());
        self.ecritures += 1;
        cx.notify();
        let deja_prevue = !self.a_ecrire.is_empty();
        if !self.a_ecrire.contains(place) {
            self.a_ecrire.push(place.clone());
        }
        if deja_prevue {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DELAI).await;
            let _ = this.update(cx, |this, cx| {
                this.ecrire_les_notes();
                cx.notify();
            });
        })
        .detach();
    }

    /// Écrit tout de suite ce qui doit l'être. Ce qui rate reste à écrire : la prochaine lecture du dossier
    /// réessaie.
    pub(super) fn ecrire_les_notes(&mut self) {
        let mut rate = None;
        for place in std::mem::take(&mut self.a_ecrire) {
            if let Err(erreur) = self.ecrire_la_note(&place) {
                log::error!("note not saved, {place:?}: {erreur}");
                rate = Some(erreur.to_string().into());
                self.a_ecrire.push(place);
            }
        }
        self.ecriture_ratee = rate;
    }

    fn ecrire_la_note(&mut self, place: &Place) -> std::io::Result<()> {
        let photo_en_route = self.photos_en_route.contains(place);
        // Ce que le jeu a écrit : celui dont parle la note tourne, ou c'est le dernier qui a tourné.
        let journal = (self.dernier_lance.as_ref())
            .filter(|cible| place.parle_de(cible))
            .and_then(|_| {
                let journal = crate::jeu::journal();
                let taille = journal.metadata().ok()?.len();
                Some((journal, taille))
            });
        let biblio = Arc::make_mut(&mut self.biblio);
        let Some(sujet) = biblio.sujet_a_changer(&place.sujet) else {
            return Ok(());
        };
        let est_ici = |note: &Retour| note.depot == place.depot && note.vue == Some(place.vue);
        let Some(rang) = sujet.retours.iter().position(est_ici) else {
            return Ok(());
        };
        let seule = sujet.retours[rang + 1..].iter().all(|note| !est_ici(note));
        let note = &mut sujet.retours[rang];
        // Vidée, elle s'en va. Sauf s'il y en a une plus ancienne dessous : elle reviendrait à sa place.
        if note.est_vide() && seule && !photo_en_route {
            note.effacer()?;
            sujet.retours.remove(rang);
            return Ok(());
        }
        let maintenant = Timestamp::now();
        note.poser(&sujet.dossier, maintenant)?;
        if let Some((journal, taille)) = journal
            && !note.est_vide()
        {
            let joint = Some((note.dossier.clone(), taille));
            if self.journal_joint != joint {
                note.joindre_le_journal(&journal);
                self.journal_joint = joint;
            }
        }
        note.enregistrer(&sujet.dossier, maintenant)
    }

    /// Les avis commencés avant la version 1.0 deviennent des notes, là où on les avait laissés.
    pub(super) fn reprendre_les_brouillons(&mut self) {
        let racine = brouillons::racine();
        for garde in brouillons::relire(&racine) {
            let biblio = Arc::make_mut(&mut self.biblio);
            match garde.en_note(biblio) {
                Some(Ok(())) => brouillons::oublier(&racine, &garde.cle),
                Some(Err(erreur)) => {
                    log::error!("started note not recovered, {}: {erreur}", garde.cle)
                }
                // Son dépôt n'est plus là : il attend.
                None => {}
            }
        }
    }

    /// Ajoute quelques mots à la fin de la note, et donne le clavier au champ : il n'y a plus qu'à
    /// continuer la phrase.
    pub(super) fn ajouter_a_la_note(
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
        self.suivre_le_champ(cx);
        let champ = self.champ.focus_handle(cx);
        window.focus(&champ, cx);
    }

    /// Commence une ligne de la note par le moment du film ou du morceau : « At 0 min 47: ».
    pub(super) fn noter_le_moment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Ou::Devant(devant)) = self.ou_on_est()
            && devant.secondes.is_some()
        {
            let debut = devant.to_string().replacen("at", "At", 1);
            self.ajouter_a_la_note(&format!("{debut}: "), window, cx);
        }
    }

    /// « C'est bon », ou plus.
    fn dire_que_c_est_bon(&mut self, cx: &mut Context<Self>) {
        let Some((place, _)) = self.dans_le_champ.clone() else {
            return;
        };
        self.message = None;
        self.changer_la_note(
            &place,
            |note| {
                note.avis = match note.avis {
                    Avis::Bon => Avis::AReprendre,
                    Avis::AReprendre => Avis::Bon,
                }
            },
            cx,
        );
        self.ecrire_les_notes();
        // On a fini avec cette vue : elle se range, et la prochaine version peut prendre sa place.
        self.groupe_garde = None;
        self.note_en_cours = None;
        self.derniere_ecriture = None;
    }

    /// Joint une image à la note de la vue montrée, avec l'endroit où elle a été prise.
    fn joindre(&mut self, octets: Vec<u8>, ou: Option<Ou>, cx: &mut Context<Self>) {
        let Some((place, _)) = self.dans_le_champ.clone() else {
            return;
        };
        let deja = self.note(&place).map_or(0, |note| note.photos.len());
        let en_route = (self.photos_en_route.iter())
            .filter(|autre| **autre == place)
            .count();
        if deja + en_route >= PHOTOS_MAX {
            self.rater_la_photo(format!("A note holds {PHOTOS_MAX} photos at most."), cx);
            return;
        }
        // Elle se range dans le dossier de la note : il lui en faut un.
        let biblio = Arc::make_mut(&mut self.biblio);
        let dossier = biblio.sujet_a_changer(&place.sujet).and_then(|sujet| {
            let chez = sujet.dossier.clone();
            let note = sujet.note_a_ecrire(&place.depot, place.vue)?;
            Some((note.poser(&chez, Timestamp::now())).map(|()| note.dossier.clone()))
        });
        let dossier = match dossier {
            Some(Ok(dossier)) => dossier,
            Some(Err(erreur)) => {
                self.rater_la_photo(format!("The photo could not be attached: {erreur}"), cx);
                return;
            }
            None => return,
        };
        self.ecritures += 1;
        self.photos_en_route.push(place.clone());
        let travail = cx.background_executor().spawn(async move {
            let png = en_png(octets)?;
            retours::ranger_une_photo(&dossier, &png).map_err(|erreur| erreur.to_string())
        });
        cx.spawn(async move |this, cx| {
            let rangee: Result<String, String> = travail.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(rang) = this.photos_en_route.iter().position(|p| *p == place) {
                    this.photos_en_route.remove(rang);
                }
                match rangee {
                    Ok(photo) => {
                        let pres_de = match &ou {
                            Some(Ou::Niveau(ici)) if !ici.pres_de.is_empty() => {
                                format!(", near “{}”", ici.pres_de)
                            }
                            _ => " to your note".to_string(),
                        };
                        this.changer_la_note(&place, |note| note.joindre(photo, ou), cx);
                        let combien = this.note(&place).map_or(0, |note| note.photos.len());
                        this.message = None;
                        let faite = format!("Photo {combien} attached{pres_de}.");
                        this.annoncer(Message::fait(faite), cx);
                    }
                    Err(erreur) => {
                        // Sans rien d'autre, la note n'a plus de raison d'avoir un dossier.
                        this.changer_la_note(&place, |_| {}, cx);
                        this.rater_la_photo(
                            format!("The photo could not be attached: {erreur}"),
                            cx,
                        );
                    }
                }
                this.ecrire_les_notes();
            });
        })
        .detach();
    }

    fn retirer_la_photo(&mut self, photo: &str, cx: &mut Context<Self>) {
        let Some((place, _)) = self.dans_le_champ.clone() else {
            return;
        };
        let Some(chemin) = self.note(&place).map(|note| note.dossier.join(photo)) else {
            return;
        };
        self.changer_la_note(&place, |note| note.retirer_la_photo(photo), cx);
        // La prochaine photo prendra peut-être ce nom.
        self.images.retirer(&chemin, cx);
        self.ecrire_les_notes();
    }

    fn rater_la_photo(&mut self, pourquoi: String, cx: &mut Context<Self>) {
        let message = Message::rate(pourquoi);
        self.message = Some(message.clone());
        self.annoncer(message, cx);
    }

    /// Le dit dans la barre du niveau, quelques secondes : en jouant, on ne regarde pas la note, et sa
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

    /// Photographie la zone du centre, et joint la photo à la note.
    pub(super) fn photographier_la_vue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let photo = self
            .zone
            .get()
            .and_then(|zone| systeme::sur_ecran(window, zone))
            .ok_or_else(|| "photos only work on Windows".to_string())
            .and_then(systeme::photographier);
        match photo {
            Ok(png) => {
                // En jouant, ouvrir la colonne de la note changerait la taille du niveau.
                if !self.on_joue() {
                    crate::reglages::changer(cx, |reglages| reglages.avis = true);
                }
                let ou = self.ou_on_est();
                self.joindre(png, ou, cx);
            }
            Err(erreur) => self.rater_la_photo(format!("No photo: {erreur}"), cx),
        }
    }

    fn ou_on_est(&self) -> Option<Ou> {
        let biblio = self.biblio.clone();
        self.montre(&biblio).and_then(|montre| self.ici(&montre))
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
            titre: if plusieurs {
                vue.nom_de_l_element(montre.rang)
            } else {
                String::new()
            },
            secondes: self.web.as_ref().and_then(Web::moment),
        };
        (devant != Devant::default()).then_some(Ou::Devant(devant))
    }

    pub(super) fn colonne_note(&mut self, montre: &Montre, cx: &mut Context<Self>) -> AnyElement {
        let couleurs = cx.theme().colors;
        let Some(vue) = montre.vue else {
            return div().into_any_element();
        };
        let maintenant = Timestamp::now();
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
                    .child(vide(space::SM))
                    .child(BoutonsDeFenetre),
            )
            .child(
                div()
                    .id("note")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.defilement_de_la_note)
                    .px(space::XL)
                    .py(space::XL)
                    .flex()
                    .flex_col()
                    .gap(space::XXL)
                    .children(self.version_ancienne(montre, cx))
                    .child(self.ce_qui_arrive(montre.sujet, vue, maintenant, cx))
                    .child(self.ta_note(montre, cx))
                    .children(self.tes_autres_notes(montre, vue, maintenant, cx)),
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
                .child("This is not the latest version.")
                .child(div().flex().child(
                    Button::new("versions.derniere", "See the latest").on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.versions.remove(&sujet);
                            cx.notify();
                        },
                    )),
                ))
                .into_any_element(),
        )
    }

    /// Le titre du dépôt, sa place parmi les versions, ce qui a changé, ce qu'il faut regarder, et ce qui
    /// manque.
    fn ce_qui_arrive(
        &self,
        sujet: &Sujet,
        vue: VueMontree,
        maintenant: Timestamp,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
            .children(self.les_versions(sujet, vue, maintenant, cx))
            .when(!depot.change.is_empty(), |bloc| {
                bloc.child(paragraphe("What changed", depot.change.clone(), cx))
            })
            .when(!depot.a_regarder.is_empty(), |bloc| {
                bloc.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(space::XS)
                        .child(intitule("To look at", cx))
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
                            vue.depot.problemes.iter().map(|probleme| {
                                div().child(format!("In this delivery, {probleme}."))
                            }),
                        ),
                )
            })
            .into_any_element()
    }

    fn ta_note(&mut self, montre: &Montre, cx: &mut Context<Self>) -> AnyElement {
        let couleurs = cx.theme().colors;
        let note = self.note_montree().cloned().unwrap_or_default();
        let bon = note.avis == Avis::Bon;
        let petit = |texte: SharedString, teinte| {
            div()
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .text_color(teinte)
                .child(texte)
        };
        let ou_elle_en_est = match &self.ecriture_ratee {
            Some(erreur) => petit(
                format!("Your note could not be saved: {erreur}. Calque is trying again.").into(),
                couleurs.hue(Status::Danger).solid,
            ),
            None => petit(
                dire_ou_elle_en_est(&note, montre.vue.map(|vue| vue.genre)),
                couleurs.text_tertiary,
            ),
        };
        let message = self.message.clone().map(|message| {
            let sens = if message.rate {
                Status::Danger
            } else {
                Status::Success
            };
            petit(message.texte, couleurs.hue(sens).solid)
        });
        let photos: Vec<AnyElement> = (note.photos.iter())
            .map(|photo| self.photo_jointe(&note.dossier, photo, cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(space::MD)
            .child(intitule("Your notes", cx))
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
                        TextField::multiline("note.texte", "Your note", &self.champ).placeholder(
                            match montre.vue {
                                Some(vue) if vue.genre == Genre::Page => "About the whole page…",
                                _ => "What works, what doesn't…",
                            },
                        ),
                    ),
            )
            .children(
                ce_que_calque_retient(self.ici(montre))
                    .map(|phrase| petit(phrase, couleurs.text_tertiary)),
            )
            .when(!photos.is_empty(), |bloc| {
                bloc.child(div().flex().flex_wrap().gap(space::MD).children(photos))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::SM)
                    .child(
                        Button::new("note.photo", "Photo of the view")
                            .size(ControlSize::Small)
                            .icon(IconName::Camera)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.photographier_la_vue(window, cx);
                            })),
                    )
                    .child(
                        Button::new("note.coller", "Paste an image")
                            .size(ControlSize::Small)
                            .icon(IconName::ClipboardPaste)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.coller_des_images(cx) {
                                    this.message =
                                        Some(Message::rate("There is no image on the clipboard."));
                                    cx.notify();
                                }
                            })),
                    ),
            )
            .children(self.tes_reponses(cx))
            .children(self.tes_blocs(cx))
            .child(
                div().flex().pt(space::XS).child(
                    Button::new("note.bon", "All good")
                        .variant(if bon {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        })
                        .icon(IconName::Check)
                        .checked(bon)
                        .on_click(cx.listener(|this, _, _, cx| this.dire_que_c_est_bon(cx))),
                ),
            )
            .child(ou_elle_en_est)
            .children(message)
            .into_any_element()
    }

    fn photo_jointe(&mut self, dossier: &Path, nom: &str, cx: &mut Context<Self>) -> AnyElement {
        let couleurs = cx.theme().colors;
        let chemin = dossier.join(nom);
        let image = match self.image(&chemin, cx) {
            Lecture::Prete(tailles) => Some(tailles.vignette(220.).clone()),
            _ => None,
        };
        let photo = nom.to_string();
        div()
            .id(SharedString::from(format!("note.{nom}")))
            .relative()
            .w(px(96.))
            .h(px(60.))
            .rounded(radius::CONTROL)
            .overflow_hidden()
            .bg(couleurs.placeholder())
            .cursor_pointer()
            .on_click(move |_, _, cx| cx.open_with_system(&chemin))
            .children(image.map(|image| img(image).size_full().object_fit(ObjectFit::Cover)))
            .child(
                div().absolute().top(px(2.)).right(px(2.)).child(
                    IconButton::new(
                        format!("note.{nom}.retirer"),
                        IconName::X,
                        "Remove this photo",
                    )
                    .size(ControlSize::Small)
                    .variant(ui::IconButtonVariant::Floating)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.retirer_la_photo(&photo, cx);
                    })),
                ),
            )
            .into_any_element()
    }

    /// Les notes laissées sur les autres vues du sujet, et sur ses versions d'avant.
    fn tes_autres_notes(
        &mut self,
        montre: &Montre,
        vue: VueMontree,
        maintenant: Timestamp,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let ici = montre.sujet.note(&vue.depot.cle, vue.genre);
        let autres: Vec<&Retour> = (montre.sujet.retours.iter())
            .filter(|note| !note.est_vide() && ici.is_none_or(|ici| ici.cle != note.cle))
            .take(AUTRES_NOTES)
            .collect();
        if autres.is_empty() {
            return None;
        }
        let montrees = montre.sujet.vues(None);
        let cartes: Vec<AnyElement> = (autres.into_iter())
            .map(|note| {
                let derniere = (montrees.iter())
                    .any(|vue| Some(vue.genre) == note.vue && vue.depot.cle == note.depot);
                self.une_autre_note(note, derniere, maintenant, cx)
            })
            .collect();
        Some(
            div()
                .flex()
                .flex_col()
                .gap(space::MD)
                .child(intitule("Your other notes", cx))
                .children(cartes)
                .text_color(cx.theme().colors.text)
                .into_any_element(),
        )
    }

    fn une_autre_note(
        &mut self,
        note: &Retour,
        derniere: bool,
        maintenant: Timestamp,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let quand = note
            .quand()
            .map(|quand| temps::long(quand, maintenant))
            .unwrap_or_default();
        let nom = note.vue.map_or("Verdict", Genre::nom);
        let version = if derniere { "" } else { ", earlier version" };
        let texte = note.texte.trim();
        let texte = match (note.avis, texte.is_empty()) {
            (Avis::Bon, true) => "All good.".to_string(),
            (Avis::Bon, false) => format!("All good. {texte}"),
            _ => texte.to_string(),
        };
        let photos: Vec<AnyElement> = note
            .photos
            .iter()
            .enumerate()
            .filter_map(|(rang, nom)| {
                let chemin = note.dossier.join(nom);
                let Lecture::Prete(tailles) = self.image(&chemin, cx) else {
                    return None;
                };
                Some(
                    div()
                        .id(SharedString::from(format!("autre.{}.{rang}", note.cle)))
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
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            cx.open_with_system(&chemin);
                        })
                        .into_any_element(),
                )
            })
            .collect();
        let ou = note.vue.map(|vue| (note.depot.clone(), vue));
        div()
            .id(SharedString::from(format!("autre.{}", note.cle)))
            .p(space::LG)
            .rounded(radius::CARD)
            .bg(couleurs.wash(0.05))
            .flex()
            .flex_col()
            // Une question et sa réponse se tiennent ; d'une question à l'autre, il faut de l'air.
            .gap(if note.reponses.is_empty() && note.blocs.is_empty() {
                space::XS
            } else {
                space::MD
            })
            // Elle mène à la vue dont elle parle.
            .when_some(ou, |carte, (depot, vue)| {
                carte
                    .role(Role::Button)
                    .aria_label(format!("Go to the note: {nom}{version}"))
                    .cursor_pointer()
                    .hover(|style| style.bg(couleurs.wash(0.08)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.aller_a_la_note(&depot, vue, cx);
                    }))
            })
            .child(
                div()
                    .text_size(text::MICRO.0)
                    .line_height(text::MICRO.1)
                    .text_color(couleurs.text_secondary)
                    .child(format!("{nom}{version}, {quand}")),
            )
            .children(note.reponses.iter().map(|dite| une_reponse(dite, cx)))
            .children(note.blocs.iter().map(|bloc| un_bloc(bloc, cx)))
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

    /// Montre la vue d'une note, dans la version dont elle parle.
    fn aller_a_la_note(&mut self, depot: &str, vue: Genre, cx: &mut Context<Self>) {
        let biblio = self.biblio.clone();
        let Some(sujet) = self.ouvert.as_ref().and_then(|cle| biblio.sujet(cle)) else {
            return;
        };
        let la_montre = |version: Option<&str>| {
            (sujet.vues(version).iter()).any(|autre| autre.genre == vue && autre.depot.cle == depot)
        };
        if la_montre(None) {
            self.versions.remove(&sujet.cle);
        } else if !la_montre(self.version(&sujet.cle)) {
            let ancienne = Ancienne {
                depot: depot.to_string(),
                choisie: true,
            };
            self.versions.insert(sujet.cle.clone(), ancienne);
        }
        self.choisir_vue(vue, cx);
    }

    /// Quelle version on regarde, sur combien. Le clic déplie les autres, de la plus récente à la plus
    /// ancienne.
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
        let toutes = sujet.depots.len();
        let ici = (sujet.depots.iter()).position(|depot| depot.cle == vue.depot.cle)?;
        let laquelle = dire_la_version(ici, toutes, self.version(&sujet.cle).is_some());
        let depliees = self.versions_depliees;
        let resume = div()
            .id("versions")
            .role(Role::Button)
            .aria_label(format!("{laquelle}. Show all versions"))
            .aria_expanded(depliees)
            .flex()
            .items_center()
            .gap(space::SM)
            .cursor_pointer()
            .text_size(text::SMALL.0)
            .line_height(text::SMALL.1)
            .text_color(couleurs.text_secondary)
            .hover(|style| style.text_color(couleurs.text))
            .on_click(cx.listener(|this, _, _, cx| {
                this.versions_depliees = !this.versions_depliees;
                cx.notify();
            }))
            .child(laquelle)
            .child(ui::disclosure::MARK.icon(
                if depliees {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                },
                couleurs.text_tertiary,
            ));
        Some(
            div()
                .flex()
                .flex_col()
                .gap(space::XS)
                .child(resume)
                .children((sujet.depots.iter().enumerate()).filter(|_| depliees).map(
                    |(rang, depot)| {
                        let cle = depot.cle.clone();
                        let sujet_cle = sujet.cle.clone();
                        let nom = if depot.depot.titre.is_empty() {
                            depot.depot.fil.clone()
                        } else {
                            depot.depot.titre.clone()
                        };
                        let genre = depot.depot.vues.first().map(|vue| vue.genre);
                        let etat = sujet.etat_du_depot(&depot.cle);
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
                                            Etat::AVoir => "",
                                            Etat::Note => ", with your note",
                                            Etat::Bon => ", good",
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
                    },
                ))
                .into_any_element(),
        )
    }
}

/// « Version 3 of 3, the latest ». Une carte peut venir d'un dépôt plus ancien que le dernier, si celui-ci
/// n'en apporte pas : c'est quand même la plus récente.
fn dire_la_version(rang: usize, toutes: usize, choisie: bool) -> String {
    let suite = match (rang, choisie) {
        (0, _) => ", the latest",
        (_, false) => ", the latest with this view",
        _ => "",
    };
    format!("Version {} of {toutes}{suite}", toutes - rang)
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

/// Où en est la note, sous ses boutons.
fn dire_ou_elle_en_est(note: &Retour, vue: Option<Genre>) -> SharedString {
    if note.dit_quelque_chose() {
        "Saved. When you are done, tell your agent to read your notes.".into()
    } else if note.avis == Avis::Bon {
        "Saved: this view is good.".into()
    } else if vue == Some(Genre::Page) {
        "It saves itself. You can also point at any part of the page, and leave a note on it."
            .into()
    } else {
        "It saves itself, and stays attached to this view.".into()
    }
}

/// Ce que la note saura sans qu'on ait à l'écrire.
fn ce_que_calque_retient(ici: Option<Ou>) -> Option<SharedString> {
    match ici? {
        Ou::Niveau(_) => Some("Calque also remembers where you are.".into()),
        Ou::Jeu(etape) => Some(format!("Calque also remembers how far you are: {etape}.").into()),
        Ou::Devant(devant) if devant.titre.is_empty() => None,
        Ou::Devant(devant) => Some(
            format!(
                "Calque remembers that you are talking about “{}”.",
                devant.titre
            )
            .into(),
        ),
    }
}

/// Met une image au format PNG. Ce qui n'est pas une image est refusé.
fn en_png(octets: Vec<u8>) -> Result<Vec<u8>, String> {
    let image = image::load_from_memory(&octets)
        .map_err(|erreur| format!("this is not a readable image ({erreur})"))?;
    if image::guess_format(&octets).ok() == Some(image::ImageFormat::Png) {
        return Ok(octets);
    }
    let mut png = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|erreur| erreur.to_string())?;
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_image_collee_devient_un_png() {
        let image = image::RgbImage::from_pixel(8, 4, image::Rgb([10, 20, 30]));
        let en = |format| {
            let mut octets = Vec::new();
            image::DynamicImage::from(image.clone())
                .write_to(&mut std::io::Cursor::new(&mut octets), format)
                .unwrap();
            octets
        };
        let png = en(image::ImageFormat::Png);
        assert_eq!(
            en_png(png.clone()).unwrap(),
            png,
            "déjà un PNG : rien ne change"
        );
        let fait = en_png(en(image::ImageFormat::Bmp)).unwrap();
        assert_eq!(image::load_from_memory(&fait).unwrap().into_rgb8(), image);
        assert!(en_png(b"bonjour".to_vec()).is_err());
    }

    #[test]
    fn on_sait_quelle_version_on_regarde() {
        assert_eq!(dire_la_version(0, 3, false), "Version 3 of 3, the latest");
        assert_eq!(dire_la_version(2, 3, true), "Version 1 of 3");
        assert_eq!(
            dire_la_version(1, 3, false),
            "Version 2 of 3, the latest with this view"
        );
    }

    #[test]
    fn une_phrase_dit_ou_en_est_la_note() {
        let mut note = Retour::nouveau("depot", "World", Genre::Dessins);
        let dire = |note: &Retour| dire_ou_elle_en_est(note, note.vue).to_string();
        assert!(dire(&note).starts_with("It saves itself"));
        let page = Retour::nouveau("depot", "World", Genre::Page);
        assert!(dire(&page).contains("any part of the page"));
        note.avis = Avis::Bon;
        assert_eq!(dire(&note), "Saved: this view is good.");
        note.ecrire_le_texte("Sauf le crabe.", None);
        assert!(dire(&note).contains("tell your agent to read your notes"));
        let devant = |titre: &str, secondes| {
            ce_que_calque_retient(Some(Ou::Devant(Devant {
                titre: titre.into(),
                secondes,
            })))
        };
        assert_eq!(devant("", Some(12.)), None);
        assert_eq!(
            devant("Le crabe", None).unwrap(),
            "Calque remembers that you are talking about “Le crabe”."
        );
    }
}
