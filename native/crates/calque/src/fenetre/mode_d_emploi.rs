//! Le mode d'emploi, dans l'application : comment Calque marche, le message à donner à son agent, et ce
//! que cet agent lit. Il prend la place du sujet ouvert. Choisir un sujet le referme.

use super::rayons::tuile;
use super::{Fenetre, Message};
use crate::commandes::{self, COMMANDES};
use crate::reglages;
use crate::signes;
use crate::sortes::Sorte;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, ClipboardItem, Context, Div, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, PathBuilder, Pixels, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, linear_color_stop,
    linear_gradient, point, px, relative, rgb,
};
use std::path::Path;
use ui::markdown::ChatMarkdown;
use ui::theme::Colors;
use ui::tokens::{glyph, markdown, radius, space, text};
use ui::{
    ActiveTheme as _, Button, ButtonVariant, Elevate as _, Elevation, IconButton, IconName, Pill,
    Segment, Segmented, Status,
};

/// La largeur de lecture : la même que celle d'une fiche.
const LARGEUR: Pixels = px(800.);
/// Les pages de la skill qui se lisent, et leur nom ici.
const PAGES: [(&str, &str); 5] = [
    ("SKILL.md", "The essentials"),
    ("fiche.md", "The project sheet"),
    ("depot.md", "A delivery"),
    ("document.md", "A document"),
    ("jeu.md", "A game"),
];
/// Ce qu'on dit ensuite à son agent, et ce qu'il fait alors.
const PHRASES: [(&str, &str); 4] = [
    (
        "Read my notes in Calque.",
        "It reads what you wrote, looks at your photos, and answers with a new delivery.",
    ),
    (
        "Show it to me in Calque.",
        "It delivers what it has just made, and brings Calque to it.",
    ),
    (
        "Tidy up the list in Calque.",
        "It puts together what serves the same goal, and archives what is no longer useful.",
    ),
    (
        "Update the Calque skill.",
        "Say it once in each project, after a new version of Calque.",
    ),
];
/// Des dossiers que presque tous les jeux ont, avec le signe que Calque leur donne.
const DOSSIERS: [&str; 9] = [
    "Creatures",
    "Characters",
    "Places",
    "Combat",
    "Items",
    "Sounds",
    "Interfaces",
    "Story",
    "Archives",
];
const RACCOURCIS: &str = "\
| Keys | What they do |
|---|---|
| `Ctrl + Tab` | Goes from the game to the previous view, and back |
| `Ctrl + 1` to `Ctrl + 9` | Changes view |
| `Ctrl + P` | Attaches a photo to your note, without leaving the game |
| `Shift + Esc` | Gives you back the mouse and keyboard, from the game |
| `←` and `→` | The previous image, the next image |";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Chapitre {
    #[default]
    Marche,
    Agent,
    Skill,
}

impl Chapitre {
    const TOUS: [Self; 3] = [Self::Marche, Self::Agent, Self::Skill];

    fn segment(self) -> Segment {
        let (cle, nom, icone) = match self {
            Self::Marche => ("marche", "How it works", IconName::AppWindow),
            Self::Agent => ("agent", "Your agent", IconName::Bot),
            Self::Skill => ("skill", "What it reads", IconName::FileText),
        };
        Segment::new(cle, nom).icon(icone)
    }
}

impl Fenetre {
    pub(super) fn ouvrir_le_mode_d_emploi(&mut self, chapitre: Chapitre, cx: &mut Context<Self>) {
        self.mode_d_emploi = Some(chapitre);
        self.message = None;
        cx.notify();
    }

    pub(super) fn fermer_le_mode_d_emploi(&mut self, cx: &mut Context<Self>) {
        self.mode_d_emploi = None;
        self.message = None;
        cx.notify();
    }

    /// Les chapitres, à la place du bouton des vues.
    pub(super) fn chapitres(&self, ouvert: Chapitre, cx: &mut Context<Self>) -> Segmented {
        let ici = cx.entity();
        Segmented::new(
            "chapitres",
            "Chapter",
            Chapitre::TOUS.map(Chapitre::segment).to_vec(),
        )
        .selection(Chapitre::TOUS.iter().position(|autre| *autre == ouvert))
        .on_change(move |rang, _, cx| {
            if let Some(chapitre) = Chapitre::TOUS.get(rang) {
                ici.update(cx, |this, cx| this.ouvrir_le_mode_d_emploi(*chapitre, cx));
            }
        })
    }

