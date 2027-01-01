//! « Now », en haut de la liste : tout ce qui attend encore d'être ouvert, puis ce qui bouge
//! (`chantiers::recentes`). Un clic ouvre le sujet à regarder. Le reste de la liste ne bouge pas.
//!
//! Sous un chantier, chaque sujet qui attend a sa ligne, sauf si c'est le seul dernier livré
//! (`chantiers::en_attente`). Ouvert, il perd son rond bleu, et sa ligne reste tant qu'on le regarde. Elle
//! attend aussi que la souris ait quitté la liste : rien ne remonte sous elle au moment d'un clic.

use super::Fenetre;
use super::accueil::{compter, questions};
use super::liste::LARGEUR;
use super::rayons::{Pli, mesures_d_un_sujet, signe_de_la_ligne};
use crate::bibliotheque::{Bibliotheque, Sujet};
use crate::chantiers::{Ligne, en_attente, nom_court, recentes};
use crate::rayons::cle_du_rayon;
use crate::systeme;
use crate::temps;
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, SharedString, Styled as _, Window, div, px,
};
use jiff::Timestamp;
use ui::list_row::{RowMetrics, RowType};
use ui::theme::Colors;
use ui::tokens::{dot, glyph, radius, row, space, text};
use ui::{ActiveTheme as _, ControlSize, ListRow, Status};

/// Les deux lignes de texte : le nom, un point, ce qu'il y a à regarder.
const HAUTEUR: Pixels = px(34.);
/// Avant le signe : la place du rond bleu.
const MARGE: Pixels = px(16.);
/// Ce qui attend sous un chantier : son signe commence sous le nom du chantier.
const RETRAIT: Pixels = px(24.);
/// Où est le rond, dans cette marge : au milieu de la première ligne, ou d'une ligne seule.
const ROND: Pixels = px(4.);
const ROND_EN_HAUT: Pixels = px(10.);
const ROND_D_UNE_LIGNE: Pixels = px(10.5);

/// Le titre d'une partie de la liste.
pub(super) fn titre_de_partie(titre: &'static str, couleurs: &Colors) -> Div {
    div()
        .flex_none()
        .px(space::MD)
        .py(space::SM)
        .text_size(text::SMALL.0)
        .line_height(text::SMALL.1)
        .font_weight(FontWeight::MEDIUM)
        .text_color(couleurs.text_tertiary)
        .child(titre)
}

/// Ce qu'on demande sur la dernière livraison d'un sujet, tant qu'aucune note n'y répond.
fn questions_en_attente(sujet: &Sujet) -> usize {
    let repondu = (sujet.depots.first()).is_some_and(|depot| !sujet.notes(&depot.cle).is_empty());
    if repondu { 0 } else { questions(sujet) }
}

/// Ce que dit le second rang d'une ligne.
#[derive(Clone, Debug, Default, PartialEq)]
struct Detail {
    /// Tel qu'il s'écrit, sans redire le nom du chantier.
    quoi: String,
    /// Tel qu'on l'annonce, en entier.
    entier: String,
    suite: Option<String>,
}

/// Le sujet à regarder, ou le dossier s'il n'y en a qu'un. Puis ce qu'il demande, sinon sa version.
fn detail(ligne: &Ligne) -> Detail {
    let sujet = ligne.premier();
    let (quoi, entier) = match ligne.chantier {
        Some(chantier) => (nom_court(&sujet.nom, chantier), sujet.nom.clone()),
        None => {
            let rayon = ligne.rayon.unwrap_or("No folder").to_string();
            (rayon.clone(), rayon)
        }
    };
    let suite = match (questions_en_attente(sujet), sujet.depots.len()) {
        (0, versions) if ligne.chantier.is_some() && versions > 1 => {
            Some(format!("version {versions}"))
        }
        (0, _) => None,
        (combien, _) => Some(compter(combien, "question for you", "questions for you")),
    };
    Detail {
        quoi,
        entier,
        suite,
    }
}

/// Le rond bleu de ce qui n'a pas encore été ouvert.
fn rond(gauche: Pixels, haut: Pixels, couleurs: &Colors) -> Div {
    div()
        .absolute()
        .left(gauche)
        .top(haut)
        .size(dot::LARGE)
        .rounded(radius::PILL)
        .bg(couleurs.hue(Status::Progress).solid)
}

