//! Les dates, comme on les dit : « 5m ago », « yesterday at 14:05 », « 24 Dec at 14:05 ».

use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};

const MOIS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const MOIS_ENTIERS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const JOURS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// Lit une date écrite avec son fuseau (`2026-12-24T22:10:00Z`).
pub fn lire(texte: &str) -> Option<Timestamp> {
    texte.trim().parse().ok()
}

/// La date au début d'un nom de dossier (`2026-12-24-2210-world`), en temps universel.
pub fn dans_un_nom(nom: &str) -> Option<Timestamp> {
    let mut parts = nom.split('-');
    let mut nombre = |longueur: usize| {
        let part = parts.next()?;
        (part.len() == longueur).then(|| part.parse::<i16>().ok())?
    };
    let (annee, mois, jour) = (nombre(4)?, nombre(2)?, nombre(2)?);
    let heure = nombre(4)?;
    let date = DateTime::new(
        annee,
        i8::try_from(mois).ok()?,
        i8::try_from(jour).ok()?,
        i8::try_from(heure / 100).ok()?,
        i8::try_from(heure % 100).ok()?,
        0,
        0,
    )
    .ok()?;
    Some(date.to_zoned(TimeZone::UTC).ok()?.timestamp())
}

/// Le nom daté d'une note : `2026-12-24-221000`, en temps universel. Avec les secondes, deux notes
/// commencées dans la même minute gardent chacune le leur.
pub fn pour_un_nom(quand: Timestamp) -> String {
    quand
        .to_zoned(TimeZone::UTC)
        .strftime("%Y-%m-%d-%H%M%S")
        .to_string()
}

/// Le nom daté d'un dépôt : à la minute, comme ceux que les agents écrivent.
pub fn pour_un_depot(quand: Timestamp) -> String {
    quand.strftime("%Y-%m-%d-%H%M").to_string()
}

/// Depuis combien de temps, en quelques lettres, pour une liste : « 5 min », « 2 h », « 3 d ».
pub fn court(quand: Timestamp, maintenant: Timestamp) -> String {
    let secondes = maintenant.as_second() - quand.as_second();
    match secondes {
        ..60 => "now".to_string(),
        60..3600 => format!("{}m", secondes / 60),
        3600..86_400 => format!("{}h", secondes / 3600),
        _ => format!("{}d", secondes / 86_400),
    }
}

/// Pareil, dans une phrase : « 5m ago », « just now ».
pub fn depuis(quand: Timestamp, maintenant: Timestamp) -> String {
    match court(quand, maintenant) {
        instant if instant == "now" => "just now".to_string(),
        duree => format!("{duree} ago"),
    }
}

/// Un moment d'un film ou d'un morceau, comme le montre son lecteur : « 1 min 05 ».
pub fn moment(secondes: f64) -> String {
    let secondes = secondes.max(0.) as u64;
    format!("{} min {:02}", secondes / 60, secondes % 60)
}

/// La date du jour, en toutes lettres : « Sunday 27 December ».
pub fn date_du_jour(maintenant: Timestamp) -> String {
    en_toutes_lettres(&maintenant.to_zoned(TimeZone::system()))
}

fn en_toutes_lettres(quand: &Zoned) -> String {
    let jour = JOURS[quand.weekday().to_monday_zero_offset().clamp(0, 6) as usize];
    let mois = MOIS_ENTIERS[(quand.month() - 1).clamp(0, 11) as usize];
    format!("{jour} {} {mois}", numero(quand))
}

/// Le jour d'une livraison, pour les grouper : « Today », « Yesterday », « 24 Dec ». Puis son heure.
pub fn jour_et_heure(quand: Timestamp, maintenant: Timestamp) -> (String, String) {
    let fuseau = TimeZone::system();
    let (quand, maintenant) = (quand.to_zoned(fuseau.clone()), maintenant.to_zoned(fuseau));
    (jour(&quand, &maintenant), heure(&quand))
}

fn heure(quand: &Zoned) -> String {
    format!("{:02}:{:02}", quand.hour(), quand.minute())
}

fn numero(quand: &Zoned) -> String {
    quand.day().to_string()
}