    pub(super) fn vue_mode_d_emploi(
        &self,
        chapitre: Chapitre,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match chapitre {
            Chapitre::Marche => self.comment_ca_marche(cx),
            Chapitre::Agent => self.ton_agent(cx),
            Chapitre::Skill => self.ce_qu_il_lit(cx),
        }
    }

    fn comment_ca_marche(&self, cx: &mut Context<Self>) -> AnyElement {
        let couleurs = cx.theme().colors;
        let legende = |numero: usize, titre: &'static str, texte: &'static str| {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(space::SM)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(space::MD)
                        .child(numero_rond(numero, &couleurs))
                        .child(
                            div()
                                .text_size(text::TITLE.0)
                                .line_height(text::TITLE.1)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(titre),
                        ),
                )
                .child(div().text_color(couleurs.text_secondary).child(texte))
        };
        let programme = std::env::current_exe().unwrap_or_default();
        let profil = reglages::dossier();
        let contenu = div()
            .child(grand_titre(
                "Try here what your agents deliver, and answer them.",
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(space::XXL)
                    .child(miniature(cx))
                    .child(
                        div()
                            .flex()
                            .gap(space::XXL)
                            .child(legende(
                                1,
                                "Subjects",
                                "One line per thing you follow: a fight, a place, a screen. A blue dot \
                                    marks what you have not opened yet. The buttons above keep only what can \
                                    be played, what waits for your answer, or your notes; the house shows \
                                    everything again.",
                            ))
                            .child(legende(
                                2,
                                "Views",
                                "The same subject can be played, read, or looked at on its map. The button at \
                                    the top goes from one to the other.",
                            ))
                            .child(legende(
                                3,
                                "Your notes",
                                "Write, paste an image, or say “All good”. In a page, point at any part of it \
                                    and click “Note”. It saves itself and stays attached to this view.",
                            )),
                    ),
            )
            .child(
                partie("How it is made")
                    .child(circuit(cx))
                    .child(paragraphe(
                        "Everything goes through folders. Your agent stores its delivery there, and Calque shows it \
                            within seconds. Your note is a small file placed beside it, which \
                            the agent reads when you tell it to. Nothing goes on the internet, and any \
                            agent working on this computer can use it.",
                    ))
                    .child(paragraphe(
                        "When a delivery arrives, Calque goes back to the home screen on its own. Everything new \
                            is waiting for you there, with your unanswered notes. If it was closed, it opens \
                            minimised in the taskbar. It never covers your other windows, and if \
                            you are using it, it waits until you are done.",
                    ))
                    .child(paragraphe(
                        "What you open stays on the home screen, until you click “Done” or newer deliverables \
                            take its place. To put it back, right-click it in the list, then “Put back on the home screen”.",
                    ))
                    .child(paragraphe(
                        "Every delivery is kept. For each kind of view, Calque shows the most \
                            recent one; the older ones are on the right, under its title: “Version 3 of 3”.",
                    )),
            )
            .child(
                partie("The signs")
                    .child(les_sortes(&couleurs))
                    .child(paragraphe(
                        "The small sign in front of each deliverable says what it is. Calque works it out from \
                            what is inside. A question becomes a document again once you have answered it.",
                    )),
            )
            .child(
                partie("Organising the list")
                    .child(paragraphe(
                        "“Now”, at the top, shows everything you have not opened yet, with a blue dot, then what moved \
                            in the last three days. One click opens the deliverable to look at. Everything is also \
                            below, in folders, closed when Calque opens.",
                    ))
                    .child(paragraphe(
                        "Several deliverables that serve the same goal are one workstream, on one line, with how many \
                            there are. Open it: the latest comes first, and the earlier steps are folded behind it. \
                            There, a deliverable that starts with the name of its workstream is written without it.",
                    ))
                    .child(dossiers(&couleurs))
                    .child(paragraphe(
                        "Right-click a deliverable to put it in a folder; you can also drag it there. \
                            You only write the name: Calque finds the icon and the colour from it. The blue number, to \
                            the right of a folder, says how many deliverables you have not opened there yet.",
                    ))
                    .child(paragraphe(
                        "Drag a deliverable onto a workstream to add it, or onto the folder to take it out. Drag a \
                            workstream to another folder, and everything in it follows. Right-click it to rename it.",
                    ))
                    .child(paragraphe(
                        "Your agent organises too: it names a goal and a folder with each delivery, and puts in \
                            “Archives” what is no longer useful. It never moves what you have placed yourself, \
                            unless you ask for it; a new delivery only brings its subject back from the archives.",
                    )),
            )
            .child(
                partie("Shortcuts").child(
                    ChatMarkdown::new("mode-d-emploi.raccourcis", RACCOURCIS).raw_html(false),
                ),
            )
            .child(
                partie("Where things are stored").child(
                    div()
                        .rounded(radius::CARD)
                        .border_1()
                        .border_color(couleurs.hairline())
                        .child(rangement("The deliverables and your notes", &self.racine, false, cx))
                        .child(rangement("The settings and the log", &profil, true, cx))
                        .child(rangement("The program", &programme, true, cx)),
                ),
            );
        page("mode-d-emploi.marche", contenu)
    }

