//! The recording's backup file in the data folder, and the earlier recordings kept from it.
//!
//! A running recording is saved as `recording-utc.csv` (times in UTC). Values the person has not
//! saved or discarded are never deleted: when a new recording would take the place of the file, it
//! is set aside first as `recording-earlier-<number>.csv`, the number counting up. A file that
//! cannot be read as a recording is set aside as `recording-unreadable-<number>.csv` all the
//! same. Only beyond [`KEEP_EARLIER`] files of a kind do the oldest go, so the folder does not
//! grow without end. The order is the number, never a measured time: a clock set back must not
//! make the newest file the oldest.

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use serde::Serialize;

use crate::export::{self, Table};
use crate::replace_file::replace_file;

pub const BACKUP_FILE: &str = "recording-utc.csv";
/// More earlier recordings than this are not kept: the oldest go.
pub const KEEP_EARLIER: usize = 5;

const EARLIER_PREFIX: &str = "recording-earlier-";
const UNREADABLE_PREFIX: &str = "recording-unreadable-";
const SUFFIX: &str = ".csv";

/// What an earlier recording holds, for the page.
#[derive(Debug, Serialize, PartialEq)]
pub struct Earlier {
    /// Counts up with every recording set aside; names it in the routes.
    pub id: u64,
    pub from_ms: u64,
    pub to_ms: u64,
    pub rows: usize,
    pub points: usize,
}

/// The backup of the running session. The caller holds it locked from building the CSV to
/// writing it, so two saves never cross.
#[derive(Debug, Default)]
pub struct Backup {
    dir: Option<PathBuf>,
    /// The columns of the file this session wrote last; none while the file, if there is one,
    /// is from before.
    written: Option<Vec<String>>,
}

impl Backup {
    pub fn in_folder(dir: PathBuf) -> Self {
        Backup {
            dir: Some(dir),
            written: None,
        }
    }

    /// Saves the recording's CSV, or `None` for a recording without values. A file that holds
    /// values this CSV does not (an earlier session's, or a point since removed) is set aside
    /// first, and when that fails nothing is written: the values stay where they are.
    pub fn keep(&mut self, csv: Option<&str>) -> io::Result<()> {
        let Some(dir) = &self.dir else {
            return Ok(());
        };
        let columns = csv.and_then(first_record);
        if dir.join(BACKUP_FILE).exists() && !covers(columns.as_deref(), self.written.as_deref()) {
            set_aside(dir)?;
            self.written = None;
        }
        if let (Some(csv), Some(columns)) = (csv, columns) {
            fs::create_dir_all(dir)?;
            replace_file(&dir.join(BACKUP_FILE), csv)?;
            self.written = Some(columns);
        }
        Ok(())
    }

