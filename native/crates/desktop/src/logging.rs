//! The application log.
//!
//! Every record goes to standard error, as the application always printed
//! there, and to the profile's log file, so the messages of an instance
//! nobody watched (a test, a capture) can still be read afterwards. The
//! framework reports its own failures through the same `log` facade, so they
//! land in the same place.

use crate::profile::Profile;
use crate::remote::Hub;
use control::api::{Event, LogLevel, LogLine, Topic};
use log::{Level, LevelFilter, Log, Metadata, Record};
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// A log larger than this at launch is moved aside to `desktop.log.1`,
/// replacing the previous one, so two files at most are ever kept.
const ROTATE_AT: u64 = 1024 * 1024;
/// Bytes one launch may add to the file. A record repeated every frame must
/// not fill the disk; standard error still receives everything.
const LAUNCH_BUDGET: u64 = 8 * 1024 * 1024;

struct Sink {
    file: Option<Mutex<Budgeted>>,
}

struct Budgeted {
    file: File,
    left: u64,
}

impl Budgeted {
    fn write(&mut self, line: &str) {
        let length = line.len() as u64;
        if self.left == 0 {
            return;
        }
        if length > self.left {
            let _ = self
                .file
                .write_all(b"(the log reached its size limit for this launch)\n");
            self.left = 0;
            return;
        }
        if self.file.write_all(line.as_bytes()).is_ok() {
            self.left -= length;
        }
    }
}

/// The application's own records from `Info` up; the framework's from `Warn`
/// up, as its informational records describe its internals.
fn threshold(target: &str) -> Level {
    if target == env!("CARGO_CRATE_NAME")
        || target.starts_with(concat!(env!("CARGO_CRATE_NAME"), "::"))
    {
        Level::Info
    } else {
        Level::Warn
    }
}

impl Log for Sink {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= threshold(metadata.target())
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let ms = now_ms();
        let line = format_line(ms, record.level(), record.target(), record.args());
        eprint!("{line}");
        self.append(&line);
        if let Some(hub) = FORWARD.get()
            && hub.wants(Topic::Log)
        {
            hub.emit(Event::Log(LogLine {
                time: timestamp(ms),
                level: level(record.level()),
                target: record.target().to_string(),
                message: record.args().to_string(),
            }));
        }
    }

    fn flush(&self) {
        if let Some(file) = &self.file
            && let Ok(mut file) = file.lock()
        {
            let _ = file.file.flush();
        }
    }
}

impl Sink {
    fn append(&self, line: &str) {
        if let Some(file) = &self.file
            && let Ok(mut file) = file.lock()
        {
            file.write(line);
        }
    }
}

static SINK: OnceLock<Sink> = OnceLock::new();
/// The control surface's events, once it runs: subscribers of `log` read the records there.
static FORWARD: OnceLock<Arc<Hub>> = OnceLock::new();

/// Sends every record from now on to the subscribers of the `log` topic too.
pub fn forward_to(hub: Arc<Hub>) {
    let _ = FORWARD.set(hub);
}

fn level(level: Level) -> LogLevel {
    match level {
        Level::Error => LogLevel::Error,
        Level::Warn => LogLevel::Warn,
        Level::Info => LogLevel::Info,
        Level::Debug => LogLevel::Debug,
        Level::Trace => LogLevel::Trace,
    }
}

/// Installs the log, writing into `profile`'s log file when there is one.
/// Records also reach standard error when the file cannot be opened.
pub fn init(profile: Option<&Profile>) {
    let file = profile.and_then(|profile| match open(&profile.log()) {
        Ok(file) => Some(Mutex::new(Budgeted {
            file,
            left: LAUNCH_BUDGET,
        })),
        Err(error) => {
            eprintln!(
                "the log file {} could not be opened: {error}",
                profile.log().display()
            );
            None
        }
    });
    let sink = SINK.get_or_init(|| Sink { file });
    if log::set_logger(sink).is_ok() {
        log::set_max_level(LevelFilter::Info);
    }
    // A panic is the record that matters most: it goes into the file with its
    // backtrace, and the default report still reaches standard error.
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        if let Some(sink) = SINK.get() {
            let message = format!("{panic}\n{}", std::backtrace::Backtrace::force_capture());
            sink.append(&format_line(
                now_ms(),
                Level::Error,
                env!("CARGO_CRATE_NAME"),
                &format_args!("{message}"),
            ));
        }
        report(panic);
    }));
}

