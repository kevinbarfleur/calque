//! « Now », en haut de la liste : les chantiers qui bougent, cinq au plus (`chantiers::recentes`). Chacun dit
//! le sujet à regarder, et un clic l'ouvre. Le reste de la liste ne bouge pas.

use super::Fenetre;
use super::accueil::{compter, questions};
use super::rayons::signe_de_la_ligne;
use crate::bibliotheque::{Bibliotheque, Sujet};
use crate::chantiers::{Ligne, recentes};
use crate::temps;
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, SharedString, Styled as _, div, px,
};
use jiff::Timestamp;
use ui::list_row::{RowMetrics, RowType};
use ui::theme::Colors;
use ui::tokens::{dot, radius, row, space, text};
use ui::{ActiveTheme as _, ControlSize, ListRow, Status};

/// Les deux lignes de texte : le nom, un point, ce qu'il y a à regarder.
const HAUTEUR: Pixels = px(34.);
/// Avant le signe : la place du rond bleu.
const MARGE: Pixels = px(16.);
/// Où est le rond : au milieu de cette marge, et de la première ligne.
const ROND: (Pixels, Pixels) = (px(4.), px(10.));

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

/// Sous le nom d'un chantier : le sujet à regarder, ou le dossier s'il n'y en a qu'un. Puis ce qu'il
/// demande, sinon sa version.
fn detail(ligne: &Ligne) -> (String, Option<String>) {
    let sujet = ligne.premier();
    let quoi = match ligne.chantier {
        Some(_) => &sujet.nom,
        None => ligne.rayon.unwrap_or("No folder"),
    };
    let suite = match (questions_en_attente(sujet), sujet.depots.len()) {
        (0, versions) if ligne.chantier.is_some() && versions > 1 => {
            Some(format!("version {versions}"))
        }
        (0, _) => None,
        (combien, _) => Some(compter(combien, "question for you", "questions for you")),
    };
    (quoi.to_string(), suite)
}

impl Fenetre {
    /// Rien de récent : la partie ne s'affiche pas.
    pub(super) fn maintenant(
        &self,
        biblio: &Bibliotheque,
        maintenant: Timestamp,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let lignes = recentes(biblio.lignes(), maintenant);
        if lignes.is_empty() {
            return None;
        }
        let couleurs = cx.theme().colors;
        let lignes: Vec<AnyElement> = (lignes.iter())
            .map(|ligne| self.ligne_recente(ligne, maintenant, cx))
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

    fn ligne_recente(
        &self,
        ligne: &Ligne,
        maintenant: Timestamp,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let sujet = ligne.premier();
        let nouveau = self.est_nouveau(sujet, cx);
        let id = SharedString::from(format!("liste.maintenant.{}", sujet.cle));
        let age = temps::court(sujet.date(), maintenant);
        let (quoi, suite) = detail(ligne);
        let suite = suite.map(|suite| format!(" · {suite}"));
        let dit = format!("{quoi}{}", suite.as_deref().unwrap_or_default());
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
            .selected(self.est_choisi(sujet))
            .on_click(cx.listener(move |this, _, _, cx| this.ouvrir_sujet(&cle, cx)));
        let rond = nouveau.then(|| {
            div()
                .absolute()
                .left(ROND.0)
                .top(ROND.1)
                .size(dot::LARGE)
                .rounded(radius::PILL)
                .bg(couleurs.hue(Status::Progress).solid)
        });
        div()
            .relative()
            .flex_none()
            .group(id)
            .child(rangee)
            .children(rond)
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
        let dit = |quoi: &str, suite: Option<&str>| (quoi.to_string(), suite.map(String::from));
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
    }
}
