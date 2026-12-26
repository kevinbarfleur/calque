//! Le lien avec le jeu qui tourne : où est le joueur ou ce que le jeu dit de lui-même, et où l'emmener.
//!
//! Calque ouvre une porte sur l'ordinateur lui-même, jamais sur le réseau, et donne son numéro au
//! jeu (`--calque <port>`). De l'autre côté, `godot/calque.gd` s'y connecte. Chaque message est une
//! ligne : le jeu dit où est le joueur, ou où il en est dans ses propres mots ; Calque demande
//! d'emmener le joueur quelque part, ou prévient qu'il montre autre chose. Un jeu qui n'a pas ce
//! script marche quand même, sans ces choses.

use serde::Deserialize;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Ce que le jeu dit de lui-même ne doit pas remplir la note.
const MOTS_MAX: usize = 200;

/// Où est le joueur : ses pieds, en mètres du niveau, et la direction de son regard, en degrés comme
/// sur une boussole.
///
/// Un jeu en 2D n'a ni hauteur ni regard, et son `y` descend, comme `z` sur un plan vu de haut : c'est
/// là qu'il est rangé.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Position {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub cap: f64,
    /// Le jeu est en 2D.
    pub plat: bool,
}

/// Une ligne du jeu. Tout y est facultatif : un jeu sans joueur à suivre ne donne que ses mots.
#[derive(Deserialize)]
struct Message {
    x: Option<f64>,
    y: Option<f64>,
    z: Option<f64>,
    cap: Option<f64>,
    /// Où on en est, dans les mots du jeu : « combat 2, graine 42 ».
    ici: Option<String>,
}

impl Message {
    fn position(&self) -> Option<Position> {
        let (x, y) = (self.x?, self.y?);
        Some(match self.z {
            Some(z) => Position {
                x,
                y,
                z,
                cap: self.cap.unwrap_or_default(),
                plat: false,
            },
            None => Position {
                x,
                z: y,
                plat: true,
                ..Position::default()
            },
        })
    }
}

#[derive(Default)]
struct Partage {
    position: Mutex<Option<Position>>,
    mots: Mutex<String>,
    /// Le niveau, une fois connecté, et ce qu'on voulait lui dire avant.
    sortie: Mutex<(Option<TcpStream>, Vec<String>)>,
    fini: AtomicBool,
}

fn prendre<T>(verrou: &Mutex<T>) -> MutexGuard<'_, T> {
    verrou.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Lien {
    port: u16,
    partage: Arc<Partage>,
}