    fn ton_agent(&self, cx: &mut Context<Self>) -> AnyElement {
        let couleurs = cx.theme().colors;
        let etape = |numero: usize, texte: &'static str| {
            div()
                .flex()
                .gap(space::LG)
                .child(numero_rond(numero, &couleurs))
                .child(div().flex_1().min_w_0().child(paragraphe(texte)))
        };
        let phrases = Vec::from_iter(PHRASES.iter().enumerate().map(|(rang, (phrase, suite))| {
            div()
                .flex()
                .items_center()
                .gap(space::LG)
                .px(space::XL)
                .py(space::LG)
                .when(rang > 0, |ligne| {
                    ligne.border_t_1().border_color(couleurs.hairline())
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(space::HAIR)
                        .child(
                            div()
                                .text_size(text::READING.0)
                                .line_height(text::READING.1)
                                .child(format!("“{phrase}”")),
                        )
                        .child(div().text_color(couleurs.text_secondary).child(*suite)),
                )
                .child(
                    IconButton::new(
                        format!("phrase.{rang}"),
                        IconName::Copy,
                        format!("Copy “{phrase}”"),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.copier(PHRASES[rang].0, cx);
                    })),
                )
        }));
        let commandes: String = COMMANDES
            .iter()
            .map(|(commande, fait)| format!("| `{commande}` | {} |\n", en_phrase(fait)))
            .collect();
        let contenu = div()
            .child(
                partie_sans_titre()
                    .child(grand_titre("Teach your agent to use Calque."))
                    .child(paragraphe(
                        "Only once per project: paste this message where you talk to it about your game. \
                            It works with Claude Code, Codex, Cursor, Copilot, Gemini and the others, as long as \
                            the agent works on this computer. It will answer, and write its documents, in the language you speak to it.",
                    ))
                    .child(self.message_a_copier(cx)),
            )
            .child(
                partie("What it does then")
                    .child(etape(
                        1,
                        "It finds Calque, wherever you installed it.",
                    ))
                    .child(etape(
                        2,
                        "It puts the guide in your project. Its next conversations will \
                            find it on their own.",
                    ))
                    .child(etape(
                        3,
                        "It reads your game and writes a page, CALQUE.md: what needs judging in that game, and \
                            how to show it to you. This is what adapts Calque to your project. It arrives here \
                            as a first delivery: correct it by hand, or leave a note.",
                    )),
            )
            .child(
                partie("Then, tell it").child(
                    div()
                        .rounded(radius::CARD)
                        .border_1()
                        .border_color(couleurs.hairline())
                        .children(phrases),
                ),
            )
            .child(
                partie("Its commands")
                    .child(paragraphe(
                        "Your agent types them. None opens a window in front of yours.",
                    ))
                    .child(
                        ChatMarkdown::new(
                            "mode-d-emploi.commandes",
                            format!("| After Calque.exe | What it does |\n|---|---|\n{commandes}"),
                        )
                        .raw_html(false),
                    ),
            );
        page("mode-d-emploi.agent", contenu)
    }

    /// La skill, telle que l'agent la lit.
    fn ce_qu_il_lit(&self, cx: &mut Context<Self>) -> AnyElement {
        let couleurs = cx.theme().colors;
        let rang = self.page_de_la_skill;
        let (fichier, _) = PAGES[rang];
        let ici = cx.weak_entity();
        let lecture = ChatMarkdown::new(
            SharedString::from(format!("skill.{fichier}")),
            sans_en_tete(commandes::de_la_skill(fichier)),
        )
        .raw_html(false)
        .on_link(move |adresse, _, cx| match page_visee(adresse) {
            Some(rang) => {
                let _ = ici.update(cx, |this, cx| this.lire_une_page(rang, cx));
            }
            None if adresse.starts_with("https://") => cx.open_url(adresse),
            None => {}
        });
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
                    .flex_wrap()
                    .gap(space::XS)
                    .px(space::LG)
                    .py(space::SM)
                    .border_b_1()
                    .border_color(couleurs.hairline())
                    .children(PAGES.iter().enumerate().map(|(autre, (fichier, nom))| {
                        Pill::new(format!("skill.page.{fichier}"), *nom)
                            .selected(autre == rang)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.lire_une_page(autre, cx);
                            }))
                    })),
            )
            .child(page(
                format!("skill.lecture.{fichier}"),
                div()
                    .child(div().text_color(couleurs.text_tertiary).child(format!(
                        "In your project: .agents/skills/calque/{fichier}, and the same one under .claude"
                    )))
                    .child(lecture),
            ))
            .into_any_element()
    }

    fn lire_une_page(&mut self, rang: usize, cx: &mut Context<Self>) {
        self.page_de_la_skill = rang;
        cx.notify();
    }

    /// Le message à coller à son agent, et de quoi le copier.
    pub(super) fn message_a_copier(&self, cx: &mut Context<Self>) -> AnyElement {
        let couleurs = cx.theme().colors;
        let fait = self.message.as_ref().map(|message| {
            let teinte = couleurs.hue(if message.rate {
                Status::Danger
            } else {
                Status::Success
            });
            div()
                .flex_1()
                .min_w_0()
                .text_color(teinte.solid)
                .child(message.texte.clone())
        });
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .p(space::XL)
            .rounded(radius::CARD)
            .bg(couleurs.wash(0.05))
            .child(div().child(commandes::MESSAGE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::LG)
                    .child(
                        Button::new("message.copier", "Copy the message")
                            .variant(ButtonVariant::Primary)
                            .icon(IconName::Copy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.copier(commandes::MESSAGE, cx);
                            })),
                    )
                    .children(fait),
            )
            .into_any_element()
    }

    fn copier(&mut self, texte: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(texte.to_string()));
        self.message = Some(Message::fait("Copied. Paste it to your agent."));
        cx.notify();
    }
}