    /// The person cleared the values: their backup goes. A file this session did not write is
    /// not theirs to clear and is set aside instead.
    pub fn clear(&mut self) -> io::Result<()> {
        let Some(dir) = &self.dir else {
            return Ok(());
        };
        if self.written.is_none() {
            set_aside(dir)?;
        } else {
            match fs::remove_file(dir.join(BACKUP_FILE)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        self.written = None;
        Ok(())
    }
}

/// Whether a file written with the columns `old` loses nothing when `new` replaces it. Without
/// `old` the file is not ours and replaces nothing.
fn covers(new: Option<&[String]>, old: Option<&[String]>) -> bool {
    match (new, old) {
        (Some(new), Some(old)) => old.iter().all(|column| new.contains(column)),
        _ => false,
    }
}

/// Sets the backup of an earlier session aside, as the first thing a session does. Only a file
/// with nothing in it is removed.
pub fn set_aside(dir: &Path) -> io::Result<()> {
    let backup = dir.join(BACKUP_FILE);
    match fs::metadata(&backup) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
        Ok(meta) if meta.len() == 0 => return fs::remove_file(&backup),
        Ok(_) => {}
    }
    let prefix = if summary(0, &backup).is_some() {
        EARLIER_PREFIX
    } else {
        UNREADABLE_PREFIX
    };
    let number = numbers(dir, prefix).into_iter().max().unwrap_or(0) + 1;
    fs::rename(&backup, numbered_path(dir, prefix, number))?;
    prune(dir, prefix)
}

/// The earlier recordings, newest first.
pub fn list(dir: &Path) -> Vec<Earlier> {
    let mut found: Vec<Earlier> = numbers(dir, EARLIER_PREFIX)
        .into_iter()
        .filter_map(|id| summary(id, &numbered_path(dir, EARLIER_PREFIX, id)))
        .collect();
    found.sort_by_key(|earlier| std::cmp::Reverse(earlier.id));
    found
}

/// An earlier recording as the CSV of the page's export, in the viewer's time zone.
pub fn csv(dir: &Path, id: u64, offset_minutes: i32) -> Option<String> {
    let mut rows = Vec::new();
    let columns = read_rows(
        &numbered_path(dir, EARLIER_PREFIX, id),
        |seconds, values| {
            let time =
                export::date_time_text(UNIX_EPOCH + Duration::from_secs(seconds), offset_minutes);
            let mut fields = vec![time];
            fields.extend(values);
            rows.push(fields);
        },
    )?;
    let mut table = Table::new(&columns);
    table.rows = rows;
    Some(table.csv())
}

/// False if there is no such earlier recording.
pub fn discard(dir: &Path, id: u64) -> io::Result<bool> {
    match fs::remove_file(numbered_path(dir, EARLIER_PREFIX, id)) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn numbered_path(dir: &Path, prefix: &str, number: u64) -> PathBuf {
    dir.join(format!("{prefix}{number}{SUFFIX}"))
}

fn numbers(dir: &Path, prefix: &str) -> Vec<u64> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().into_string().ok()?;
            name.strip_prefix(prefix)?
                .strip_suffix(SUFFIX)?
                .parse()
                .ok()
        })
        .collect()
}

fn prune(dir: &Path, prefix: &str) -> io::Result<()> {
    let mut all = numbers(dir, prefix);
    all.sort_unstable_by_key(|number| std::cmp::Reverse(*number));
    for number in all.into_iter().skip(KEEP_EARLIER) {
        fs::remove_file(numbered_path(dir, prefix, number))?;
    }
    Ok(())
}

/// What the file holds, read line by line without keeping them.
fn summary(id: u64, path: &Path) -> Option<Earlier> {
    let (mut from, mut to, mut rows) = (u64::MAX, 0, 0);
    let columns = read_rows(path, |seconds, _| {
        from = from.min(seconds);
        to = to.max(seconds);
        rows += 1;
    })?;
    Some(Earlier {
        id,
        from_ms: from * 1000,
        to_ms: to * 1000,
        rows,
        points: columns.len() - 1,
    })
}

/// Hands every readable row (seconds since 1970, the values) to `each` and answers the title
/// row. `None` without a title row, without a single readable row, or when the file cannot be
/// opened. A row that is cut off by a crash, or anything else unreadable, is left out.
fn read_rows(path: &Path, mut each: impl FnMut(u64, Vec<String>)) -> Option<Vec<String>> {
    let mut records = Records {
        reader: BufReader::new(File::open(path).ok()?),
    };
    let columns = records.next().filter(|columns| columns.len() > 1)?;
    let mut any = false;
    for mut fields in records {
        let numbers = fields.get(1..).unwrap_or_default();
        if fields.len() != columns.len()
            || !numbers
                .iter()
                .all(|value| value.is_empty() || value.parse::<f64>().is_ok())
        {
            continue;
        }
        let Some(seconds) = export::parse_utc_date_time(&fields[0]) else {
            continue;
        };
        each(seconds, fields.split_off(1));
        any = true;
    }
    any.then_some(columns)
}