impl Lien {
    /// Ouvre la porte et attend le niveau.
    pub fn ouvrir() -> std::io::Result<Self> {
        let porte = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        // Sans attendre dessus : la porte se referme aussi quand personne n'est venu.
        porte.set_nonblocking(true)?;
        let port = porte.local_addr()?.port();
        let partage = Arc::new(Partage::default());
        let ecoute = partage.clone();
        std::thread::Builder::new()
            .name("lien".into())
            .spawn(move || ecouter(&porte, &ecoute))?;
        Ok(Self { port, partage })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Le niveau connaît Calque.
    pub fn est_branche(&self) -> bool {
        prendre(&self.partage.sortie).0.is_some()
    }

    pub fn position(&self) -> Option<Position> {
        *prendre(&self.partage.position)
    }

    /// Où on en est, dans les mots du jeu. Vide s'il n'en dit rien.
    pub fn mots(&self) -> String {
        prendre(&self.partage.mots).clone()
    }

    /// Emmène le joueur à cet endroit, dès que le niveau peut.
    pub fn aller(&self, [x, y, z]: [f64; 3]) {
        self.dire(serde_json::json!({ "aller": [x, y, z] }).to_string());
    }

    /// Dit au niveau si on le voit : caché, il se tait et ne dessine plus.
    pub fn montrer(&self, oui: bool) {
        self.dire(serde_json::json!({ "montre": oui }).to_string());
    }

    fn dire(&self, message: String) {
        let mut sortie = prendre(&self.partage.sortie);
        match &mut sortie.0 {
            // Un niveau qui s'en va n'est pas une erreur : Calque le verra fermé.
            Some(flux) => drop(flux.write_all(format!("{message}\n").as_bytes())),
            None => sortie.1.push(message),
        }
    }
}

impl Drop for Lien {
    fn drop(&mut self) {
        self.partage.fini.store(true, Ordering::Relaxed);
        if let Some(flux) = &prendre(&self.partage.sortie).0 {
            let _ = flux.shutdown(std::net::Shutdown::Both);
        }
    }
}

fn ecouter(porte: &TcpListener, partage: &Partage) {
    let flux = loop {
        if partage.fini.load(Ordering::Relaxed) {
            return;
        }
        match porte.accept() {
            Ok((flux, _)) => break flux,
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    };
    if let Err(erreur) = suivre(flux, partage) {
        log::warn!("lien avec le niveau : {erreur}");
    }
    prendre(&partage.sortie).0 = None;
}

fn suivre(mut flux: TcpStream, partage: &Partage) -> std::io::Result<()> {
    flux.set_nonblocking(false)?;
    flux.set_nodelay(true)?;
    // Un niveau figé ne doit pas figer Calque avec lui.
    flux.set_write_timeout(Some(Duration::from_millis(200)))?;
    let lecture = BufReader::new(flux.try_clone()?);
    {
        let mut sortie = prendre(&partage.sortie);
        for message in std::mem::take(&mut sortie.1) {
            flux.write_all(format!("{message}\n").as_bytes())?;
        }
        sortie.0 = Some(flux);
    }
    log::info!("le niveau est relié à la carte");
    for ligne in lecture.lines() {
        let Ok(message) = serde_json::from_str::<Message>(&ligne?) else {
            continue;
        };
        if let Some(position) = message.position() {
            *prendre(&partage.position) = Some(position);
        }
        if let Some(ici) = message.ici {
            let mots = ici.split_whitespace().collect::<Vec<_>>().join(" ");
            *prendre(&partage.mots) = mots.chars().take(MOTS_MAX).collect();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attendre(vrai: impl Fn() -> bool) -> bool {
        (0..100).any(|_| {
            let oui = vrai();
            if !oui {
                std::thread::sleep(Duration::from_millis(20));
            }
            oui
        })
    }

    #[test]
    fn le_niveau_dit_ou_est_le_joueur_et_calque_l_emmene() {
        let lien = Lien::ouvrir().unwrap();
        assert!(!lien.est_branche());
        // Demandé avant que le niveau ne soit là : il l'apprend en arrivant.
        lien.aller([1., 2., 3.]);
        let mut niveau = TcpStream::connect((Ipv4Addr::LOCALHOST, lien.port())).unwrap();
        niveau
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut lecture = BufReader::new(niveau.try_clone().unwrap());
        let mut ligne = String::new();
        lecture.read_line(&mut ligne).unwrap();
        assert_eq!(ligne.trim(), r#"{"aller":[1.0,2.0,3.0]}"#);
        assert!(attendre(|| lien.est_branche()));

        niveau
            .write_all(b"n'importe quoi\n{\"x\":4.5,\"y\":25,\"z\":-30,\"cap\":90}\n")
            .unwrap();
        assert!(attendre(|| lien.position().is_some()));
        let position = lien.position().unwrap();
        assert_eq!(
            (position.x, position.y, position.z, position.cap),
            (4.5, 25., -30., 90.)
        );

        // Un jeu en 2D n'a que deux nombres, et le sien descend.
        niveau.write_all(b"{\"x\":640,\"y\":-12.5}\n").unwrap();
        assert!(attendre(|| lien.position().is_some_and(|ou| ou.plat)));
        let position = lien.position().unwrap();
        assert_eq!((position.x, position.y, position.z), (640., 0., -12.5));

        // Ou seulement ses mots, sur une ligne, jamais trop longs.
        assert_eq!(lien.mots(), "");
        let mots = |ici: &str| format!("{}\n", serde_json::json!({ "ici": ici }));
        niveau
            .write_all(mots(" combat 2,\n graine 42 ").as_bytes())
            .unwrap();
        assert!(attendre(|| lien.mots() == "combat 2, graine 42"));
        assert_eq!(lien.position(), Some(position), "la place ne change pas");
        niveau.write_all(mots(&"é".repeat(900)).as_bytes()).unwrap();
        assert!(attendre(|| lien.mots() == "é".repeat(MOTS_MAX)));
        niveau.write_all(mots("").as_bytes()).unwrap();
        assert!(attendre(|| lien.mots().is_empty()));

        lien.montrer(false);
        ligne.clear();
        lecture.read_line(&mut ligne).unwrap();
        assert_eq!(ligne.trim(), r#"{"montre":false}"#);
        drop((niveau, lecture));
        assert!(
            attendre(|| !lien.est_branche()),
            "un niveau parti n'est plus relié"
        );
    }
}
