//! What bacnetio tells the person besides the answers of the pages: notes, warnings, where it
//! listens (docs/concept-app-window.md section 9.5). Kept in memory for the Messages view and, when
//! the data folder is known, appended to `bacnetio.log` there. On Windows the program has no
//! console, so this is where these lines are read; elsewhere they also go to the terminal.

use std::collections::VecDeque;
use std::fmt::Display;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use serde::Serialize;

use crate::locked;
use crate::unix_time;

/// The lines kept in memory.
pub const KEPT: usize = 500;
/// The file in the data folder; the one before it is `bacnetio.log.1`.
pub const LOG_FILE: &str = "bacnetio.log";
/// The file is cut when it has this many bytes.
const LOG_LIMIT: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Info,
    Warning,
    Error,
}

impl Level {
    /// The level a line names at its start: "Warning: ...", "Error: ..."; any other line is
    /// information (the "Note: ..." lines too).
    pub fn of(text: &str) -> Level {
        if text.starts_with("Warning") {
            Level::Warning
        } else if text.starts_with("Error") {
            Level::Error
        } else {
            Level::Info
        }
    }

    fn word(self) -> &'static str {
        match self {
            Level::Info => "info",
            Level::Warning => "warning",
            Level::Error => "error",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Message {
    pub id: u64,
    /// Milliseconds since 1970.
    pub at: u64,
    pub level: Level,
    pub text: String,
}

/// What `GET /api/messages` answers.
#[derive(Debug, Serialize)]
pub struct Answer {
    /// This start of the server, as for the traffic: a page that sees it change asks again from the
    /// beginning.
    pub run: u64,
    /// The `after` to ask with next.
    pub next: u64,
    pub entries: Vec<Message>,
}

struct Lines {
    last_id: u64,
    kept: VecDeque<Message>,
}

pub struct Messages {
    run: u64,
    lines: Mutex<Lines>,
    /// The file the lines are appended to; none without a data folder.
    file: Mutex<Option<PathBuf>>,
}

impl Messages {
    fn new() -> Self {
        Messages {
            run: unix_time::millis(SystemTime::now()),
            lines: Mutex::new(Lines {
                last_id: 0,
                kept: VecDeque::new(),
            }),
            file: Mutex::new(None),
        }
    }

    /// Appends the lines from now on to `bacnetio.log` in `folder`.
    pub fn keep_in(&self, folder: &Path) {
        *locked(&self.file) = Some(folder.join(LOG_FILE));
    }

    pub fn record(&self, at: u64, level: Level, text: &str) {
        {
            let mut lines = locked(&self.lines);
            lines.last_id += 1;
            let id = lines.last_id;
            lines.kept.push_back(Message {
                id,
                at,
                level,
                text: text.to_string(),
            });
            if lines.kept.len() > KEPT {
                lines.kept.pop_front();
            }
        }
        let file = locked(&self.file).clone();
        if let Some(path) = file
            && let Err(error) = append(&path, &file_line(at, level, text), LOG_LIMIT)
        {
            // told once: the next line would fail the same way
            *locked(&self.file) = None;
            self.record(
                at,
                Level::Warning,
                &format!("Warning: cannot write {}: {error}", path.display()),
            );
        }
    }

    /// The lines after `after`, the `next` of an earlier answer; every line kept when `after` is
    /// not behind the last one (a page from before a restart).
    pub fn since(&self, after: u64) -> Answer {
        let lines = locked(&self.lines);
        let after = if after > lines.last_id { 0 } else { after };
        Answer {
            run: self.run,
            next: lines.last_id,
            entries: lines
                .kept
                .iter()
                .filter(|line| line.id > after)
                .cloned()
                .collect(),
        }
    }
}

/// The messages of this process: lines come from functions that have no state to hold them (the
/// commands run without a server).
pub fn global() -> &'static Messages {
    static MESSAGES: OnceLock<Messages> = OnceLock::new();
    MESSAGES.get_or_init(Messages::new)
}

fn record_now(level: Level, text: &str) {
    global().record(unix_time::millis(SystemTime::now()), level, text);
}

/// A line to the terminal's error output, if there is one, and to the messages. Its level is the
/// one the text names at its start.
pub fn write_notice(text: impl Display) {
    let text = text.to_string();
    let _ = writeln!(io::stderr(), "{text}");
    record_now(Level::of(&text), &text);
}

/// A line to the terminal's standard output, if there is one, and to the messages.
pub fn write_announce(text: impl Display) {
    let text = text.to_string();
    // a closed pipe or no console at all ends the printing, not the program
    let _ = writeln!(io::stdout(), "{text}");
    record_now(Level::of(&text), &text);
}

/// `eprintln!` that also lands in the Messages view and the file.
macro_rules! notice {
    ($($arg:tt)*) => {
        $crate::messages::write_notice(format_args!($($arg)*))
    };
}
pub(crate) use notice;

/// `println!` that also lands in the Messages view and the file.
macro_rules! announce {
    ($($arg:tt)*) => {
        $crate::messages::write_announce(format_args!($($arg)*))
    };
}
pub(crate) use announce;

/// A line of the file: "2026-12-18T14:02:11Z warning text".
fn file_line(at: u64, level: Level, text: &str) -> String {
    format!("{} {} {text}\n", utc_text(at / 1000), level.word())
}

/// Seconds since 1970 as "2026-12-18T14:02:11Z".
fn utc_text(seconds: u64) -> String {
    let (day, time) = (seconds / 86_400, seconds % 86_400);
    // civil date from the day count (days since 1970-01-01), after Howard Hinnant
    let z = day as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day_of_month = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day_of_month:02}T{:02}:{:02}:{:02}Z",
        time / 3600,
        time % 3600 / 60,
        time % 60
    )
}

