//! Ailleurs que sous Windows, il n'y a pas de moteur de pages : Calque propose de les ouvrir à part.

use super::{Etat, Ordre, Raccourci};
use std::path::PathBuf;

pub struct Moteur;

impl Moteur {
    pub fn demarrer(_: isize, _: PathBuf, _: bool, _: impl Fn(Raccourci) + Send + 'static) -> Self {
        Self
    }

    pub fn ordonner(&self, _: Ordre) {}

    pub fn recommencer(&self) {}

    pub fn rater(&self, _: String) {}

    pub fn moment(&self) -> f64 {
        0.
    }

    pub fn etat(&self) -> Etat {
        Etat::Absent("les pages ne se montrent dans Calque que sous Windows".to_string())
    }
}
