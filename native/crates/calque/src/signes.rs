//! Le signe d'un dossier de la liste : son icône et sa teinte, d'après son nom.
//!
//! Personne ne les choisit, et la liste reste cohérente : « Créatures », « Bestiaire » et « Monsters » ont le
//! même signe, qu'une personne ou un agent les ait nommés. Un nom que Calque ne connaît pas garde l'icône
//! d'un dossier et une teinte à lui, toujours la même.

use crate::rayons::cle_du_rayon;
use gpui_kit::{Hsla, rgb};
use ui::IconName;
use ui::theme::{Colors, mix};

/// Des teintes de même force : aucune ne passe devant les autres. Même clarté (0,68) et même intensité
/// (0,13) en OKLCH.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Teinte {
    Gris,
    Vert,
    Turquoise,
    Bleu,
    Violet,
    Rose,
    Rouge,
    Orange,
    Ambre,
}

use Teinte::{Ambre, Bleu, Gris, Orange, Rose, Rouge, Turquoise, Vert, Violet};

impl Teinte {
    /// Celles que prend un nom inconnu.
    const LIBRES: [Self; 8] = [Vert, Turquoise, Bleu, Violet, Rose, Rouge, Orange, Ambre];

    fn couleur(self) -> Hsla {
        rgb(match self {
            Gris => 0x8d8d96,
            Vert => 0x56ae6c,
            Turquoise => 0x00aeae,
            Bleu => 0x589ce6,
            Violet => 0x9e87e0,
            Rose => 0xd474a1,
            Rouge => 0xdd766f,
            Orange => 0xd58042,
            Ambre => 0xbd9121,
        })
        .into()
    }

    /// Le fond de sa tuile : un voile, qui suit le clair et le sombre.
    pub fn voile(self) -> Hsla {
        self.couleur().opacity(0.16)
    }

