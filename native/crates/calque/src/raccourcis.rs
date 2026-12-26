//! Les raccourcis avec Ctrl. Ils marchent partout : dans Calque, dans une page, et les deux premiers
//! aussi pendant qu'on joue.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raccourci {
    /// Ctrl + Tab : le niveau, ou ce qu'on regardait avant lui.
    Basculer,
    /// Ctrl + P : une photo de la vue, jointe à la note.
    Photo,
    /// Ctrl + un chiffre : la vue à cette place du bouton, à partir de zéro.
    Vue(usize),
}

/// Ce qu'écrit chaque touche de la rangée des chiffres, sans Maj : un chiffre, ou un signe sur un
/// clavier français ou belge.
const CHIFFRES: [&str; 9] = ["1&", "2é", "3\"", "4'", "5(", "6-§", "7è", "8_!", "9ç"];

impl Raccourci {
    /// Celui d'une touche, par son nom.
    pub fn du_nom(touche: &str) -> Option<Self> {
        match touche {
            "tab" => return Some(Self::Basculer),
            "p" => return Some(Self::Photo),
            _ => {}
        }
        let signe = touche
            .chars()
            .next()
            .filter(|_| touche.chars().count() == 1)?;
        let rang = CHIFFRES.iter().position(|signes| signes.contains(signe))?;
        Some(Self::Vue(rang))
    }

    /// Celui d'une touche, par son numéro dans Windows : le même sur tous les claviers.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn du_numero(touche: u32) -> Option<Self> {
        match touche {
            0x09 => Some(Self::Basculer),
            0x50 => Some(Self::Photo),
            // La rangée du haut, puis le pavé numérique.
            0x31..=0x39 => Some(Self::Vue(touche as usize - 0x31)),
            0x61..=0x69 => Some(Self::Vue(touche as usize - 0x61)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_clavier_francais_a_les_memes_raccourcis() {
        assert_eq!(Raccourci::du_nom("tab"), Some(Raccourci::Basculer));
        assert_eq!(Raccourci::du_nom("p"), Some(Raccourci::Photo));
        assert_eq!(Raccourci::du_nom("1"), Some(Raccourci::Vue(0)));
        assert_eq!(Raccourci::du_nom("&"), Some(Raccourci::Vue(0)));
        assert_eq!(Raccourci::du_nom("é"), Some(Raccourci::Vue(1)));
        assert_eq!(Raccourci::du_nom("ç"), Some(Raccourci::Vue(8)));
        for autre in ["0", "à", "c", "enter", "f1", ""] {
            assert_eq!(Raccourci::du_nom(autre), None, "« {autre} »");
        }
    }

    #[test]
    fn windows_les_nomme_par_leur_numero() {
        assert_eq!(Raccourci::du_numero(0x09), Some(Raccourci::Basculer));
        assert_eq!(Raccourci::du_numero(0x50), Some(Raccourci::Photo));
        assert_eq!(Raccourci::du_numero(0x32), Some(Raccourci::Vue(1)));
        assert_eq!(Raccourci::du_numero(0x69), Some(Raccourci::Vue(8)));
        assert_eq!(Raccourci::du_numero(0x30), None);
        assert_eq!(Raccourci::du_numero(0x60), None);
    }
}
