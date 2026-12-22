//! The recording's backup file in the data folder, and the earlier recordings kept from it.
//!
//! A running recording is saved as `recording-utc.csv` (times in UTC). When BACnetIO starts, a
//! file left by an earlier session is set aside as `recording-earlier-<last time>.csv`, so a new
//! recording never overwrites it; the person saves or discards it from the recording page. The
//! newest `KEEP_EARLIER` are kept.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use serde::Serialize;

use crate::export::{self, Table};

pub const BACKUP_FILE: &str = "recording-utc.csv";
/// More earlier recordings than this are not kept: the oldest go, so the folder does not grow
/// without end.
pub const KEEP_EARLIER: usize = 5;

const EARLIER_PREFIX: &str = "recording-earlier-";
const EARLIER_SUFFIX: &str = ".csv";
const WRITING_FILE: &str = "recording-utc.csv.tmp";

/// What an earlier recording holds, for the page.
#[derive(Debug, Serialize, PartialEq)]
pub struct Earlier {
    /// The time of its last row in seconds since 1970; names it in the routes.
    pub id: u64,
    pub from_ms: u64,
    pub to_ms: u64,
    pub rows: usize,
    pub points: usize,
}

/// The readable part of a backup: the title row and the rows with a time and a value or a gap in
/// every column. A line cut off by a crash, or anything else unreadable, is left out.
struct Backup {
    columns: Vec<String>,
    rows: Vec<(u64, Vec<String>)>,
}

/// Saves the recording's CSV as the backup. Written aside and renamed, so a crash while writing
/// leaves the last whole file.
pub fn save(dir: &Path, csv: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let writing = dir.join(WRITING_FILE);
    fs::write(&writing, csv)?;
    fs::rename(&writing, dir.join(BACKUP_FILE))
}

/// Removes the backup, for a recording without values.
pub fn remove(dir: &Path) -> io::Result<()> {
    match fs::remove_file(dir.join(BACKUP_FILE)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Sets the backup of an earlier session aside, as the first thing a session does. A file with
/// nothing readable in it is removed.
pub fn set_aside(dir: &Path) -> io::Result<()> {
    let backup = dir.join(BACKUP_FILE);
    let Ok(text) = fs::read_to_string(&backup) else {
        return Ok(());
    };
    match parse(&text).and_then(|parsed| parsed.rows.iter().map(|row| row.0).max()) {
        Some(last) if !earlier_path(dir, last).exists() => {
            fs::rename(&backup, earlier_path(dir, last))?
        }
        _ => fs::remove_file(&backup)?,
    }
    prune(dir)
}

/// The earlier recordings, newest first.
pub fn list(dir: &Path) -> Vec<Earlier> {
    let mut found: Vec<Earlier> = ids(dir)
        .into_iter()
        .filter_map(|id| summary(id, &fs::read_to_string(earlier_path(dir, id)).ok()?))
        .collect();
    found.sort_by_key(|earlier| std::cmp::Reverse(earlier.id));
    found
}

/// An earlier recording as the CSV of the page's export, in the viewer's time zone.
pub fn csv(dir: &Path, id: u64, offset_minutes: i32) -> Option<String> {
    let backup = parse(&fs::read_to_string(earlier_path(dir, id)).ok()?)?;
    let mut table = Table::new(&backup.columns);
    for (seconds, values) in backup.rows {
        let time =
            export::date_time_text(UNIX_EPOCH + Duration::from_secs(seconds), offset_minutes);
        let mut fields = vec![time];
        fields.extend(values);
        table.rows.push(fields);
    }
    Some(table.csv())
}

/// False if there is no such earlier recording.
pub fn discard(dir: &Path, id: u64) -> io::Result<bool> {
    match fs::remove_file(earlier_path(dir, id)) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn earlier_path(dir: &Path, id: u64) -> PathBuf {
    dir.join(format!("{EARLIER_PREFIX}{id}{EARLIER_SUFFIX}"))
}

fn ids(dir: &Path) -> Vec<u64> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().into_string().ok()?;
            name.strip_prefix(EARLIER_PREFIX)?
                .strip_suffix(EARLIER_SUFFIX)?
                .parse()
                .ok()
        })
        .collect()
}

fn prune(dir: &Path) -> io::Result<()> {
    let mut all = ids(dir);
    all.sort_unstable_by_key(|id| std::cmp::Reverse(*id));
    for id in all.into_iter().skip(KEEP_EARLIER) {
        discard(dir, id)?;
    }
    Ok(())
}

fn summary(id: u64, text: &str) -> Option<Earlier> {
    let backup = parse(text)?;
    let times = backup.rows.iter().map(|row| row.0);
    Some(Earlier {
        id,
        from_ms: times.clone().min()? * 1000,
        to_ms: times.max()? * 1000,
        rows: backup.rows.len(),
        points: backup.columns.len() - 1,
    })
}

/// `None` without a title row or without a single readable row.
fn parse(text: &str) -> Option<Backup> {
    let mut records = complete_records(text).into_iter();
    let columns = records.next().filter(|columns| columns.len() > 1)?;
    let rows: Vec<_> = records
        .filter(|fields| fields.len() == columns.len())
        .filter(|fields| {
            fields[1..]
                .iter()
                .all(|value| value.is_empty() || value.parse::<f64>().is_ok())
        })
        .filter_map(|mut fields| {
            let seconds = export::parse_utc_date_time(&fields[0])?;
            Some((seconds, fields.split_off(1)))
        })
        .collect();
    (!rows.is_empty()).then_some(Backup { columns, rows })
}

/// The lines of a CSV as written by `Table::csv`, split into fields. A last line without its
/// line end is cut off and not returned.
fn complete_records(text: &str) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.trim_start_matches('\u{FEFF}').chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ';' if !quoted => fields.push(std::mem::take(&mut field)),
            '\r' if !quoted && chars.peek() == Some(&'\n') => {
                chars.next();
                fields.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut fields));
            }
            _ => field.push(character),
        }
    }
    records
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: &str = "\u{FEFF}Time;7 Analog input 1 \"Supply; air\" (°C);7 Analog input 2 Return\r\n\
        2026-12-20 10:00:00;21.5;\r\n\
        2026-12-20 10:00:10;22;3\r\n";

    #[test]
    fn a_whole_backup_is_summarised() {
        let earlier = summary(1, WHOLE).unwrap();
        assert_eq!((earlier.rows, earlier.points), (2, 2));
        assert_eq!(earlier.to_ms - earlier.from_ms, 10_000);
    }

    #[test]
    fn a_line_cut_off_by_a_crash_spoils_nothing() {
        for cut in [
            "2026-12-20 10:00:2",
            "2026-12-20 10:00:20;2",
            "2026-12-20 10:00:20;23;4",
        ] {
            let earlier = summary(1, &format!("{WHOLE}{cut}")).unwrap();
            assert_eq!(earlier.rows, 2, "{cut}");
        }
        // a broken line in the middle is skipped as well
        let middle = WHOLE.replace("10:00:10;22;3", "10:00:1");
        assert_eq!(summary(1, &middle).unwrap().rows, 1);
    }

    #[test]
    fn nothing_readable_is_no_recording() {
        assert!(summary(1, "").is_none());
        assert!(summary(1, "\u{FEFF}Time;A\r\n").is_none());
        assert!(summary(1, "Time;A\r\n2026-12-20 10:00:00;x\r\n").is_none());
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
}