fn jour(quand: &Zoned, maintenant: &Zoned) -> String {
    if quand.date() == maintenant.date() {
        return "Today".to_string();
    }
    let hier = maintenant.yesterday();
    if hier.is_ok_and(|hier| hier.date() == quand.date()) {
        return "Yesterday".to_string();
    }
    let mois = MOIS[(quand.month() - 1).clamp(0, 11) as usize];
    if quand.year() == maintenant.year() {
        format!("{} {mois}", numero(quand))
    } else {
        format!("{} {mois} {}", numero(quand), quand.year())
    }
}

/// Le jour et l'heure, dans le fuseau de l'ordinateur.
pub fn long(quand: Timestamp, maintenant: Timestamp) -> String {
    let fuseau = TimeZone::system();
    dire(
        &quand.to_zoned(fuseau.clone()),
        &maintenant.to_zoned(fuseau),
    )
}

fn dire(quand: &Zoned, maintenant: &Zoned) -> String {
    let heure = heure(quand);
    match jour(quand, maintenant).as_str() {
        "Today" => format!("today at {heure}"),
        "Yesterday" => format!("yesterday at {heure}"),
        jour if quand.year() == maintenant.year() => format!("{jour} at {heure}"),
        jour => jour.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(texte: &str) -> Zoned {
        lire(texte).unwrap().to_zoned(TimeZone::UTC)
    }

    #[test]
    fn une_date_se_dit_selon_son_age() {
        let maintenant = a("2026-12-24T22:10:00Z");
        assert_eq!(
            dire(&a("2026-12-24T08:05:00Z"), &maintenant),
            "today at 08:05"
        );
        assert_eq!(
            dire(&a("2026-12-23T23:59:00Z"), &maintenant),
            "yesterday at 23:59"
        );
        assert_eq!(
            dire(&a("2026-12-01T10:00:00Z"), &maintenant),
            "1 Dec at 10:00"
        );
        assert_eq!(dire(&a("2025-07-14T10:00:00Z"), &maintenant), "14 Jul 2025");
    }

    #[test]
    fn un_jour_se_dit_pour_grouper() {
        let maintenant = a("2026-12-27T12:10:00Z");
        assert_eq!(en_toutes_lettres(&maintenant), "Sunday 27 December");
        assert_eq!(
            en_toutes_lettres(&a("2027-02-01T12:00:00Z")),
            "Monday 1 February"
        );
        for (quand, attendu) in [
            ("2026-12-27T00:01:00Z", "Today"),
            ("2026-12-26T23:59:00Z", "Yesterday"),
            ("2026-12-24T10:00:00Z", "24 Dec"),
            ("2025-12-24T10:00:00Z", "24 Dec 2025"),
        ] {
            assert_eq!(jour(&a(quand), &maintenant), attendu);
        }
    }

    #[test]
    fn un_age_tient_en_quelques_lettres() {
        let maintenant = lire("2026-12-24T22:10:00Z").unwrap();
        let depuis = |texte| court(lire(texte).unwrap(), maintenant);
        assert_eq!(depuis("2026-12-24T22:09:30Z"), "now");
        assert_eq!(depuis("2026-12-24T22:05:00Z"), "5m");
        assert_eq!(depuis("2026-12-24T20:00:00Z"), "2h");
        assert_eq!(depuis("2026-12-20T20:00:00Z"), "4d");
        let phrase = |texte| super::depuis(lire(texte).unwrap(), maintenant);
        assert_eq!(phrase("2026-12-24T20:00:00Z"), "2h ago");
        assert_eq!(phrase("2026-12-24T22:09:30Z"), "just now");
        // Une horloge en avance ne donne pas un âge négatif.
        assert_eq!(depuis("2026-12-24T23:00:00Z"), "now");
    }

    #[test]
    fn un_moment_se_dit_comme_dans_un_lecteur() {
        assert_eq!(moment(0.), "0 min 00");
        assert_eq!(moment(47.9), "0 min 47");
        assert_eq!(moment(3_725.), "62 min 05");
    }

    #[test]
    fn un_nom_de_dossier_porte_sa_date() {
        let quand = dans_un_nom("2026-12-24-2210-world").unwrap();
        assert_eq!(quand, lire("2026-12-24T22:10:00Z").unwrap());
        assert_eq!(dans_un_nom("2026-12-24"), None);
        assert_eq!(dans_un_nom("retours"), None);
        assert_eq!(dans_un_nom("2026-13-24-2210"), None);
        assert_eq!(pour_un_nom(quand), "2026-12-24-221000");
    }
}
