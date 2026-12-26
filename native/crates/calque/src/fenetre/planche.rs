//! Les images : une grande planche où l'on se déplace, et les vignettes des autres en dessous.
//!
//! La molette zoome sous le curseur, le bouton gauche déplace, un double clic revient à l'image
//! entière. Sur une carte, les lieux du dépôt se posent à leur place ; un clic dit ce qu'ils sont, et
//! la légende cache ou montre chaque sorte.

use super::{Fenetre, Montre};
use crate::bibliotheque::VueMontree;
use crate::depot::{Element, Genre, Lieu, Repere};
use crate::images::{Lecture, Tailles};
use crate::jeu::Jeu;
use crate::lien::Position;
use crate::retours::{Endroit, Etape, Ou};
use gpui_kit::accesskit::Role;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Bounds, Context, Corners, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, ObjectFit, ParentElement as _, PathBuilder,
    Pixels, Point, Rgba, ScrollEvent, SharedString, Size, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, Window, canvas, div, img, point, px, rgb, size,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ui::tokens::{radius, space, text};
use ui::{ActiveTheme as _, Button, Elevate as _, Elevation, IconButton, IconName};

/// Le vide laissé autour d'une image montrée entière.
const MARGE: f32 = 20.;
/// Le plus grand zoom : un pixel de l'image en couvre huit.
const ZOOM_MAX: f32 = 8.;
const VIGNETTE: (Pixels, Pixels) = (px(120.), px(72.));
const POINT: f32 = 14.;
/// Les couleurs des sortes de lieux qui n'en demandent pas.
const TEINTES: [u32; 8] = [
    0xb3372a, 0x2f7d4f, 0x2b6cb0, 0xb07a17, 0x7b3fa0, 0x8a5226, 0xb23a7c, 0x5b6675,
];

/// Comment une image est regardée : le pixel au centre de la zone, et ce que vaut un pixel de
/// l'image en pixels de la fenêtre. Sur une carte à l'échelle, on le garde en mètres : voir
/// [`Support`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Regard {
    pub centre: [f32; 2],
    pub echelle: f32,
}

/// Un déplacement en cours : où il a commencé, et ce qu'on regardait alors.
pub struct Glisse {
    support: Support,
    depart: Point<Pixels>,
    regard: Regard,
}

/// L'image entière, au milieu de la zone.
fn entiere(image: (u32, u32), zone: Size<Pixels>) -> Regard {
    let (largeur, hauteur) = (image.0.max(1) as f32, image.1.max(1) as f32);
    let place = |cote: Pixels| (cote.as_f32() - 2. * MARGE).max(1.);
    Regard {
        centre: [largeur / 2., hauteur / 2.],
        echelle: (place(zone.width) / largeur)
            .min(place(zone.height) / hauteur)
            // Une petite image n'est pas gonflée.
            .min(1.),
    }
}

/// Zoome en gardant sous le curseur le même endroit de l'image. `sous` est compté depuis le centre
/// de la zone.
fn zoomer(
    regard: Regard,
    facteur: f32,
    sous: Point<Pixels>,
    image: (u32, u32),
    zone: Size<Pixels>,
) -> Regard {
    let plancher = entiere(image, zone).echelle;
    let echelle = (regard.echelle * facteur).clamp(plancher, ZOOM_MAX.max(plancher));
    let (x, y) = (sous.x.as_f32(), sous.y.as_f32());
    let ecart = 1. / regard.echelle - 1. / echelle;
    borner(
        Regard {
            centre: [regard.centre[0] + x * ecart, regard.centre[1] + y * ecart],
            echelle,
        },
        image,
        zone,
    )
}

/// Garde l'image dans la zone : on ne peut pas la perdre en la poussant.
fn borner(regard: Regard, image: (u32, u32), zone: Size<Pixels>) -> Regard {
    let axe = |centre: f32, cote: u32, zone: Pixels| {
        let cote = cote as f32;
        let vu = zone.as_f32() / regard.echelle;
        if vu >= cote {
            cote / 2.
        } else {
            let marge = MARGE / regard.echelle;
            centre.clamp(vu / 2. - marge, cote - vu / 2. + marge)
        }
    };
    Regard {
        centre: [
            axe(regard.centre[0], image.0, zone.width),
            axe(regard.centre[1], image.1, zone.height),
        ],
        echelle: regard.echelle,
    }
}

/// Où tombe un pixel de l'image, depuis le coin de la zone.
fn sur_la_zone(regard: Regard, pixel: [f32; 2], zone: Size<Pixels>) -> [f32; 2] {
    [
        zone.width.as_f32() / 2. + (pixel[0] - regard.centre[0]) * regard.echelle,
        zone.height.as_f32() / 2. + (pixel[1] - regard.centre[1]) * regard.echelle,
    ]
}

/// Une sorte de lieux présente sur une image.
#[derive(Clone, Debug, PartialEq)]
struct SortePosee {
    nom: String,
    couleur: Hsla,
    nombre: usize,
}

/// Les sortes de lieux d'une image : dans l'ordre demandé par le dépôt, puis dans celui des lieux.
fn sortes(element: &Element) -> Vec<SortePosee> {
    let mut sortes: Vec<SortePosee> = Vec::new();
    let demandees = element.sortes.iter().map(|sorte| sorte.nom.as_str());
    let posees = element.lieux.iter().map(|lieu| lieu.sorte.as_str());
    for nom in demandees.chain(posees) {
        if nom.is_empty() || sortes.iter().any(|sorte| sorte.nom == nom) {
            continue;
        }
        let couleur = element
            .sortes
            .iter()
            .find(|sorte| sorte.nom == nom)
            .and_then(|sorte| Rgba::try_from(sorte.couleur.as_deref()?).ok())
            .unwrap_or_else(|| rgb(TEINTES[sortes.len() % TEINTES.len()]));
        let nombre = element
            .lieux
            .iter()
            .filter(|lieu| lieu.sorte == nom)
            .count();
        sortes.push(SortePosee {
            nom: nom.to_string(),
            couleur: couleur.into(),
            nombre,
        });
    }
    sortes.retain(|sorte| sorte.nombre > 0);
    sortes
}