/// Une page qui défile, à la largeur de lecture. `contenu` : ses parties, l'une sous l'autre.
fn page(cle: impl Into<SharedString>, contenu: Div) -> AnyElement {
    div()
        .id(cle.into())
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .child(
            div()
                .w_full()
                .max_w(LARGEUR)
                .mx_auto()
                .p(space::XXXL)
                .child(contenu.flex().flex_col().gap(px(40.))),
        )
        .into_any_element()
}

fn partie_sans_titre() -> Div {
    div().flex().flex_col().gap(space::XL)
}

fn partie(titre: &'static str) -> Div {
    let (taille, ligne) = markdown::HEADINGS[1];
    partie_sans_titre().child(
        div()
            .text_size(taille)
            .line_height(ligne)
            .font_weight(FontWeight::SEMIBOLD)
            .child(titre),
    )
}

fn grand_titre(texte: &'static str) -> Div {
    div()
        .text_size(px(26.))
        .line_height(px(34.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(texte)
}

fn paragraphe(texte: &'static str) -> Div {
    div()
        .text_size(text::READING.0)
        .line_height(text::READING.1)
        .child(texte)
}

fn numero_rond(numero: usize, couleurs: &Colors) -> Div {
    div()
        .flex_none()
        .size(px(22.))
        .rounded(radius::PILL)
        .bg(couleurs.primary)
        .text_color(couleurs.primary_ink)
        .text_size(text::SMALL.0)
        .line_height(text::SMALL.1)
        .font_weight(FontWeight::SEMIBOLD)
        .flex()
        .items_center()
        .justify_center()
        .child(numero.to_string())
}

/// Chaque sorte de livrable, son signe et ce qu'il veut dire.
fn les_sortes(couleurs: &Colors) -> Div {
    let sortes = Sorte::TOUTES.map(|sorte| {
        div()
            .w(px(300.))
            .flex()
            .items_center()
            .gap(space::LG)
            .child(sorte.signe(px(18.), couleurs))
            .child(
                div()
                    .flex_1()
                    .child(div().font_weight(FontWeight::MEDIUM).child(sorte.nom()))
                    .child(
                        div()
                            .text_size(text::SMALL.0)
                            .line_height(text::SMALL.1)
                            .text_color(couleurs.text_secondary)
                            .child(sorte.sens()),
                    ),
            )
    });
    div()
        .flex()
        .flex_wrap()
        .gap_x(space::XXL)
        .gap_y(space::LG)
        .py(space::SM)
        .children(sortes)
}

/// Des dossiers d'exemple, avec leurs tuiles.
fn dossiers(couleurs: &Colors) -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap(space::MD)
        .children(DOSSIERS.map(|nom| {
            div()
                .flex()
                .items_center()
                .gap(space::MD)
                .p(space::SM)
                .pr(space::LG)
                .rounded(radius::CARD)
                .border_1()
                .border_color(couleurs.hairline())
                .child(tuile(signes::du_nom(nom), couleurs))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(nom))
        }))
}

