//! The service's times, read as instants.
//!
//! The core writes `datetime.now().isoformat(timespec="seconds")`: the local
//! clock time of the machine it runs on, with no offset. The application
//! runs on the same machine, so it reads those times in the system's time
//! zone. A run is named after the moment it started, to the second and,
//! since 17 December 2026, to the millisecond: `20261217-031606-946`.

use jiff::civil::DateTime;
use jiff::tz::TimeZone;

/// Milliseconds since the Unix epoch.
pub type EpochMs = i64;

/// `2026-12-17T03:16:17` in `zone`, in milliseconds since the epoch. A
/// time that does not parse, or names no instant in `zone`, gives `None`.
pub fn local(text: &str, zone: &TimeZone) -> Option<EpochMs> {
    let civil: DateTime = text.trim().parse().ok()?;
    instant(civil, zone)
}

/// When the run named `run` started, in `zone`: `20261217-031606` or
/// `20261217-031606-946`.
pub fn run_started(run: &str, zone: &TimeZone) -> Option<EpochMs> {
    let mut parts = run.split('-');
    let (date, clock) = (parts.next()?, parts.next()?);
    let millis = match parts.next() {
        Some(millis) => digits(millis, 3)?,
        None => 0,
    };
    if parts.next().is_some() || date.len() != 8 || clock.len() != 6 {
        return None;
    }
    let civil = DateTime::new(
        i16::try_from(digits(&date[0..4], 4)?).ok()?,
        i8::try_from(digits(&date[4..6], 2)?).ok()?,
        i8::try_from(digits(&date[6..8], 2)?).ok()?,
        i8::try_from(digits(&clock[0..2], 2)?).ok()?,
        i8::try_from(digits(&clock[2..4], 2)?).ok()?,
        i8::try_from(digits(&clock[4..6], 2)?).ok()?,
        i32::try_from(millis).ok()? * 1_000_000,
    )
    .ok()?;
    instant(civil, zone)
}

/// A run's time: when it ended when the service recorded it, else when it
/// started, from its name.
pub fn run_time(run: &str, ended: Option<&str>, zone: &TimeZone) -> Option<EpochMs> {
    ended
        .and_then(|ended| local(ended, zone))
        .or_else(|| run_started(run, zone))
}

fn digits(text: &str, count: usize) -> Option<u32> {
    (text.len() == count && text.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

fn instant(civil: DateTime, zone: &TimeZone) -> Option<EpochMs> {
    // A clock time skipped or repeated by a daylight saving change takes
    // the zone's usual reading of it.
    Some(zone.to_timestamp(civil).ok()?.as_millisecond())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paris() -> TimeZone {
        TimeZone::get("Europe/Paris").unwrap()
    }

    #[test]
    fn a_local_time_is_read_in_the_zone_given() {
        // 03:16:17 in Paris in December is 02:16:17 UTC.
        let utc = local("2026-12-17T02:16:17", &TimeZone::UTC).unwrap();
        assert_eq!(local("2026-12-17T03:16:17", &paris()), Some(utc));
        assert_eq!(local("yesterday", &paris()), None);
        assert_eq!(local("", &paris()), None);
    }

    #[test]
    fn a_run_s_name_gives_when_it_started() {
        let zone = TimeZone::UTC;
        let second = local("2026-12-17T03:16:06", &zone).unwrap();
        assert_eq!(run_started("20261217-031606", &zone), Some(second));
        assert_eq!(
            run_started("20261217-031606-946", &zone),
            Some(second + 946)
        );
        for broken in [
            "2026121-031606",
            "20261217-0316",
            "20261217-031606-94",
            "x",
            "",
        ] {
            assert_eq!(run_started(broken, &zone), None, "{broken}");
        }
        assert_eq!(run_started("20261317-031606", &zone), None);
    }

    #[test]
    fn a_run_s_time_prefers_its_end() {
        let zone = TimeZone::UTC;
        let end = local("2026-12-17T03:16:17", &zone);
        assert_eq!(
            run_time("20261217-031606-946", Some("2026-12-17T03:16:17"), &zone),
            end
        );
        assert_eq!(
            run_time("20261217-031606", None, &zone),
            run_started("20261217-031606", &zone)
        );
    }
}