fn first_record(csv: &str) -> Option<Vec<String>> {
    Records {
        reader: csv.as_bytes(),
    }
    .next()
}

/// The lines of a CSV as written by `Table::csv` (or by a program that ends lines with a bare
/// line feed), split into fields. A last line without its line end is cut off and not returned,
/// and neither is anything after a read error.
struct Records<R> {
    reader: R,
}

impl<R: BufRead> Iterator for Records<R> {
    type Item = Vec<String>;

    fn next(&mut self) -> Option<Vec<String>> {
        let mut line = Vec::new();
        loop {
            self.reader.read_until(b'\n', &mut line).ok()?;
            if !line.ends_with(b"\n") {
                return None;
            }
            // a quoted field may hold a line break: the record goes on until the quotes are even
            if line.iter().filter(|byte| **byte == b'"').count() % 2 == 0 {
                break;
            }
        }
        let text = String::from_utf8_lossy(&line);
        let text = text.trim_start_matches('\u{FEFF}');
        let text = text.strip_suffix('\n').unwrap_or(text);
        Some(split_fields(text.strip_suffix('\r').unwrap_or(text)))
    }
}

fn split_fields(text: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ';' if !quoted => fields.push(std::mem::take(&mut field)),
            _ => field.push(character),
        }
    }
    fields.push(field);
    fields
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    const WHOLE: &str = "\u{FEFF}Time;7 Analog input 1 \"Supply; air\" (°C);7 Analog input 2 Return\r\n\
        2026-12-20 10:00:00;21.5;\r\n\
        2026-12-20 10:00:10;22;3\r\n";

    fn folder(name: &str) -> PathBuf {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "bacnetio-backup-{name}-{}-{number}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn summary_of(text: &str) -> Option<Earlier> {
        let dir = folder("summary");
        let path = dir.join("file.csv");
        fs::write(&path, text).unwrap();
        let earlier = summary(1, &path);
        fs::remove_dir_all(&dir).unwrap();
        earlier
    }

    fn file_names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_whole_backup_is_summarised() {
        let earlier = summary_of(WHOLE).unwrap();
        assert_eq!((earlier.rows, earlier.points), (2, 2));
        assert_eq!(earlier.to_ms - earlier.from_ms, 10_000);
    }

    #[test]
    fn line_feeds_alone_end_a_line_as_well() {
        let earlier = summary_of(&WHOLE.replace("\r\n", "\n")).unwrap();
        assert_eq!((earlier.rows, earlier.points), (2, 2));
    }

    #[test]
    fn a_line_cut_off_by_a_crash_spoils_nothing() {
        for cut in [
            "2026-12-20 10:00:2",
            "2026-12-20 10:00:20;2",
            "2026-12-20 10:00:20;23;4",
        ] {
            let earlier = summary_of(&format!("{WHOLE}{cut}")).unwrap();
            assert_eq!(earlier.rows, 2, "{cut}");
        }
        // a broken line in the middle is skipped as well
        let middle = WHOLE.replace("10:00:10;22;3", "10:00:1");
        assert_eq!(summary_of(&middle).unwrap().rows, 1);
    }

    #[test]
    fn nothing_readable_is_no_recording() {
        assert!(summary_of("").is_none());
        assert!(summary_of("\u{FEFF}Time;A\r\n").is_none());
        assert!(summary_of("Time;A\r\n2026-12-20 10:00:00;x\r\n").is_none());
    }

    #[test]
    fn times_read_back_as_written() {
        for seconds in [0, 86_399, 1_798_000_000, 4_102_444_799] {
            let text = export::date_time_text(UNIX_EPOCH + Duration::from_secs(seconds), 0);
            assert_eq!(export::parse_utc_date_time(&text), Some(seconds), "{text}");
        }
        assert_eq!(export::parse_utc_date_time("2026-13-01 00:00:00"), None);
        assert_eq!(export::parse_utc_date_time("1969-12-31 23:59:59"), None);
    }

    /// The oldest go by their number, not by the times they hold: with the clock set back the
    /// newest recording holds the earliest times.
    #[test]
    fn the_oldest_goes_by_order_not_by_measured_time() {
        let dir = folder("order");
        for day in (1..=KEEP_EARLIER as u64 + 1).rev() {
            let text = format!("Time;A\r\n2026-12-{day:02} 10:00:00;1\r\n");
            fs::write(dir.join(BACKUP_FILE), text).unwrap();
            set_aside(&dir).unwrap();
        }
        let kept = list(&dir);
        assert_eq!(kept.len(), KEEP_EARLIER);
        // the first set aside (day 6) is gone, the last (day 1) is the newest
        let day_one = export::parse_utc_date_time("2026-12-01 10:00:00").unwrap() * 1000;
        assert_eq!(kept[0].from_ms, day_one);
        assert!(
            kept.iter()
                .all(|earlier| earlier.from_ms <= day_one + 4 * 86_400_000)
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A file that is not ours to read is kept under a name of its own, never deleted.
    #[test]
    fn a_file_that_cannot_be_read_is_kept() {
        let dir = folder("unreadable");
        fs::write(dir.join(BACKUP_FILE), "saved;by;Excel\n1;2;3\n").unwrap();
        set_aside(&dir).unwrap();
        assert_eq!(file_names(&dir), ["recording-unreadable-1.csv"]);
        assert_eq!(list(&dir), []);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// When the file cannot be set aside, the next recording does not take its place.
    #[test]
    #[cfg(unix)]
    fn nothing_is_written_over_a_file_that_cannot_be_set_aside() {
        use std::os::unix::fs::PermissionsExt;
        let dir = folder("stuck");
        fs::write(dir.join(BACKUP_FILE), WHOLE).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).unwrap();
        let blocked = fs::write(dir.join("probe"), "").is_err();
        let mut backup = Backup::in_folder(dir.clone());
        let kept = backup.keep(Some("Time;B\r\n2026-12-21 10:00:00;5\r\n"));
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        if blocked {
            // (a user who may write anywhere, root, cannot make a folder read-only)
            assert!(kept.is_err());
            assert_eq!(fs::read_to_string(dir.join(BACKUP_FILE)).unwrap(), WHOLE);
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Stop, another set of points, Start: the values of the points that are gone are not
    /// written over.
    #[test]
    fn values_of_removed_points_are_set_aside_not_overwritten() {
        let dir = folder("removed");
        let mut backup = Backup::in_folder(dir.clone());
        backup.keep(Some(WHOLE)).unwrap();
        // a point added: nothing is lost, the file is replaced
        let more = "Time;7 Analog input 1 \"Supply; air\" (°C);7 Analog input 2 Return;Third\r\n\
            2026-12-20 10:00:20;1;2;3\r\n";
        backup.keep(Some(more)).unwrap();
        assert_eq!(file_names(&dir), [BACKUP_FILE]);
        // a point removed: the file with it is kept
        backup
            .keep(Some("Time;Other\r\n2026-12-21 10:00:00;5\r\n"))
            .unwrap();
        assert_eq!(file_names(&dir), ["recording-earlier-1.csv", BACKUP_FILE]);
        // all values gone: kept as well
        backup.keep(None).unwrap();
        assert_eq!(
            file_names(&dir),
            ["recording-earlier-1.csv", "recording-earlier-2.csv"]
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn clearing_deletes_only_what_this_session_wrote() {
        let dir = folder("clear");
        fs::write(dir.join(BACKUP_FILE), WHOLE).unwrap();
        let mut backup = Backup::in_folder(dir.clone());
        backup.clear().unwrap();
        assert_eq!(file_names(&dir), ["recording-earlier-1.csv"]);
        backup.keep(Some(WHOLE)).unwrap();
        backup.clear().unwrap();
        assert_eq!(file_names(&dir), ["recording-earlier-1.csv"]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