/// Une image et son échelle : de quoi garder un regard d'un étage à l'autre.
///
/// Les étages d'une carte partagent le même regard, tenu en mètres : on change d'étage sans perdre
/// l'endroit qu'on regarde, même si leurs images n'ont ni la même taille ni la même échelle. Une
/// image sans échelle a son regard à elle, tenu en pixels.
#[derive(Clone, Debug)]
pub(super) struct Support {
    cle: PathBuf,
    image: (u32, u32),
    repere: Option<Repere>,
}

impl Support {
    fn new(vue: VueMontree, chemin: &Path, element: &Element, image: (u32, u32)) -> Self {
        let repere = element
            .repere
            .filter(|repere| vue.genre == Genre::Carte && repere.est_bon());
        Self {
            cle: if repere.is_some() {
                vue.depot.dossier.join("en metres")
            } else {
                chemin.to_path_buf()
            },
            image,
            repere,
        }
    }

    /// Le regard gardé, en pixels de cette image. `None` si on la regarde entière.
    fn regard(&self, gardes: &HashMap<PathBuf, Regard>, zone: Size<Pixels>) -> Option<Regard> {
        let garde = *gardes.get(&self.cle)?;
        let regard = match &self.repere {
            None => garde,
            Some(repere) => {
                let [x, z] = garde.centre.map(f64::from);
                let [colonne, ligne] = repere.vers_pixel(x, z)?;
                Regard {
                    centre: [colonne as f32, ligne as f32],
                    // Un étage plus petit se montre au moins entier.
                    echelle: (garde.echelle * repere.pas[0].abs() as f32)
                        .max(entiere(self.image, zone).echelle),
                }
            }
        };
        Some(borner(regard, self.image, zone))
    }

    fn garder(&self, gardes: &mut HashMap<PathBuf, Regard>, regard: Regard) {
        let garde = match &self.repere {
            None => regard,
            Some(repere) => {
                let [x, z] = repere.vers_metres(regard.centre.map(f64::from));
                Regard {
                    centre: [x as f32, z as f32],
                    echelle: regard.echelle / repere.pas[0].abs() as f32,
                }
            }
        };
        gardes.insert(self.cle.clone(), garde);
    }
}

/// Un lieu prêt à se dessiner : son rang, sa place dans la zone, et la largeur de son nom.
#[derive(Clone, Copy, Debug)]
struct Pose {
    rang: usize,
    x: f32,
    y: f32,
    largeur: f32,
}

/// Les noms qui se montrent sans rien couvrir : ni un autre nom, ni un autre lieu. Chacun se met à
/// droite de son lieu, ou à gauche s'il n'y a de la place que là. Le lieu choisi passe d'abord, et
/// montre toujours son nom. Rend le rang de chaque nom montré, et s'il est à droite.
fn noms_visibles(poses: &[Pose], choisi: Option<usize>) -> Vec<(usize, bool)> {
    const MOITIE: f32 = 10.;
    let boite = |pose: &Pose, a_droite: bool| {
        let bord = POINT / 2. + 4.;
        let (gauche, droite) = if a_droite {
            (pose.x + bord, pose.x + bord + pose.largeur)
        } else {
            (pose.x - bord - pose.largeur, pose.x - bord)
        };
        [gauche, pose.y - MOITIE, droite, pose.y + MOITIE]
    };
    let se_couvrent =
        |a: &[f32; 4], b: &[f32; 4]| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
    let ronds: Vec<(usize, [f32; 4])> = poses
        .iter()
        .map(|pose| {
            let r = POINT / 2.;
            (pose.rang, [pose.x - r, pose.y - r, pose.x + r, pose.y + r])
        })
        .collect();
    let mut places: Vec<[f32; 4]> = Vec::new();
    let mut visibles = Vec::new();
    let est_choisi = |pose: &&Pose| Some(pose.rang) == choisi;
    let ordre = poses
        .iter()
        .filter(est_choisi)
        .chain(poses.iter().filter(|pose| !est_choisi(pose)));
    for pose in ordre {
        let libre = |a_droite: &bool| {
            let boite = boite(pose, *a_droite);
            !places.iter().any(|autre| se_couvrent(&boite, autre))
                && !ronds
                    .iter()
                    .any(|(rang, rond)| *rang != pose.rang && se_couvrent(&boite, rond))
        };
        let cote = [true, false].into_iter().find(libre);
        if let Some(a_droite) = cote.or_else(|| est_choisi(&pose).then_some(true)) {
            places.push(boite(pose, a_droite));
            visibles.push((pose.rang, a_droite));
        }
    }
    visibles
}

impl Fenetre {
    /// La planche de l'élément montré, et les vignettes s'il y en a plusieurs.
    pub(super) fn vue_planche(
        &mut self,
        montre: &Montre,
        vue: VueMontree,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let element = &vue.elements[montre.rang];
        let planche = match &element.fichier {
            None => self.note("Ce dépôt ne dit pas quelle image montrer.", None, cx),
            Some(fichier) => {
                let chemin = vue.depot.chemin(fichier);
                match self.image(&chemin, cx) {
                    Lecture::EnCours => self.note("Lecture de l'image…", None, cx),
                    Lecture::Ratee(erreur) => self.note(
                        format!("« {fichier} » ne peut pas être montré."),
                        Some(erreur),
                        cx,
                    ),
                    Lecture::Prete(tailles) => {
                        self.planche(montre, vue, &chemin, element, &tailles, cx)
                    }
                }
            }
        };
        let vignettes =
            (vue.elements.len() > 1).then(|| self.vignettes(vue, montre.rang, window, cx));
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(planche)
            .children(vignettes)
            .into_any_element()
    }