/// Un endroit de l'ordinateur, et de quoi l'ouvrir.
fn rangement(nom: &'static str, chemin: &Path, apres: bool, cx: &App) -> Div {
    let couleurs = cx.theme().colors;
    let dossier = if chemin.is_dir() {
        Some(chemin)
    } else {
        chemin.parent().filter(|dossier| dossier.is_dir())
    };
    let ouvrir = dossier.map(|dossier| {
        let dossier = dossier.to_path_buf();
        IconButton::new(
            format!("rangement.{nom}"),
            IconName::FolderOpen,
            format!("Open: {nom}"),
        )
        .on_click(move |_, _, cx| cx.open_with_system(&dossier))
    });
    div()
        .flex()
        .items_center()
        .gap(space::LG)
        .px(space::XL)
        .py(space::LG)
        .when(apres, |ligne| {
            ligne.border_t_1().border_color(couleurs.hairline())
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(space::HAIR)
                .child(nom)
                .child(
                    div()
                        .truncate()
                        .text_color(couleurs.text_secondary)
                        .child(chemin.display().to_string()),
                ),
        )
        .children(ouvrir)
}

/// Calque en tout petit, ses trois colonnes numérotées.
fn miniature(cx: &App) -> Div {
    let couleurs = cx.theme().colors;
    let trait_plein = |largeur: f32, teinte: Hsla| {
        div()
            .w(relative(largeur))
            .h(px(5.))
            .rounded(radius::PILL)
            .bg(teinte)
    };
    let ligne = |largeur: f32| trait_plein(largeur, couleurs.wash(0.16));
    let colonne = || div().relative().h_full().flex().flex_col();
    let numero = |rang: usize| {
        div()
            .absolute()
            .top(px(-11.))
            .left(px(12.))
            .child(numero_rond(rang, &couleurs))
    };
    let sujet = |largeur: f32, choisi: bool| {
        div()
            .flex()
            .items_center()
            .gap(space::SM)
            .h(px(18.))
            .px(space::SM)
            .rounded(px(4.))
            .when(choisi, |ligne| ligne.bg(couleurs.wash(0.09)))
            .child(
                div()
                    .flex_none()
                    .size(px(7.))
                    .rounded(px(2.))
                    .bg(couleurs.wash(0.3)),
            )
            .child(div().flex_1().child(ligne(largeur)))
    };
    let dossier = |nom: &str, largeur: f32| {
        let teinte = signes::du_nom(nom).teinte;
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .h(px(18.))
            .px(px(3.))
            .child(
                div()
                    .flex_none()
                    .size(px(13.))
                    .rounded(px(4.))
                    .bg(teinte.voile())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .size(px(6.))
                            .rounded(px(2.))
                            .bg(teinte.encre(&couleurs)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .child(trait_plein(largeur, couleurs.wash(0.4))),
            )
    };
    let vues = div()
        .flex()
        .gap(px(3.))
        .p(px(3.))
        .rounded(px(6.))
        .bg(couleurs.wash(0.07))
        .children([true, false, false].map(|choisie| {
            div()
                .w(px(30.))
                .h(px(12.))
                .rounded(px(4.))
                .when(choisie, |bouton| {
                    bouton.bg(couleurs.indicator).shadow(couleurs.lift())
                })
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w(px(16.))
                        .h(px(4.))
                        .rounded(radius::PILL)
                        .bg(couleurs.wash(if choisie { 0.5 } else { 0.2 })),
                )
        }));
    let photo = div().w(px(44.)).h(px(28.)).child(paysage());
    let bon = div()
        .flex()
        .items_center()
        .gap(px(3.))
        .px(space::SM)
        .h(px(16.))
        .rounded(px(4.))
        .bg(couleurs.hue(Status::Success).tint)
        .child(ui::icon(
            IconName::Check,
            glyph::XXS,
            couleurs.hue(Status::Success).solid,
        ))
        .child(
            div()
                .w(px(22.))
                .h(px(4.))
                .rounded(radius::PILL)
                .bg(couleurs.hue(Status::Success).solid),
        );
    let coin = radius::OVERLAY;
    div()
        .w_full()
        .py(px(36.))
        .px(space::XXXL)
        .rounded(radius::DIALOG)
        .bg(linear_gradient(
            160.,
            linear_color_stop(couleurs.hue(Status::Progress).tint, 0.),
            linear_color_stop(couleurs.wash(0.05), 1.),
        ))
        .flex()
        .justify_center()
        .child(
            div()
                .w_full()
                .max_w(px(580.))
                .h(px(236.))
                .rounded(coin)
                .elevated(Elevation::Floating, &couleurs)
                .flex()
                .child(
                    colonne()
                        .w(relative(0.23))
                        .flex_none()
                        .rounded_l(coin)
                        .bg(couleurs.wash(0.05))
                        .p(space::MD)
                        .pt(px(20.))
                        .gap(px(5.))
                        .child(numero(1))
                        .child(dossier("Combat", 0.55))
                        .child(sujet(0.62, true))
                        .child(sujet(0.9, false))
                        .child(sujet(0.7, false))
                        .child(dossier("Places", 0.42))
                        .child(dossier("Characters", 0.7))
                        .child(dossier("Sounds", 0.36)),
                )
                .child(
                    colonne()
                        .flex_1()
                        .min_w_0()
                        .border_l_1()
                        .border_r_1()
                        .border_color(couleurs.hairline())
                        .child(
                            div()
                                .flex_none()
                                .h(px(34.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(vues),
                        )
                        .child(div().flex_1().min_h_0().child(paysage()))
                        .child(numero(2)),
                )
                .child(
                    colonne()
                        .w(relative(0.27))
                        .flex_none()
                        .p(space::LG)
                        .pt(px(20.))
                        .gap(px(7.))
                        .child(numero(3))
                        .child(trait_plein(0.6, couleurs.wash(0.4)))
                        .child(ligne(0.95))
                        .child(ligne(0.75))
                        .child(
                            div()
                                .mt(space::SM)
                                .p(space::MD)
                                .rounded(px(5.))
                                .border_1()
                                .border_color(couleurs.wash(0.16))
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .child(trait_plein(0.9, couleurs.wash(0.45)))
                                .child(trait_plein(0.55, couleurs.wash(0.45))),
                        )
                        .child(photo)
                        .child(div().flex().child(bon)),
                ),
        )
}

/// Un petit paysage, au soir : ce qu'un agent aurait livré. Les mêmes couleurs partout, comme un jeu.
fn paysage() -> impl IntoElement {
    canvas(|_, _, _| {}, |place, (), window, _| peindre(place, window)).size_full()
}

fn peindre(place: Bounds<Pixels>, window: &mut Window) {
    let ciel = linear_gradient(
        180.,
        linear_color_stop(rgb(0x2b3a67), 0.),
        linear_color_stop(rgb(0xe9a97f), 1.),
    );
    window.paint_quad(gpui_kit::fill(place, ciel));
    let (large, haut) = (place.size.width, place.size.height);
    let ici = |x: f32, y: f32| point(place.origin.x + large * x, place.origin.y + haut * y);
    // Le soleil, un disque : quatre arcs suffisent à cette taille.
    let rayon = haut * 0.12;
    let soleil = Bounds::centered_at(ici(0.68, 0.46), gpui_kit::size(rayon * 2., rayon * 2.));
    window.paint_quad(gpui_kit::fill(soleil, rgb(0xffe3bd)).corner_radii(rayon));
    // Trois collines, de la plus lointaine à la plus proche : une hauteur à gauche, au milieu, à droite.
    for (gauche, milieu, droite, teinte) in [
        (0.62, 0.34, 0.60, 0x6a6485),
        (0.58, 0.86, 0.52, 0x474a70),
        (0.86, 0.62, 0.94, 0x222842),
    ] {
        let mut trace = PathBuilder::fill();
        trace.move_to(ici(0., 1.));
        trace.line_to(ici(0., gauche));
        trace.curve_to(ici(1., droite), ici(0.5, milieu));
        trace.line_to(ici(1., 1.));
        trace.close();
        if let Ok(colline) = trace.build() {
            window.paint_path(colline, rgb(teinte));
        }
    }
}

/// Le chemin d'une livraison : de l'agent au dossier, du dossier à Calque, et la note qui revient.
fn circuit(cx: &App) -> Div {
    let couleurs = cx.theme().colors;
    let carte = |icone: IconName, nom: &'static str, dit: &'static str| {
        div()
            .w(relative(0.26))
            .flex_none()
            .p(space::LG)
            .rounded(radius::CARD)
            .bg(couleurs.wash(0.05))
            .flex()
            .flex_col()
            .items_center()
            .text_center()
            .gap(space::XS)
            .child(ui::icon(icone, px(22.), couleurs.text_secondary))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(nom))
            .child(
                div()
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(couleurs.text_secondary)
                    .child(dit),
            )
    };
    let fleche = |mot: &'static str| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(space::HAIR)
            .child(
                div()
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(couleurs.text_secondary)
                    .child(mot),
            )
            .child(ui::icon(
                IconName::ArrowRight,
                glyph::XL,
                couleurs.text_tertiary,
            ))
    };
    let trait_ = couleurs.wash(0.25);
    div()
        .w_full()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .child(carte(
                    IconName::Bot,
                    "Your agent",
                    "does the work and tries it",
                ))
                .child(fleche("delivers"))
                .child(carte(
                    IconName::Folder,
                    "The deliverables folder",
                    "one folder per delivery",
                ))
                .child(fleche("montre"))
                .child(carte(
                    IconName::AppWindow,
                    "Calque",
                    "you try, and you take notes",
                )),
        )
        // Le retour : du milieu de la dernière carte au milieu de la première.
        .child(
            div()
                .relative()
                .h(px(38.))
                .child(
                    div()
                        .absolute()
                        .top(px(8.))
                        .left(relative(0.13))
                        .right(relative(0.13))
                        .h(px(20.))
                        .border_b_1()
                        .border_l_1()
                        .border_r_1()
                        .border_color(trait_)
                        .rounded_b(radius::CARD),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(2.))
                        .left(relative(0.13))
                        .ml(px(-7.))
                        .child(ui::icon(
                            IconName::ArrowUp,
                            glyph::MD,
                            couleurs.text_tertiary,
                        )),
                )
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .px(space::MD)
                                .bg(couleurs.surface)
                                .text_size(text::SMALL.0)
                                .line_height(px(20.))
                                .text_color(couleurs.text_secondary)
                                .child("your note, which it reads when you tell it to"),
                        ),
                ),
        )
}