/// Opens the log for appending, after moving a large one aside.
fn open(path: &Path) -> std::io::Result<File> {
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)?;
    }
    if std::fs::metadata(path).is_ok_and(|metadata| metadata.len() > ROTATE_AT) {
        std::fs::rename(path, path.with_extension("log.1"))?;
    }
    OpenOptions::new().create(true).append(true).open(path)
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or_default()
}

fn format_line(ms: i64, level: Level, target: &str, message: &std::fmt::Arguments) -> String {
    format!("{} {level:<5} {target}: {message}\n", timestamp(ms))
}

/// UTC time as `2026-12-10T02:30:00.123Z`, from Unix milliseconds. The log
/// and Hideout's crash reports write time the same way.
pub(crate) fn timestamp(ms: i64) -> String {
    let (days, ms_of_day) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000));
    let (year, month, day) = civil_date(days);
    let seconds = ms_of_day / 1000;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
        ms_of_day % 1000
    )
}

/// The proleptic Gregorian date of a day counted from 1970-01-01 (Howard
/// Hinnant's `civil_from_days`).
fn civil_date(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::{Budgeted, ROTATE_AT, format_line, open, threshold, timestamp};
    use log::Level;

    #[test]
    fn timestamps_are_utc_with_milliseconds() {
        assert_eq!(timestamp(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(timestamp(951_782_400_123), "2000-02-29T00:00:00.123Z");
        assert_eq!(timestamp(1_796_872_245_678), "2026-12-10T03:10:45.678Z");
        assert_eq!(timestamp(-1), "1969-12-31T23:59:59.999Z");
    }

    #[test]
    fn a_line_names_its_time_level_and_source() {
        assert_eq!(
            format_line(0, Level::Error, "desktop", &format_args!("lost {}", 1)),
            "1970-01-01T00:00:00.000Z ERROR desktop: lost 1\n"
        );
    }

    #[test]
    fn the_control_surface_reads_the_lines_this_log_writes() {
        use control::api::{LogLevel, LogLine};
        let line = format_line(
            1_796_872_245_678,
            Level::Warn,
            "desktop::shell",
            &format_args!("lost {}", 2),
        );
        assert_eq!(
            LogLine::parse_log(&line),
            [LogLine {
                time: "2026-12-10T03:10:45.678Z".into(),
                level: LogLevel::Warn,
                target: "desktop::shell".into(),
                message: "lost 2".into(),
            }]
        );
        assert_eq!(super::level(Level::Error), LogLevel::Error);
    }

    #[test]
    fn the_framework_reports_only_its_warnings() {
        // the crate's own name: the binary is `calque` since 20 December 2026
        assert_eq!(threshold(env!("CARGO_CRATE_NAME")), Level::Info);
        assert_eq!(threshold(concat!(env!("CARGO_CRATE_NAME"), "::runtime")), Level::Info);
        assert_eq!(threshold(concat!(env!("CARGO_CRATE_NAME"), "_other")), Level::Warn);
        assert_eq!(threshold("gpui::window"), Level::Warn);
    }

    #[test]
    fn a_large_log_is_moved_aside_at_launch() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("logs").join("desktop.log");
        drop(open(&path).unwrap());
        std::fs::write(&path, vec![b'x'; ROTATE_AT as usize + 1]).unwrap();

        drop(open(&path).unwrap());

        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
        assert_eq!(
            std::fs::metadata(path.with_extension("log.1"))
                .unwrap()
                .len(),
            ROTATE_AT + 1
        );
    }

    #[test]
    fn a_launch_stops_writing_at_its_budget() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("desktop.log");
        let mut file = Budgeted {
            file: open(&path).unwrap(),
            left: 10,
        };
        file.write("12345\n");
        file.write("this line is too long\n");
        file.write("more\n");
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "12345\n(the log reached its size limit for this launch)\n"
        );
    }
}
