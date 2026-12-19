//! The person's calendar, read from the operating system: the time zone, and
//! whether clock times use 12 or 24 hours and dates put the day first.
//!
//! On Windows the style comes from the user's regional format (Settings,
//! Time and language), so a 24-hour clock chosen there applies here. Other
//! systems keep the reference's American writing until their reading is
//! built.

use super::format::{Calendar, Style};
use jiff::tz::TimeZone;

impl Calendar {
    /// The system's time zone and writing style.
    pub fn system() -> Self {
        Self::new(TimeZone::system(), Style::system())
    }
}

impl Style {
    /// How the system writes times and dates.
    pub fn system() -> Self {
        read().unwrap_or(Self::MONTH_FIRST_12H)
    }

    /// The style a regional format's short time and short date patterns
    /// describe, in Windows' notation: "h:mm tt" or "HH:mm", "M/d/yyyy" or
    /// "dd/MM/yyyy". Text quoted in a pattern is literal and ignored.
    pub fn from_patterns(time: &str, date: &str) -> Self {
        let time = unquoted(time);
        let date = unquoted(date);
        let day_first = match (date.find('d'), date.find('M')) {
            (Some(day), Some(month)) => day < month,
            _ => false,
        };
        Self {
            hour24: time.contains('H'),
            pad_hour: time.contains("HH") || time.contains("hh"),
            day_first,
        }
    }
}

/// A pattern without its quoted literal text.
fn unquoted(pattern: &str) -> String {
    let mut quoted = false;
    pattern
        .chars()
        .filter(|character| {
            if *character == '\'' {
                quoted = !quoted;
                return false;
            }
            !quoted
        })
        .collect()
}

#[cfg(windows)]
fn read() -> Option<Style> {
    use windows_sys::Win32::Globalization::{
        LOCALE_SSHORTDATE, LOCALE_SSHORTTIME, LOCALE_STIMEFORMAT,
    };
    let time = locale_text(LOCALE_SSHORTTIME).or_else(|| locale_text(LOCALE_STIMEFORMAT))?;
    let date = locale_text(LOCALE_SSHORTDATE).unwrap_or_default();
    Some(Style::from_patterns(&time, &date))
}

#[cfg(not(windows))]
fn read() -> Option<Style> {
    None
}

/// A text of the user's regional format.
#[cfg(windows)]
fn locale_text(kind: u32) -> Option<String> {
    use windows_sys::Win32::Globalization::GetLocaleInfoEx;
    // Patterns are short; Windows caps them at 80 characters.
    let mut buffer = [0u16; 128];
    // SAFETY: the buffer outlives the call and its length is the one passed.
    // A null locale name is the user's default locale.
    let written = unsafe {
        GetLocaleInfoEx(
            std::ptr::null(),
            kind,
            buffer.as_mut_ptr(),
            buffer.len() as i32,
        )
    };
    // The count includes the terminating null; zero is a failure.
    let length = usize::try_from(written).ok()?.checked_sub(1)?;
    (length > 0).then(|| String::from_utf16_lossy(&buffer[..length]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regional_patterns_give_the_clock_and_the_date_order() {
        let cases = [
            // The American writing.
            ("h:mm tt", "M/d/yyyy", Style::MONTH_FIRST_12H),
            // Day first on a 24-hour clock, with slashes or dots.
            ("HH:mm", "dd/MM/yyyy", Style::DAY_FIRST_24H),
            ("HH:mm", "dd.MM.yyyy", Style::DAY_FIRST_24H),
            // The year first: the month comes before the day.
            (
                "HH:mm",
                "yyyy-MM-dd",
                Style {
                    hour24: true,
                    pad_hour: true,
                    day_first: false,
                },
            ),
            // A 24-hour clock without padding, spaced date parts.
            (
                "H:mm",
                "d. M. yyyy",
                Style {
                    hour24: true,
                    pad_hour: false,
                    day_first: true,
                },
            ),
            // A padded 12-hour clock with the day first.
            (
                "hh:mm tt",
                "d/MM/yyyy",
                Style {
                    hour24: false,
                    pad_hour: true,
                    day_first: true,
                },
            ),
        ];
        for (time, date, expected) in cases {
            assert_eq!(Style::from_patterns(time, date), expected, "{time} {date}");
        }
    }

    #[test]
    fn quoted_text_in_a_pattern_is_ignored() {
        // A literal "h" or "d" in quotes says nothing about the format.
        let style = Style::from_patterns("HH 'h' mm", "'day' M/d/yyyy");
        assert_eq!(
            style,
            Style {
                hour24: true,
                pad_hour: true,
                day_first: false,
            }
        );
        assert_eq!(unquoted("H'H'h''m"), "Hhm");
    }

    #[test]
    fn an_empty_or_unknown_pattern_keeps_the_reference_style() {
        assert_eq!(Style::from_patterns("", ""), Style::MONTH_FIRST_12H);
    }

    #[test]
    fn the_system_calendar_can_be_read() {
        // What it says depends on the machine; reading it must not fail.
        let calendar = Calendar::system();
        let label = super::super::format::clock_time(Some(1_796_904_000_000), &calendar);
        assert!(label.is_some_and(|text| text.contains(':')));
    }
}