/// Ce que fait une commande, avec sa majuscule et son point.
fn en_phrase(fait: &str) -> String {
    let mut lettres = fait.chars();
    let premiere: String = lettres
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .collect();
    format!("{premiere}{}.", lettres.as_str())
}

/// La page de la skill que vise un lien, « depot.md » par exemple.
fn page_visee(adresse: &str) -> Option<usize> {
    let fichier = adresse.split('#').next()?;
    PAGES.iter().position(|(nom, _)| *nom == fichier)
}

/// Le texte sans son en-tête, que seuls les agents lisent.
fn sans_en_tete(texte: &'static str) -> &'static str {
    texte
        .strip_prefix("---\n")
        .and_then(|suite| suite.split_once("\n---\n"))
        .map_or(texte, |(_, corps)| corps.trim_start())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_page_de_la_skill_se_lit_et_ses_liens_menent_quelque_part() {
        for (fichier, nom) in PAGES {
            let texte = sans_en_tete(commandes::de_la_skill(fichier));
            assert!(texte.starts_with("# "), "« {nom} » commence par son titre");
        }
        assert_eq!(page_visee("depot.md"), Some(2));
        assert_eq!(page_visee("depot.md#les-vues"), Some(2));
        assert_eq!(page_visee("calque.gd"), None);
    }

    #[test]
    fn une_commande_se_dit_en_une_phrase() {
        assert_eq!(en_phrase("vérifie"), "Vérifie.");
        assert_eq!(en_phrase("écrit"), "Écrit.");
    }
}
