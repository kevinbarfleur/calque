//! Le journal : un fichier où l'application écrit ce qui s'est passé, pour comprendre une panne.

use std::fs::File;
use std::io::Write as _;
use std::path::Path;
use std::sync::Mutex;

struct Journal(Mutex<File>);

impl log::Log for Journal {
    fn enabled(&self, infos: &log::Metadata) -> bool {
        // Les bibliothèques ne parlent que pour prévenir ; Calque dit aussi ce qu'il fait.
        let limite = if infos.target().starts_with("calque") || infos.target().starts_with("live") {
            log::LevelFilter::Info
        } else {
            log::LevelFilter::Warn
        };
        infos.level() <= limite
    }

    fn log(&self, ligne: &log::Record) {
        if !self.enabled(ligne.metadata()) {
            return;
        }
        let quand = jiff::Zoned::now().strftime("%Y-%m-%d %H:%M:%S");
        if let Ok(mut fichier) = self.0.lock() {
            let _ = writeln!(
                fichier,
                "{quand} {} {} : {}",
                ligne.level(),
                ligne.target(),
                ligne.args()
            );
        }
    }

    fn flush(&self) {}
}

/// Commence le journal dans `dossier`. Il repart de zéro à chaque lancement ; le précédent reste à
/// côté. Une panne s'y écrit aussi.
pub fn commencer(dossier: &Path) {
    let fichier = dossier.join("journal.txt");
    let _ = std::fs::create_dir_all(dossier);
    let _ = std::fs::rename(&fichier, dossier.join("journal-precedent.txt"));
    let Ok(ouvert) = File::create(&fichier) else {
        return;
    };
    if log::set_boxed_logger(Box::new(Journal(Mutex::new(ouvert)))).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    let avant = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panne| {
        log::error!(
            "panne : {panne}\n{}",
            std::backtrace::Backtrace::force_capture()
        );
        avant(panne);
    }));
}