    /// L'icône, sur ce voile.
    pub fn encre(self, couleurs: &Colors) -> Hsla {
        mix(self.couleur(), couleurs.text, 0.35)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signe {
    pub icone: IconName,
    pub teinte: Teinte,
}

/// Les mots connus, en français et en anglais, sans accent. Un mot de quatre lettres au plus se compare en
/// entier, pluriel compris ; un plus long, par son début.
const SIGNES: &[(&[&str], IconName, Teinte)] = &[
    (
        &["archive", "ancien", "vieux", "old", "termine", "fini"],
        IconName::Archive,
        Gris,
    ),
    (
        &[
            "lieu", "niveau", "level", "carte", "map", "monde", "world", "zone", "region", "biome",
            "endroit", "scene", "environ", "arene", "arena",
        ],
        IconName::Map,
        Vert,
    ),
    (
        &["foret", "forest", "nature", "plant", "veget", "decor"],
        IconName::Trees,
        Vert,
    ),
    (
        &["montagne", "mountain", "terrain", "relief"],
        IconName::Mountain,
        Vert,
    ),
    (
        &["chateau", "castle", "donjon", "dungeon"],
        IconName::Castle,
        Vert,
    ),
    (
        &[
            "ville", "city", "town", "maison", "house", "batiment", "building",
        ],
        IconName::House,
        Vert,
    ),
    (
        &["creature", "monstre", "monster", "bestiaire", "bestiary"],
        IconName::Ghost,
        Rouge,
    ),
    (
        &[
            "ennemi", "enem", "enemy", "enemies", "boss", "bosses", "mob",
        ],
        IconName::Skull,
        Rouge,
    ),
    (
        &["animal", "animaux", "bete", "beast", "faune", "fauna"],
        IconName::PawPrint,
        Rouge,
    ),
    (
        &[
            "personnage",
            "character",
            "hero",
            "heroes",
            "equipe",
            "team",
            "compagn",
            "companion",
            "gens",
            "people",
            "personne",
            "person",
            "pnj",
            "npc",
            "habitant",
            "villageois",
            "joueur",
            "player",
            "unit",
            "unite",
            "classe",
            "class",
            "portrait",
        ],
        IconName::Users,
        Orange,
    ),
    (
        &[
            "combat", "bataille", "battle", "fight", "attaque", "attack", "duel", "sort", "spell",
        ],
        IconName::Swords,
        Rouge,
    ),
    (&["arme", "weapon", "epee", "sword"], IconName::Sword, Ambre),
    (
        &[
            "objet",
            "item",
            "equipement",
            "equipment",
            "armure",
            "armor",
            "armour",
            "inventaire",
            "inventory",
            "sac",
            "bag",
        ],
        IconName::Backpack,
        Ambre,
    ),
    (
        &[
            "butin", "loot", "tresor", "treasure", "relique", "relic", "bijou", "gemme",
        ],
        IconName::Gem,
        Ambre,
    ),
    (
        &[
            "economi", "economy", "monnaie", "argent", "boutique", "shop",
        ],
        IconName::Coins,
        Ambre,
    ),
    (
        &["regle", "rule", "equilibr", "balanc", "stat", "statisti"],
        IconName::Scale,
        Turquoise,
    ),
    (
        &[
            "arbre",
            "tree",
            "talent",
            "competence",
            "skill",
            "progression",
            "ascendance",
        ],
        IconName::Network,
        Turquoise,
    ),
    (
        &["systeme", "system", "mecani", "mechani"],
        IconName::Cog,
        Turquoise,
    ),
    (
        &["jeu", "game", "gameplay", "partie"],
        IconName::Gamepad2,
        Turquoise,
    ),
    (
        &["musique", "music", "chanson", "song"],
        IconName::Music,
        Violet,
    ),
    (
        &[
            "son", "sound", "sonore", "audio", "voix", "voice", "bruit", "noise", "ambiance", "sfx",
        ],
        IconName::AudioLines,
        Violet,
    ),
    (
        &["interface", "menu", "ecran", "screen", "ui", "ux", "hud"],
        IconName::PanelsTopLeft,
        Bleu,
    ),
    (
        &[
            "histoire", "story", "stories", "lore", "recit", "narrat", "scenario", "univers",
            "legende", "legend", "quete", "quest", "texte", "text",
        ],
        IconName::ScrollText,
        Orange,
    ),
    (
        &["dialogue", "dialog", "conversation"],
        IconName::MessagesSquare,
        Orange,
    ),
    (
        &[
            "cinemati",
            "cutscene",
            "film",
            "video",
            "trailer",
            "animation",
            "anim",
        ],
        IconName::Clapperboard,
        Rose,
    ),
    (
        &[
            "illustration",
            "art",
            "arts",
            "dessin",
            "drawing",
            "visuel",
            "visual",
            "concept",
            "peint",
            "paint",
            "style",
            "design",
            "graphi",
            "sprite",
            "texture",
            "couleur",
            "color",
            "colour",
            "icone",
            "icon",
        ],
        IconName::Palette,
        Rose,
    ),
    (
        &["image", "photo", "capture", "screenshot"],
        IconName::Images,
        Rose,
    ),
    (
        &["effet", "effect", "vfx", "particule", "particle", "shader"],
        IconName::Sparkles,
        Rose,
    ),
    (
        &[
            "outil", "tool", "techni", "tech", "code", "moteur", "engine", "script", "program",
        ],
        IconName::Wrench,
        Bleu,
    ),
    (&["bug", "erreur", "error"], IconName::Bug, Rouge),
    (
        &[
            "document",
            "doc",
            "audit",
            "recherche",
            "research",
            "rapport",
            "report",
            "analys",
            "note",
        ],
        IconName::FileText,
        Bleu,
    ),
    (
        &[
            "essai",
            "test",
            "protot",
            "experien",
            "experim",
            "labo",
            "laborat",
            "lab",
            "brouillon",
            "draft",
        ],
        IconName::FlaskConical,
        Violet,
    ),
    (
        &["idee", "idea", "piste", "propos", "inspir", "question"],
        IconName::Lightbulb,
        Ambre,
    ),
    (
        &[
            "version",
            "livraison",
            "deliver",
            "release",
            "demo",
            "executable",
        ],
        IconName::Rocket,
        Bleu,
    ),
    (
        &[
            "revoir", "review", "corriger", "faire", "todo", "cours", "progress", "attente",
        ],
        IconName::ClipboardList,
        Ambre,
    ),
    (
        &["planning", "plan", "calendrier", "calendar", "roadmap"],
        IconName::Calendar,
        Bleu,
    ),
    (
        &["tutoriel", "tutorial", "tuto"],
        IconName::GraduationCap,
        Turquoise,
    ),
    (
        &["marketing", "communication", "presse", "press", "steam"],
        IconName::Megaphone,
        Rose,
    ),
    (
        &[
            "favori",
            "favorite",
            "favourite",
            "important",
            "priorit",
            "urgent",
        ],
        IconName::Star,
        Ambre,
    ),
    (
        &["valid", "approuv", "approved"],
        IconName::CircleCheck,
        Vert,
    ),
];

/// Le premier mot connu du nom décide : « Musiques de boss » est de la musique.
pub fn du_nom(nom: &str) -> Signe {
    let cle = cle_du_rayon(nom);
    let connu = cle.split('-').find_map(|mot| {
        SIGNES
            .iter()
            .flat_map(|(mots, icone, teinte)| {
                mots.iter().map(move |connu| (*connu, *icone, *teinte))
            })
            .filter(|(connu, ..)| est_ce_mot(mot, connu))
            // « équipement » n'est pas une équipe.
            .max_by_key(|(connu, ..)| connu.len())
            .map(|(_, icone, teinte)| Signe { icone, teinte })
    });
    connu.unwrap_or_else(|| {
        let somme = (cle.bytes()).fold(0_u32, |somme, octet| {
            somme.wrapping_mul(31).wrapping_add(octet.into())
        });
        Signe {
            icone: IconName::Folder,
            teinte: Teinte::LIBRES[somme as usize % Teinte::LIBRES.len()],
        }
    })
}

fn est_ce_mot(mot: &str, connu: &str) -> bool {
    match mot.strip_prefix(connu) {
        Some(suite) if connu.len() <= 4 => matches!(suite, "" | "s" | "x"),
        Some(_) => true,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bibliotheque::cle;
    use gpui_kit::Rgba;
    use std::collections::HashSet;
    use ui::theme::over;

    #[test]
    fn un_nom_donne_son_icone() {
        let icone = |nom: &str| du_nom(nom).icone;
        for (nom, attendue) in [
            ("Archives", IconName::Archive),
            ("Lieux", IconName::Map),
            ("Les niveaux", IconName::Map),
            ("Créatures", IconName::Ghost),
            ("Boss du port", IconName::Skull),
            ("Personnages", IconName::Users),
            ("Héros", IconName::Users),
            ("Équipements", IconName::Backpack),
            ("Équipe", IconName::Users),
            ("Musiques de boss", IconName::Music),
            ("Sons", IconName::AudioLines),
            ("UI", IconName::PanelsTopLeft),
            ("Level design", IconName::Map),
            ("À faire", IconName::ClipboardList),
            ("Enemies", IconName::Skull),
            ("Saison 2", IconName::Folder),
            // « sort » et « art » se comparent en entier.
            ("Sorties", IconName::Folder),
            ("Articles", IconName::Folder),
        ] {
            assert_eq!(icone(nom), attendue, "{nom}");
        }
    }

    #[test]
    fn un_nom_inconnu_garde_sa_teinte() {
        assert_eq!(du_nom("Saison 2"), du_nom("saison  2"));
        let teintes: HashSet<String> = (1..30)
            .map(|rang| format!("{:?}", du_nom(&format!("Saison {rang}")).teinte))
            .collect();
        assert!(teintes.len() > 5, "{teintes:?}");
    }

    #[test]
    fn chaque_mot_connu_est_ecrit_une_fois_et_sans_accent() {
        let mut vus = HashSet::new();
        for mot in SIGNES.iter().flat_map(|(mots, ..)| *mots) {
            assert_eq!(cle(mot), *mot);
            assert!(vus.insert(mot), "« {mot} » est écrit deux fois");
        }
    }

    /// Un signe se distingue de sa tuile, en clair et en sombre.
    #[test]
    fn chaque_teinte_se_lit_sur_sa_tuile() {
        let clarte = |couleur: Hsla| {
            let couleur = Rgba::from(couleur);
            let lineaire = |c: f32| {
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * lineaire(couleur.r)
                + 0.7152 * lineaire(couleur.g)
                + 0.0722 * lineaire(couleur.b)
        };
        for couleurs in [Colors::light(), Colors::dark()] {
            for teinte in Teinte::LIBRES.into_iter().chain([Gris]) {
                let tuile = over(teinte.voile(), couleurs.surface);
                let (a, b) = (clarte(tuile), clarte(teinte.encre(&couleurs)));
                let contraste = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(contraste >= 3.5, "{teinte:?} : {contraste}");
            }
        }
    }
}