/// Appends `line` to the file; a file that has `limit` bytes already becomes `<file>.1` first.
fn append(path: &Path, line: &str, limit: u64) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    if fs::metadata(path).is_ok_and(|meta| meta.len() >= limit) {
        let mut older = path.as_os_str().to_owned();
        older.push(".1");
        fs::rename(path, older)?;
    }
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(line.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("bacnetio-messages-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn a_line_names_its_level_at_its_start() {
        assert_eq!(
            Level::of("Warning: cannot save the write log"),
            Level::Warning
        );
        assert_eq!(Level::of("Error: no port"), Level::Error);
        assert_eq!(Level::of("Note: the plugin moved"), Level::Info);
        assert_eq!(
            Level::of("bacnetio is running at http://127.0.0.1:8081/"),
            Level::Info
        );
    }

    #[test]
    fn only_the_latest_lines_are_kept_and_ask_for_what_is_new() {
        let messages = Messages::new();
        for number in 1..=KEPT + 20 {
            messages.record(number as u64, Level::Info, &format!("line {number}"));
        }
        let all = messages.since(0);
        assert_eq!(all.entries.len(), KEPT);
        assert_eq!(all.entries[0].text, "line 21");
        assert_eq!(all.next, (KEPT + 20) as u64);
        messages.record(1, Level::Warning, "Warning: new");
        let news = messages.since(all.next);
        assert_eq!(news.entries.len(), 1);
        assert_eq!(news.entries[0].level, Level::Warning);
    }

    #[test]
    fn an_after_beyond_the_last_line_is_of_an_earlier_start() {
        let messages = Messages::new();
        messages.record(1, Level::Info, "one");
        assert_eq!(messages.since(99).entries.len(), 1);
    }

    #[test]
    fn the_lines_go_to_the_file_in_the_data_folder() {
        let dir = folder("file");
        let messages = Messages::new();
        messages.keep_in(&dir);
        messages.record(1_766_066_531_000, Level::Warning, "Warning: a thing");
        let text = fs::read_to_string(dir.join(LOG_FILE)).unwrap();
        assert_eq!(text, "2025-12-18T14:02:11Z warning Warning: a thing\n");
    }

    #[test]
    fn a_full_file_becomes_the_old_one_and_a_new_one_starts() {
        let dir = folder("cut");
        let path = dir.join(LOG_FILE);
        append(&path, "first\n", 10).unwrap();
        append(&path, "second line\n", 10).unwrap();
        append(&path, "third\n", 10).unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("bacnetio.log.1")).unwrap(),
            "first\nsecond line\n"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "third\n");
    }

    #[test]
    fn a_file_that_cannot_be_written_is_told_once_and_the_lines_stay_in_memory() {
        let messages = Messages::new();
        let blocker = folder("blocked").join("a-file");
        fs::write(&blocker, "").unwrap();
        messages.keep_in(&blocker);
        messages.record(1, Level::Info, "one");
        messages.record(2, Level::Info, "two");
        let kept = messages.since(0).entries;
        let told = kept
            .iter()
            .filter(|line| line.text.contains("cannot write"))
            .count();
        assert_eq!((kept.len(), told), (3, 1));
    }

    #[test]
    fn the_date_of_a_moment_is_right_around_a_leap_day() {
        assert_eq!(utc_text(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc_text(1_709_164_800), "2024-02-29T00:00:00Z");
        assert_eq!(utc_text(1_709_251_199), "2024-02-29T23:59:59Z");
    }
}