    fn planche(
        &mut self,
        montre: &Montre,
        vue: VueMontree,
        chemin: &Path,
        element: &Element,
        tailles: &Arc<Tailles>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let dimensions = (tailles.largeur, tailles.hauteur);
        let support = Support::new(vue, chemin, element, dimensions);
        let zone = self.zone.clone();
        let place = self.zone.get();
        let regard = place.map(|place| self.regard(&support, place.size));
        let gardes: HashMap<PathBuf, Regard> = self
            .regards
            .get_key_value(&support.cle)
            .map(|(cle, regard)| (cle.clone(), *regard))
            .into_iter()
            .collect();
        let a_peindre = support.clone();
        let tailles = tailles.clone();
        let toile = canvas(
            move |place, window, _| {
                // La zone n'est connue qu'une fois dessinée : les lieux se posent à l'image suivante.
                if zone.replace(Some(place)) != Some(place) {
                    window.request_animation_frame();
                }
            },
            move |place, (), window, _| {
                let regard = a_peindre
                    .regard(&gardes, place.size)
                    .unwrap_or_else(|| entiere(dimensions, place.size));
                let coin = sur_la_zone(regard, [0., 0.], place.size);
                let ou = Bounds {
                    origin: place.origin + point(px(coin[0]), px(coin[1])),
                    size: size(
                        px(dimensions.0 as f32 * regard.echelle),
                        px(dimensions.1 as f32 * regard.echelle),
                    ),
                };
                let version = tailles.pour(regard.echelle * window.scale_factor());
                if let Err(erreur) =
                    window.paint_image(ou, ou, Corners::default(), version.clone(), 0, false)
                {
                    log::warn!("l'image ne s'est pas dessinée : {erreur:#}");
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full();
        let sujet = montre.sujet.cle.as_str();
        let sortes = sortes(element);
        let lieux = match (place, regard) {
            (Some(place), Some(regard)) => {
                self.lieux(sujet, chemin, element, &sortes, regard, place.size, cx)
            }
            _ => Vec::new(),
        };
        let choisi = self
            .lieu
            .as_ref()
            .filter(|(image, _)| image == chemin)
            .and_then(|(_, rang)| element.lieux.get(*rang).cloned());
        let legende = (sortes.len() > 1).then(|| self.legende(sujet, &sortes, cx));
        let commandes =
            regard.map(|regard| self.commandes_de_zoom(montre, vue, &support, regard, cx));
        let joueur = match (place, regard) {
            (Some(place), Some(regard)) => self
                .joueur_sur(montre, element)
                .and_then(|position| self.marque_du_joueur(position, &support, regard, place.size)),
            _ => None,
        };
        let glisse = self
            .glisse
            .as_ref()
            .is_some_and(|glisse| glisse.support.cle == support.cle);
        let pour_presser = support.clone();
        let pour_zoomer = support;
        let titre = (!element.titre.is_empty() || !element.texte.is_empty()).then(|| {
            div()
                .absolute()
                .top(space::LG)
                .left(space::LG)
                .max_w(px(560.))
                .occlude()
                .px(space::LG)
                .py(space::MD)
                .rounded(radius::CARD)
                .elevated(Elevation::Floating, &couleurs)
                .flex()
                .flex_col()
                .gap(space::HAIR)
                .when(!element.titre.is_empty(), |plaque| {
                    plaque.child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(element.titre.clone()),
                    )
                })
                .when(!element.texte.is_empty(), |plaque| {
                    plaque.child(
                        div()
                            .text_color(couleurs.text_secondary)
                            .child(element.texte.clone()),
                    )
                })
        });
        div()
            .id("planche")
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .bg(couleurs.wash(0.04))
            .map(|planche| {
                if glisse {
                    planche.cursor_grabbing()
                } else {
                    planche.cursor_grab()
                }
            })
            .child(toile)
            .on_scroll(
                cx.listener(move |this, evenement: &ScrollEvent, window, cx| {
                    let pixels = evenement.delta.pixel_delta(window.line_height()).y.as_f32();
                    this.zoomer(
                        &pour_zoomer,
                        (pixels * 0.0035).exp(),
                        Some(evenement.position),
                        cx,
                    );
                    cx.stop_propagation();
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, evenement: &MouseDownEvent, window, cx| {
                    window.focus(&this.focus.clone(), cx);
                    this.lieu = None;
                    if evenement.click_count == 2 {
                        this.regards.remove(&pour_presser.cle);
                        this.glisse = None;
                    } else if let Some(place) = this.zone.get() {
                        this.glisse = Some(Glisse {
                            support: pour_presser.clone(),
                            depart: evenement.position,
                            regard: this.regard(&pour_presser, place.size),
                        });
                    }
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, evenement: &MouseMoveEvent, _, cx| {
                let Some(glisse) = &this.glisse else { return };
                if evenement.pressed_button != Some(MouseButton::Left) {
                    this.glisse = None;
                    cx.notify();
                    return;
                }
                let Some(place) = this.zone.get() else { return };
                let ecart = evenement.position - glisse.depart;
                let regard = Regard {
                    centre: [
                        glisse.regard.centre[0] - ecart.x.as_f32() / glisse.regard.echelle,
                        glisse.regard.centre[1] - ecart.y.as_f32() / glisse.regard.echelle,
                    ],
                    echelle: glisse.regard.echelle,
                };
                let regard = borner(regard, glisse.support.image, place.size);
                glisse.support.garder(&mut this.regards, regard);
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.glisse = None;
                    cx.notify();
                }),
            )
            .children(lieux)
            .children(joueur)
            .children(titre)
            .children(legende)
            .children(choisi.map(|lieu| self.fiche_du_lieu(montre, element, &lieu, &sortes, cx)))
            .children(commandes)
            .into_any_element()
    }

    /// Comment l'image est regardée en ce moment.
    fn regard(&self, support: &Support, zone: Size<Pixels>) -> Regard {
        support
            .regard(&self.regards, zone)
            .unwrap_or_else(|| entiere(support.image, zone))
    }

    fn zoomer(
        &mut self,
        support: &Support,
        facteur: f32,
        sous: Option<Point<Pixels>>,
        cx: &mut Context<Self>,
    ) {
        let Some(place) = self.zone.get() else { return };
        let regard = self.regard(support, place.size);
        let sous = sous.map_or(point(px(0.), px(0.)), |sous| sous - place.center());
        let regard = zoomer(regard, facteur, sous, support.image, place.size);
        support.garder(&mut self.regards, regard);
        cx.notify();
    }

    /// Le jeu du sujet ouvert, s'il tourne.
    fn jeu_de(&self, sujet: &str) -> Option<&Jeu> {
        self.jeu.as_ref().filter(|jeu| jeu.cible.sujet == sujet)
    }

    /// Où est le joueur, si le jeu le sait.
    fn joueur(&self, sujet: &str) -> Option<Position> {
        self.jeu_de(sujet)?.position()
    }

    /// Le joueur, s'il est à l'étage montré.
    fn joueur_sur(&self, montre: &Montre, etage: &Element) -> Option<Position> {
        self.joueur(&montre.sujet.cle)
            .filter(|joueur| est_a_l_etage(joueur, etage))
    }

    /// Le joueur, et l'étage de la carte où il est.
    fn joueur_et_etage(&self, sujet: &str, carte: VueMontree) -> Option<(Position, usize)> {
        let joueur = self.joueur(sujet)?;
        let taille = |etage: &Element| {
            image::image_dimensions(carte.depot.chemin(etage.fichier.as_ref()?)).ok()
        };
        let rang = etage_du_joueur(&joueur, carte.elements, taille)?;
        Some((joueur, rang))
    }

    /// Lit d'avance l'étage où est le joueur : passer du niveau à la carte n'attend pas.
    pub(super) fn preparer_la_carte(&mut self, cx: &mut Context<Self>) {
        let biblio = self.biblio.clone();
        let etage = self.montre(&biblio).and_then(|montre| {
            let carte = montre.carte()?;
            let (_, rang) = self.joueur_et_etage(&montre.sujet.cle, carte)?;
            Some(carte.depot.chemin(carte.elements[rang].fichier.as_ref()?))
        });
        if let Some(etage) = etage {
            self.image(&etage, cx);
        }
    }

    /// Où est le joueur, avec le lieu de la carte à côté de lui, ou ce que le jeu en dit : de quoi le
    /// répéter dans un avis.
    pub(super) fn endroit(&self, montre: &Montre) -> Option<Ou> {
        let jeu = self.jeu_de(&montre.sujet.cle)?;
        let ici = jeu.mots();
        let Some(joueur) = jeu.position() else {
            return (!ici.is_empty()).then_some(Ou::Jeu(Etape { ici }));
        };
        let pres_de = montre
            .carte()
            .and_then(|carte| lieu_a_cote(&joueur, carte.elements))
            .unwrap_or_default();
        let au_decimetre = |metres: f64| (metres * 10.).round() / 10.;
        let en_3d = !joueur.plat;
        Some(Ou::Niveau(Endroit {
            x: au_decimetre(joueur.x),
            y: au_decimetre(if en_3d { joueur.y } else { joueur.z }),
            z: en_3d.then(|| au_decimetre(joueur.z)),
            cap: en_3d.then(|| joueur.cap.round()),
            pres_de: pres_de.to_string(),
            ici,
        }))
    }

    /// Montre la carte là où est le joueur : son étage, et lui au milieu si on regardait de près.
    pub(super) fn suivre_le_joueur(&mut self, sujet: &str, vue: VueMontree) {
        let Some((joueur, rang)) = self.joueur_et_etage(sujet, vue) else {
            return;
        };
        self.rangs.insert((sujet.to_string(), vue.genre), rang);
        if let Some(regard) = self.regards.get_mut(&vue.depot.dossier.join("en metres")) {
            regard.centre = [joueur.x as f32, joueur.z as f32];
        }
    }

    /// Un rond bleu là où est le joueur, avec une pointe dans la direction de son regard s'il en a un.
    fn marque_du_joueur(
        &self,
        joueur: Position,
        support: &Support,
        regard: Regard,
        zone: Size<Pixels>,
    ) -> Option<AnyElement> {
        const COTE: f32 = 56.;
        let bleu: Hsla = rgb(0x1f7ae0).into();
        let pixel = support.repere.as_ref()?.vers_pixel(joueur.x, joueur.z)?;
        let [x, y] = sur_la_zone(regard, pixel.map(|cote| cote as f32), zone);
        let cap = (joueur.cap as f32).to_radians();
        let sans_regard = joueur.plat;
        let marque = canvas(
            |_, _, _| {},
            move |place, (), window, _| {
                let centre = place.center();
                // Un cap de zéro regarde vers le haut de la carte.
                let vers = |angle: f32, loin: f32| {
                    centre + point(px(angle.sin() * loin), px(-angle.cos() * loin))
                };
                let mut regard = PathBuilder::fill();
                regard.move_to(centre);
                for pas in 0..=8 {
                    regard.line_to(vers(cap + (pas as f32 / 8. - 0.5) * 1.1, COTE / 2.));
                }
                regard.close();
                if let Ok(regard) = regard.build()
                    && !sans_regard
                {
                    window.paint_path(regard, bleu.opacity(0.35));
                }
                for (rayon, couleur) in [(10., gpui_kit::white()), (7.5, bleu)] {
                    let rond = Bounds::centered_at(centre, size(px(2. * rayon), px(2. * rayon)));
                    window.paint_quad(gpui_kit::fill(rond, couleur).corner_radii(px(rayon)));
                }
            },
        )
        .size_full();
        Some(
            div()
                .id("joueur")
                .role(Role::Image)
                .aria_label("Tu es ici")
                .absolute()
                .left(px(x - COTE / 2.))
                .top(px(y - COTE / 2.))
                .size(px(COTE))
                .child(marque)
                .into_any_element(),
        )
    }

    fn est_cachee(&self, sujet: &str, sorte: &str) -> bool {
        // Peu de sortes sont cachées à la fois : une recherche simple suffit.
        self.sortes_cachees
            .iter()
            .any(|(autre, cachee)| autre == sujet && cachee == sorte)
    }

    /// Les lieux de l'image, chacun à sa place, et leurs noms tant qu'ils tiennent.
    #[allow(clippy::too_many_arguments)]
    fn lieux(
        &self,
        sujet: &str,
        chemin: &Path,
        element: &Element,
        sortes: &[SortePosee],
        regard: Regard,
        zone: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let couleurs = cx.theme().colors;
        let choisi = self
            .lieu
            .as_ref()
            .filter(|(image, _)| image == chemin)
            .map(|(_, rang)| *rang);
        let poses: Vec<Pose> = element
            .lieux
            .iter()
            .enumerate()
            .filter(|(_, lieu)| !self.est_cachee(sujet, &lieu.sorte))
            .filter_map(|(rang, lieu)| {
                let [x, y] = lieu.sur_image(element.repere.as_ref())?;
                let [x, y] = sur_la_zone(regard, [x as f32, y as f32], zone);
                Some(Pose {
                    rang,
                    x,
                    y,
                    // Une largeur à peu près : elle ne sert qu'à éviter que deux noms se couvrent.
                    largeur: lieu.nom.chars().count() as f32 * 6.6 + 16.,
                })
            })
            .collect();
        let visibles = noms_visibles(&poses, choisi);
        poses
            .iter()
            .flat_map(|&Pose { rang, x, y, .. }| {
                let ici = Some(rang) == choisi;
                let nom: SharedString = element.lieux[rang].nom.clone().into();
                let chemin = chemin.to_path_buf();
                let teinte = sortes
                    .iter()
                    .find(|sorte| sorte.nom == element.lieux[rang].sorte)
                    .map_or(couleurs.stage.link, |sorte| sorte.couleur);
                let nom_montre = visibles
                    .iter()
                    .find(|(autre, _)| *autre == rang && !nom.is_empty())
                    .map(|(_, a_droite)| *a_droite);
                let cote = if ici { POINT + 6. } else { POINT };
                let rond = div()
                    .id(("lieu", rang))
                    .role(Role::Button)
                    .aria_label(nom.clone())
                    .absolute()
                    .left(px(x - cote / 2.))
                    .top(px(y - cote / 2.))
                    .size(px(cote))
                    .rounded_full()
                    .bg(teinte)
                    .border_2()
                    .border_color(gpui_kit::white())
                    .shadow_sm()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .when(nom_montre.is_none() && !nom.is_empty(), |rond| {
                        rond.tooltip(ui::tooltip(nom.clone()))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.lieu = Some((chemin.clone(), rang));
                        cx.notify();
                    }))
                    .into_any_element();
                let plaque = nom_montre.map(|a_droite| {
                    let bord = POINT / 2. + 4.;
                    div()
                        .absolute()
                        .map(|plaque| {
                            if a_droite {
                                plaque.left(px(x + bord))
                            } else {
                                plaque.right(zone.width - px(x - bord))
                            }
                        })
                        .top(px(y - 10.))
                        .h(px(20.))
                        .px(space::SM)
                        .flex()
                        .items_center()
                        .rounded(radius::CONTROL)
                        .bg(gpui_kit::black().opacity(0.66))
                        .text_size(text::SMALL.0)
                        .line_height(text::SMALL.1)
                        .text_color(gpui_kit::white())
                        .whitespace_nowrap()
                        .child(nom)
                        .into_any_element()
                });
                std::iter::once(rond).chain(plaque)
            })
            .collect()
    }

    /// Les sortes de lieux et leur couleur. Un clic en cache une, un autre la remontre.
    fn legende(&self, sujet: &str, sortes: &[SortePosee], cx: &mut Context<Self>) -> AnyElement {
        let couleurs = cx.theme().colors;
        div()
            .absolute()
            .top(space::LG)
            .right(space::LG)
            .occlude()
            .flex()
            .flex_col()
            .p(space::XS)
            .rounded(radius::CARD)
            .elevated(Elevation::Floating, &couleurs)
            .children(sortes.iter().map(|sorte| {
                let cachee = self.est_cachee(sujet, &sorte.nom);
                let cle = (sujet.to_string(), sorte.nom.clone());
                div()
                    .id(SharedString::from(format!("legende.{}", sorte.nom)))
                    .h(px(26.))
                    .px(space::MD)
                    .flex()
                    .items_center()
                    .gap(space::MD)
                    .rounded(radius::CONTROL)
                    .cursor_pointer()
                    .hover(|ligne| ligne.bg(couleurs.wash(couleurs.state.plate)))
                    .tooltip(ui::tooltip(if cachee { "Montrer" } else { "Cacher" }))
                    .child(
                        div()
                            .flex_none()
                            .size(px(10.))
                            .rounded_full()
                            .border_2()
                            .border_color(sorte.couleur)
                            .when(!cachee, |rond| rond.bg(sorte.couleur)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .when(cachee, |nom| nom.text_color(couleurs.text_tertiary))
                            .child(sorte.nom.clone()),
                    )
                    .child(
                        div()
                            .text_size(text::SMALL.0)
                            .text_color(couleurs.text_tertiary)
                            .child(sorte.nombre.to_string()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.sortes_cachees.remove(&cle) {
                            this.sortes_cachees.insert(cle.clone());
                        }
                        cx.notify();
                    }))
            }))
            .into_any_element()
    }

    /// Ce qu'on sait du lieu choisi.
    fn fiche_du_lieu(
        &self,
        montre: &Montre,
        etage: &Element,
        lieu: &Lieu,
        sortes: &[SortePosee],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let nom = lieu.nom.clone();
        let y_aller = lieu
            .dans_le_niveau(etage)
            .filter(|_| self.peut_y_aller(montre))
            .map(|ou| {
                Button::new("lieu.y-aller", "Y aller")
                    .icon(IconName::Footprints)
                    .on_click(cx.listener(move |this, _, _, cx| this.y_aller(ou, cx)))
            });
        let sorte = sortes
            .iter()
            .find(|sorte| sorte.nom == lieu.sorte)
            .map(|sorte| (sorte.nom.clone(), sorte.couleur));
        let hauteur = lieu.hauteur().map(|y| format!("Hauteur : {} m", nombre(y)));
        div()
            .absolute()
            .bottom(space::LG)
            .left(space::LG)
            .w(px(380.))
            .occlude()
            .p(space::XL)
            .rounded(radius::CARD)
            .elevated(Elevation::Floating, &couleurs)
            .flex()
            .flex_col()
            .gap(space::SM)
            .children(sorte.map(|(nom, couleur)| {
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(couleurs.text_secondary)
                    .child(div().size(px(8.)).rounded_full().bg(couleur))
                    .child(nom)
            }))
            .child(
                div()
                    .text_size(text::LEAD.0)
                    .line_height(text::LEAD.1)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(lieu.nom.clone()),
            )
            .children(
                lieu.texte
                    .split('\n')
                    .map(str::trim)
                    .filter(|ligne| !ligne.is_empty())
                    .map(|ligne| div().child(ligne.to_string())),
            )
            .children(hauteur.map(|hauteur| {
                div()
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(couleurs.text_secondary)
                    .child(hauteur)
            }))
            .child(
                div()
                    .flex()
                    .gap(space::SM)
                    .pt(space::XS)
                    .children(y_aller)
                    .child(
                        Button::new("lieu.en-parler", "En parler dans ton avis")
                            .icon(IconName::MessageSquare)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.ajouter_au_brouillon(&format!("{nom} : "), window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    fn commandes_de_zoom(
        &self,
        montre: &Montre,
        vue: VueMontree,
        support: &Support,
        regard: Regard,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let bouton = |id: &'static str, icone: IconName, nom: &'static str, facteur: f32| {
            let support = support.clone();
            IconButton::new(id, icone, nom).on_click(cx.listener(move |this, _, _, cx| {
                this.zoomer(&support, facteur, None, cx);
            }))
        };
        let entier = support.cle.clone();
        // Où est le joueur se demande : la carte ne bouge pas toute seule sous la souris.
        let ou_suis_je = (vue.genre == Genre::Carte && self.joueur(&montre.sujet.cle).is_some())
            .then(|| {
                IconButton::new("zoom.joueur", IconName::LocateFixed, "Montrer où je suis")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let biblio = this.biblio.clone();
                        if let Some(montre) = this.montre(&biblio)
                            && let Some(carte) = montre.vue
                        {
                            this.suivre_le_joueur(&montre.sujet.cle, carte);
                            cx.notify();
                        }
                    }))
            });
        div()
            .absolute()
            .bottom(space::LG)
            .right(space::LG)
            .occlude()
            .flex()
            .items_center()
            .gap(space::HAIR)
            .p(space::XS)
            .rounded(radius::CARD)
            .elevated(Elevation::Floating, &couleurs)
            .children(ou_suis_je)
            .child(bouton("zoom.moins", IconName::Minus, "Éloigner", 1. / 1.4))
            .child(
                div()
                    .w(px(48.))
                    .flex()
                    .justify_center()
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(couleurs.text_secondary)
                    .child(format!("{} %", (regard.echelle * 100.).round())),
            )
            .child(bouton("zoom.plus", IconName::Plus, "Approcher", 1.4))
            .child(
                IconButton::new("zoom.entier", IconName::Maximize, "Voir l'image entière")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.regards.remove(&entier);
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    /// Les images de la vue, en petit, sous la planche.
    fn vignettes(
        &mut self,
        vue: VueMontree,
        rang: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let largeur = VIGNETTE.0.as_f32() * window.scale_factor();
        let genre = vue.genre;
        let petites: Vec<AnyElement> =
            vue.elements
                .iter()
                .enumerate()
                .map(|(index, element)| {
                    let image = element.fichier.as_ref().and_then(|fichier| {
                        match self.image(&vue.depot.chemin(fichier), cx) {
                            Lecture::Prete(tailles) => Some(tailles.vignette(largeur).clone()),
                            _ => None,
                        }
                    });
                    let ici = index == rang;
                    let titre = if element.titre.is_empty() {
                        format!("{}", index + 1)
                    } else {
                        element.titre.clone()
                    };
                    div()
                        .id(("vignette", index))
                        .role(Role::Button)
                        .aria_label(titre.clone())
                        .flex_none()
                        .w(VIGNETTE.0)
                        .flex()
                        .flex_col()
                        .gap(space::XS)
                        .cursor_pointer()
                        .child(
                            div()
                                .w_full()
                                .h(VIGNETTE.1)
                                .rounded(radius::CONTROL)
                                .overflow_hidden()
                                .bg(couleurs.placeholder())
                                .border_2()
                                .border_color(if ici {
                                    couleurs.stage.link
                                } else {
                                    gpui_kit::transparent_black()
                                })
                                .children(image.map(|image| {
                                    img(image).size_full().object_fit(ObjectFit::Cover)
                                })),
                        )
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_size(text::MICRO.0)
                                .line_height(text::MICRO.1)
                                .text_color(if ici {
                                    couleurs.text
                                } else {
                                    couleurs.text_secondary
                                })
                                .child(titre),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            window.focus(&this.focus.clone(), cx);
                            this.choisir_element(genre, index, cx);
                        }))
                        .into_any_element()
                })
                .collect();
        div()
            .id("vignettes")
            .flex_none()
            .w_full()
            .flex()
            .gap(space::MD)
            .px(space::LG)
            .py(space::MD)
            .border_t_1()
            .border_color(couleurs.hairline())
            .overflow_x_scroll()
            .children(petites)
            .into_any_element()
    }
}

/// L'étage où est le joueur, parmi ceux dont les hauteurs et l'image le contiennent.
///
/// Une rue en haut du village est aussi haute que le grenier de l'auberge : entre deux étages, c'est
/// celui dont un lieu est le plus proche, puis le plus mince.
fn etage_du_joueur(
    joueur: &Position,
    etages: &[Element],
    taille: impl Fn(&Element) -> Option<(u32, u32)>,
) -> Option<usize> {
    let sur_l_image = |etage: &Element| {
        let pixel = etage.repere.as_ref()?.vers_pixel(joueur.x, joueur.z)?;
        let (largeur, hauteur) = taille(etage)?;
        Some(
            (0. ..=f64::from(largeur)).contains(&pixel[0])
                && (0. ..=f64::from(hauteur)).contains(&pixel[1]),
        )
    };
    let plus_proche = |etage: &Element| {
        etage
            .lieux
            .iter()
            .filter_map(|lieu| lieu.dans_le_niveau(etage))
            .map(|[x, y, z]| {
                (x - joueur.x).powi(2) + (y - joueur.y).powi(2) + (z - joueur.z).powi(2)
            })
            .fold(f64::INFINITY, f64::min)
    };
    let epaisseur = |etage: &Element| {
        etage
            .hauteurs
            .map_or(f64::INFINITY, |[bas, haut]| haut - bas)
    };
    etages
        .iter()
        .enumerate()
        .filter(|(_, etage)| est_a_l_etage(joueur, etage))
        // Une image encore en route ne dit pas sa taille : on lui laisse sa chance.
        .filter(|(_, etage)| sur_l_image(etage).unwrap_or(true))
        .min_by(|(_, un), (_, autre)| {
            plus_proche(un)
                .total_cmp(&plus_proche(autre))
                .then(epaisseur(un).total_cmp(&epaisseur(autre)))
        })
        .map(|(rang, _)| rang)
}

/// Le nom du lieu le plus proche, s'il est à côté : même étage, à quelques pas.
fn lieu_a_cote<'a>(joueur: &Position, etages: &'a [Element]) -> Option<&'a str> {
    const PAS_PLUS_LOIN: f64 = 8.;
    const PAS_PLUS_HAUT: f64 = 2.5;
    // Un jeu en 2D ne compte pas en mètres : c'est sur l'image du plan que deux choses sont voisines.
    const PIXELS_DU_PLAN: f64 = 48.;
    let a_quelques_pas = |etage: &Element| match etage.repere {
        Some(repere) if joueur.plat => repere.pas[0].abs() * PIXELS_DU_PLAN,
        _ => PAS_PLUS_LOIN,
    };
    etages
        .iter()
        .flat_map(|etage| etage.lieux.iter().map(move |lieu| (etage, lieu)))
        .filter(|(_, lieu)| !lieu.nom.is_empty())
        .filter_map(|(etage, lieu)| {
            let [x, y, z] = lieu.dans_le_niveau(etage)?;
            let loin = (x - joueur.x).hypot(z - joueur.z);
            (loin <= a_quelques_pas(etage) && (y - joueur.y).abs() <= PAS_PLUS_HAUT)
                .then_some((loin, lieu.nom.as_str()))
        })
        .min_by(|(un, _), (autre, _)| un.total_cmp(autre))
        .map(|(_, nom)| nom)
}

/// Le joueur est à cet étage : à sa hauteur, et sur son plan.
fn est_a_l_etage(joueur: &Position, etage: &Element) -> bool {
    // Un saut ou une marche ne changent pas d'étage.
    const JEU: f64 = 0.3;
    etage.repere.is_some()
        && etage
            .hauteurs
            .is_none_or(|[bas, haut]| joueur.y >= bas - JEU && joueur.y < haut)
}

/// Un nombre de mètres, à la française, sans décimale inutile.
fn nombre(valeur: f64) -> String {
    let arrondi = (valeur * 10.).round() / 10.;
    if arrondi.fract() == 0. {
        format!("{arrondi:.0}")
    } else {
        format!("{arrondi:.1}").replace('.', ",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZONE: Size<Pixels> = size(px(1000.), px(600.));

    #[test]
    fn une_image_s_ouvre_entiere_et_jamais_gonflee() {
        let regard = entiere((2000, 500), ZONE);
        assert!((regard.echelle - 0.48).abs() < 1e-4);
        assert_eq!(regard.centre, [1000., 250.]);
        assert_eq!(entiere((100, 100), ZONE).echelle, 1.);
    }

    #[test]
    fn zoomer_garde_l_endroit_sous_le_curseur() {
        let image = (4000, 4000);
        let regard = Regard {
            centre: [2000., 2000.],
            echelle: 0.5,
        };
        let sous = point(px(120.), px(-80.));
        let avant = [
            regard.centre[0] + 120. / regard.echelle,
            regard.centre[1] - 80. / regard.echelle,
        ];
        let apres = zoomer(regard, 2., sous, image, ZONE);
        assert_eq!(apres.echelle, 1.);
        assert!((apres.centre[0] + 120. - avant[0]).abs() < 1e-2);
        assert!((apres.centre[1] - 80. - avant[1]).abs() < 1e-2);
    }

    #[test]
    fn on_ne_perd_pas_l_image() {
        let image = (4000, 1000);
        let pousse = Regard {
            centre: [-9000., 9000.],
            echelle: 1.,
        };
        let regard = borner(pousse, image, ZONE);
        assert_eq!(regard.centre, [500. - MARGE, 700. + MARGE]);
        // Plus petite que la zone, elle reste au milieu.
        let petite = borner(pousse, (300, 200), ZONE);
        assert_eq!(petite.centre, [150., 100.]);
        // Et on ne s'éloigne pas plus que l'image entière.
        let loin = zoomer(regard, 0.001, point(px(0.), px(0.)), image, ZONE);
        assert_eq!(loin.echelle, entiere(image, ZONE).echelle);
    }

    #[test]
    fn changer_d_etage_garde_l_endroit_et_l_echelle() {
        let support = |image, pixel, metres, pas| Support {
            cle: "carte".into(),
            image,
            repere: Some(Repere {
                pixel,
                metres,
                pas: [pas, pas],
            }),
        };
        // Deux plans du même lieu : l'un à 5 cm le pixel, l'autre à 2,5 cm, avec un autre coin.
        let village = support((2600, 3100), [84., 150.], [24., -140.], 0.05);
        let etage = support((1768, 1300), [84., 150.], [46., -42.], 0.025);
        let mut gardes = HashMap::new();
        assert_eq!(
            village.regard(&gardes, ZONE),
            None,
            "au début, on voit tout"
        );
        let regard = Regard {
            centre: village
                .repere
                .unwrap()
                .vers_pixel(62., -30.)
                .unwrap()
                .map(|c| c as f32),
            echelle: 2.,
        };
        village.garder(&mut gardes, regard);
        let garde = village.regard(&gardes, ZONE).unwrap();
        assert!(
            (garde.centre[0] - regard.centre[0]).abs() < 0.01 && (garde.echelle - 2.).abs() < 1e-4
        );
        let la_haut = etage.regard(&gardes, ZONE).unwrap();
        let ici = etage
            .repere
            .unwrap()
            .vers_metres(la_haut.centre.map(f64::from));
        assert!(
            (ici[0] - 62.).abs() < 0.01 && (ici[1] + 30.).abs() < 0.01,
            "{ici:?}"
        );
        assert!(
            (la_haut.echelle - 1.).abs() < 1e-4,
            "un mètre garde la même taille à l'écran"
        );
        // Un étage plus petit que ce qu'on regardait se montre entier.
        village.garder(
            &mut gardes,
            Regard {
                centre: [1300., 1550.],
                echelle: 0.2,
            },
        );
        let petit = etage.regard(&gardes, ZONE).unwrap();
        assert_eq!(petit, entiere((1768, 1300), ZONE));
    }

    #[test]
    fn le_joueur_est_a_son_etage() {
        let etage: Element = serde_json::from_str(
            r#"{ "hauteurs": [24.3, 33], "repere": { "pixel": [0, 0], "metres": [0, 0], "pas": [1, 1] } }"#,
        )
        .unwrap();
        let a = |y| Position {
            y,
            ..Position::default()
        };
        assert!(est_a_l_etage(&a(25.), &etage) && est_a_l_etage(&a(24.1), &etage));
        assert!(!est_a_l_etage(&a(12.), &etage) && !est_a_l_etage(&a(33.2), &etage));
    }

    #[test]
    fn entre_deux_etages_on_prend_celui_du_lieu_le_plus_proche() {
        let etages: Vec<Element> = serde_json::from_str(
            r#"[
                { "hauteurs": [24, 33], "repere": { "pixel": [0, 0], "metres": [0, 0], "pas": [1, 1] },
                  "lieux": [ { "nom": "la route", "x": 90, "y": 31.7, "z": 40 } ] },
                { "hauteurs": [31, 38], "repere": { "pixel": [0, 0], "metres": [40, 10], "pas": [1, 1] },
                  "lieux": [ { "nom": "le grenier", "x": 57, "y": 31.3, "z": 28 } ] }
            ]"#,
        )
        .unwrap();
        let a = |x, y, z| Position {
            x,
            y,
            z,
            ..Position::default()
        };
        let ou = |joueur| etage_du_joueur(&joueur, &etages, |_| Some((100, 60)));
        assert_eq!(
            ou(a(84., 32., 34.)),
            Some(0),
            "sur la route, pas sur les toits"
        );
        assert_eq!(ou(a(58., 31.3, 29.)), Some(1), "dans le grenier");
        assert_eq!(
            ou(a(10., 31.3, 29.)),
            Some(0),
            "le plan des toits ne va pas si loin"
        );
        assert_eq!(ou(a(10., 60., 29.)), None);
    }

    #[test]
    fn un_avis_nomme_le_lieu_a_cote() {
        let etages: Vec<Element> = serde_json::from_str(
            r#"[
                { "lieux": [ { "nom": "la table", "x": 10, "y": 25, "z": 5 }, { "x": 11, "y": 25, "z": 5 },
                             { "nom": "la porte", "x": 14, "y": 25, "z": 5 } ] },
                { "hauteurs": [28, 31], "repere": { "pixel": [0, 0], "metres": [0, 0], "pas": [1, 1] },
                  "lieux": [ { "nom": "le lit", "pixel": [10, 5] } ] }
            ]"#,
        )
        .unwrap();
        let a = |x, y| Position {
            x,
            y,
            z: 5.,
            ..Position::default()
        };
        assert_eq!(lieu_a_cote(&a(11., 25.), &etages), Some("la table"));
        assert_eq!(lieu_a_cote(&a(12.5, 25.), &etages), Some("la porte"));
        assert_eq!(lieu_a_cote(&a(10., 28.), &etages), Some("le lit"));
        assert_eq!(lieu_a_cote(&a(23., 25.), &etages), None);
    }

    #[test]
    fn en_2d_c_est_le_plan_qui_dit_ce_qui_est_a_cote() {
        // Un pixel du plan en vaut quatre du jeu : à côté, c'est moins de 192.
        let etages: Vec<Element> = serde_json::from_str(
            r#"[ { "repere": { "pixel": [0, 0], "metres": [0, 0], "pas": [4, 4] },
                   "lieux": [ { "nom": "Le marchand", "x": 1000, "y": 400 } ] } ]"#,
        )
        .unwrap();
        let a = |x, z| Position {
            x,
            z,
            plat: true,
            ..Position::default()
        };
        assert_eq!(lieu_a_cote(&a(1100., 300.), &etages), Some("Le marchand"));
        assert_eq!(lieu_a_cote(&a(1200., 400.), &etages), None);
    }

    #[test]
    fn un_nom_ne_couvre_ni_un_nom_ni_un_lieu() {
        let pose = |rang, x, y| Pose {
            rang,
            x,
            y,
            largeur: 60.,
        };
        // Le deuxième est juste à droite du premier, le troisième est seul.
        let poses = [
            pose(0, 100., 100.),
            pose(1, 130., 104.),
            pose(2, 400., 100.),
        ];
        assert_eq!(
            noms_visibles(&poses, None),
            [(0, false), (1, true), (2, true)],
            "le premier passe à gauche pour ne pas couvrir le deuxième"
        );
        // Entouré, un lieu garde son nom pour plus tard, sauf s'il est choisi.
        let serres = [pose(0, 100., 100.), pose(1, 130., 100.), pose(2, 70., 100.)];
        let sans = noms_visibles(&serres, None);
        assert!(!sans.iter().any(|(rang, _)| *rang == 0));
        assert_eq!(noms_visibles(&serres, Some(0))[0], (0, true));
    }

    #[test]
    fn les_sortes_suivent_l_ordre_du_depot_puis_celui_des_lieux() {
        let element: Element = serde_json::from_str(
            r##"{ "sortes": [{"nom": "Combats", "couleur": "#ff0000"}, {"nom": "Vide"}, {"nom": "Gens"}],
                 "lieux": [{"nom": "a", "sorte": "Coffres"}, {"nom": "b", "sorte": "Gens"},
                           {"nom": "c", "sorte": "Combats"}, {"nom": "d", "sorte": "Gens"}, {"nom": "e"}] }"##,
        )
        .unwrap();
        let sortes = sortes(&element);
        let noms: Vec<(&str, usize)> = sortes
            .iter()
            .map(|sorte| (sorte.nom.as_str(), sorte.nombre))
            .collect();
        assert_eq!(noms, [("Combats", 1), ("Gens", 2), ("Coffres", 1)]);
        assert_eq!(sortes[0].couleur, Hsla::from(rgb(0xff0000)));
        assert_ne!(sortes[1].couleur, sortes[2].couleur);
    }

    #[test]
    fn une_hauteur_s_ecrit_a_la_francaise() {
        assert_eq!(nombre(12.), "12");
        assert_eq!(nombre(-3.46), "-3,5");
    }
}