impl Fenetre {
    /// Rien n'attend et rien n'est récent : la partie ne s'affiche pas.
    pub(super) fn maintenant(
        &self,
        biblio: &Bibliotheque,
        maintenant: Timestamp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let lignes = recentes(biblio.lignes(), maintenant, |sujet| {
            self.attend_en_haut(sujet, cx)
        });
        if lignes.is_empty() {
            return None;
        }
        let couleurs = cx.theme().colors;
        let lignes: Vec<AnyElement> = (lignes.iter())
            .map(|ligne| self.ligne_recente(ligne, maintenant, window, cx))
            .collect();
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(space::XS)
                .pb(space::LG)
                .child(titre_de_partie("Now", &couleurs))
                .children(lignes)
                .into_any_element(),
        )
    }

    /// Il a sa place dans « Now » : pas encore ouvert, ou tout juste.
    fn attend_en_haut(&self, sujet: &Sujet, cx: &Context<Self>) -> bool {
        self.est_nouveau(sujet, cx) || self.juste_ouverts.contains(&sujet.cle)
    }

    /// Ce qu'on vient d'ouvrir quitte « Now » quand on passe à autre chose, et que la souris n'est plus sur
    /// la liste.
    pub(super) fn laisser_partir_d_en_haut(&mut self, window: &Window) {
        if !systeme::la_souris_est_a_gauche(window, LARGEUR) {
            let ouvert = self.ouvert.as_ref();
            self.juste_ouverts.retain(|cle| Some(cle) == ouvert);
        }
    }

    /// Une ligne de « Now », et sous un chantier ce qui y attend.
    fn ligne_recente(
        &self,
        ligne: &Ligne,
        maintenant: Timestamp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (montres, replies) = en_attente(ligne, |sujet| self.attend_en_haut(sujet, cx));
        let Some(chantier) = ligne.chantier.filter(|_| !montres.is_empty()) else {
            return self.ligne_du_haut(ligne, &[], maintenant, cx);
        };
        let attente = [&montres[..], &replies[..]].concat();
        let mut lignes = vec![self.ligne_du_haut(ligne, &attente, maintenant, cx)];
        for sujet in montres {
            lignes.push(self.ligne_en_attente(sujet, chantier, maintenant, cx));
        }
        if !replies.is_empty() {
            let cle = cle_du_rayon(chantier);
            let id = SharedString::from(format!("liste.suite.{cle}"));
            let pli = Pli::Attente(cle);
            let bouton = self.bouton_de_suite(
                id.clone(),
                format!("{} more", replies.len()),
                &replies,
                MARGE + glyph::LG + space::MD,
                pli.clone(),
                cx,
            );
            let signale = self.combien_de_nouveaux(&replies, cx) > 0 && !self.plis.est_ouvert(&pli);
            let couleurs = cx.theme().colors;
            let bouton = div()
                .relative()
                .flex_none()
                .pl(RETRAIT)
                .child(bouton)
                .children(signale.then(|| rond(RETRAIT + ROND, ROND_D_UNE_LIGNE, &couleurs)));
            lignes.push(bouton.into_any_element());
            let suite = |cx: &mut Context<Self>| -> Vec<AnyElement> {
                (replies.iter())
                    .map(|sujet| self.ligne_en_attente(sujet, chantier, maintenant, cx))
                    .collect()
            };
            lignes.extend(self.suite(id, &pli, suite, window, cx));
        }
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(space::ROW_GAP)
            .children(lignes)
            .into_any_element()
    }

    /// Un sujet qui attend sous son chantier. Un clic l'ouvre.
    fn ligne_en_attente(
        &self,
        sujet: &Sujet,
        chantier: &str,
        maintenant: Timestamp,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let nouveau = self.est_nouveau(sujet, cx);
        let id = SharedString::from(format!("liste.attente.{}", sujet.cle));
        let cle = sujet.cle.clone();
        let rangee = ListRow::new(id.clone(), nom_court(&sujet.nom, chantier))
            .announce(format!("{}, {chantier}", sujet.nom))
            .metrics(RowMetrics {
                padding_left: MARGE,
                ..mesures_d_un_sujet()
            })
            .quiet(true)
            .leading(signe_de_la_ligne(sujet.sorte(), &id, nouveau, &couleurs))
            .trailing(temps::court(sujet.date(), maintenant))
            .unread(nouveau)
            .selected(self.est_choisi(sujet))
            .on_click(cx.listener(move |this, _, _, cx| this.ouvrir_sujet(&cle, cx)));
        div()
            .relative()
            .flex_none()
            .pl(RETRAIT)
            .group(id)
            .child(rangee)
            .children(nouveau.then(|| rond(RETRAIT + ROND, ROND_D_UNE_LIGNE, &couleurs)))
            .into_any_element()
    }

    /// Un chantier, ou un sujet seul : son nom, puis ce qu'il y a à regarder. `attente` : ce qui a sa propre
    /// ligne en dessous.
    fn ligne_du_haut(
        &self,
        ligne: &Ligne,
        attente: &[&Sujet],
        maintenant: Timestamp,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let sujet = ligne.premier();
        // Chaque ligne d'en dessous a son rond, et se montre choisie elle-même.
        let nouveau = attente.is_empty() && self.est_nouveau(sujet, cx);
        let choisi = self.est_choisi(sujet) && !attente.iter().any(|autre| autre.cle == sujet.cle);
        let id = SharedString::from(format!("liste.maintenant.{}", sujet.cle));
        let age = temps::court(sujet.date(), maintenant);
        let Detail {
            quoi,
            entier,
            suite,
        } = match self.combien_de_nouveaux(attente, cx) {
            0 => detail(ligne),
            combien => {
                let quoi = format!("{combien} to open");
                Detail {
                    entier: quoi.clone(),
                    quoi,
                    suite: None,
                }
            }
        };
        let suite = suite.map(|suite| format!(" · {suite}"));
        let dit = format!("{entier}{}", suite.as_deref().unwrap_or_default());
        // Le signe et l'âge vont avec le nom, pas entre les deux lignes.
        let en_haut = |dedans: AnyElement| {
            div()
                .h(HAUTEUR)
                .child(div().h(row::TITLE_LINE).flex().items_center().child(dedans))
        };
        let ordinaires = RowMetrics::of(ControlSize::Medium);
        let cle = sujet.cle.clone();
        let rangee = ListRow::new(id.clone(), ligne.nom().to_string())
            .announce(format!("{}, {dit}", ligne.nom()))
            .metrics(RowMetrics {
                padding_left: MARGE,
                padding_right: space::MD,
                kind: RowType {
                    title_weight: FontWeight::MEDIUM,
                    second: text::SMALL,
                    ..ordinaires.kind
                },
                ..ordinaires
            })
            .leading(en_haut(signe_de_la_ligne(
                sujet.sorte(),
                &id,
                nouveau,
                &couleurs,
            )))
            .subtitle(dit)
            // Un nom trop long se coupe ; ce qu'on y demande reste entier.
            .second_line(
                div()
                    .flex()
                    .min_w_0()
                    .child(div().min_w_0().truncate().child(quoi))
                    .children(suite.map(|suite| div().flex_none().child(suite))),
            )
            .value(age.clone())
            .accessory(en_haut(age.into_any_element()))
            .selected(choisi)
            .on_click(cx.listener(move |this, _, _, cx| this.ouvrir_sujet(&cle, cx)));
        div()
            .relative()
            .flex_none()
            .group(id)
            .child(rangee)
            .children(nouveau.then(|| rond(ROND, ROND_EN_HAUT, &couleurs)))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bibliotheque;

    #[test]
    fn la_seconde_ligne_dit_quoi_regarder_et_ce_qu_on_demande() {
        let racine = tempfile::tempdir().unwrap();
        let livrer = |sujet: &str, heure: u32, chantier: &str, regarder: &[&str]| {
            let depot = (racine.path().join(bibliotheque::cle(sujet)))
                .join(format!("2026-12-24-{heure:02}00-agent"));
            std::fs::create_dir_all(&depot).unwrap();
            let json = serde_json::json!({
                "sujet": sujet, "fil": "Agent", "dossier": "Combat", "chantier": chantier,
                "a_regarder": regarder, "date": format!("2026-12-24T{heure:02}:00:00Z"),
                "vues": [{ "vue": "page", "adresse": "https://exemple.fr" }],
            });
            std::fs::write(depot.join("depot.json"), json.to_string()).unwrap();
        };
        livrer("Essai 1", 1, "Les moissons", &[]);
        livrer("Essai 2", 2, "Les moissons", &["Le début ?"]);
        livrer("Essai 2", 3, "", &["Le début."]);
        livrer("La pêche", 4, "", &["Trop long ?", "Le bruit.", "Encore ?"]);
        livrer("La pêche", 5, "", &["Trop long ?", "Le bruit.", "Encore ?"]);
        let details = || {
            let biblio = bibliotheque::lire(racine.path());
            Vec::from_iter(biblio.lignes().iter().map(detail))
        };
        let dit = |quoi: &str, suite: Option<&str>| Detail {
            quoi: quoi.to_string(),
            entier: quoi.to_string(),
            suite: suite.map(String::from),
        };
        assert_eq!(
            details(),
            [
                dit("Combat", Some("2 questions for you")),
                dit("Essai 2", Some("version 2")),
            ]
        );
        // Une note y répond : il n'y a plus de question. Seul, un sujet ne dit pas sa version.
        let biblio = bibliotheque::lire(racine.path());
        let sujet = biblio.sujet("la-peche").unwrap();
        crate::retours::d_essai(
            &sujet.dossier,
            &sujet.depots[0].cle,
            crate::depot::Genre::Page,
            crate::retours::Avis::AReprendre,
            "Oui.",
            "2026-12-24T22:00:00Z",
        );
        assert_eq!(details()[0], dit("Combat", None));
        // Sous son chantier, un sujet n'en redit pas le nom. On l'annonce en entier.
        livrer("Les moissons : été", 6, "Les moissons", &[]);
        let attendu = Detail {
            quoi: "Été".to_string(),
            entier: "Les moissons : été".to_string(),
            suite: None,
        };
        assert_eq!(details()[0], attendu);
    }
}
