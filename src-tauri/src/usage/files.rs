//! The monthly files: their names and the cleanup of old ones.

use std::path::Path;

use chrono::{Datelike, NaiveDate};

/// How many months back a file is kept, besides the current one.
const KEPT_MONTHS: i32 = 12;

/// `usage-2026-12.jsonl` for any day in December 2026.
pub fn file_name(day: NaiveDate) -> String {
    format!("usage-{:04}-{:02}.jsonl", day.year(), day.month())
}

/// Whether a file of the usage folder is past keeping on `today`; names that aren't a month's file stay.
fn expired(name: &str, today: NaiveDate) -> bool {
    let Some(month) = name
        .strip_prefix("usage-")
        .and_then(|rest| rest.strip_suffix(".jsonl"))
    else {
        return false;
    };
    let Some((year, month)) = month.split_once('-') else {
        return false;
    };
    let (Ok(year), Ok(month)) = (year.parse::<i32>(), month.parse::<i32>()) else {
        return false;
    };
    let age = (today.year() * 12 + today.month() as i32) - (year * 12 + month);
    age > KEPT_MONTHS
}

/// Deletes the month files older than `KEPT_MONTHS`; a failure only leaves the file.
pub fn prune(dir: &Path, today: NaiveDate) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if expired(&name.to_string_lossy(), today)
            && let Err(e) = std::fs::remove_file(entry.path())
        {
            log::warn!("An old usage file wasn't deleted: {:?}", e.kind());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(year: i32, month: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, d).unwrap()
    }

    #[test]
    fn a_file_is_named_by_year_and_zero_padded_month() {
        for (date, expected) in [
            (day(2026, 12, 15), "usage-2026-12.jsonl"),
            (day(2027, 1, 31), "usage-2027-01.jsonl"),
            (day(2026, 3, 1), "usage-2026-03.jsonl"),
        ] {
            assert_eq!(file_name(date), expected, "{date}");
        }
    }

    #[test]
    fn prune_deletes_month_files_older_than_twelve_months_only() {
        let dir = tempfile::tempdir().unwrap();
        let names = [
            "usage-2025-11.jsonl",
            "usage-2024-01.jsonl",
            "usage-2025-12.jsonl",
            "usage-2026-06.jsonl",
            "usage-2026-12.jsonl",
        ];
        for name in names {
            std::fs::write(dir.path().join(name), "{}\n").unwrap();
        }

        prune(dir.path(), day(2026, 12, 15));

        let mut left: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                "usage-2025-12.jsonl",
                "usage-2026-06.jsonl",
                "usage-2026-12.jsonl"
            ]
        );
    }

    #[test]
    fn prune_keeps_unrelated_files_and_malformed_names() {
        let dir = tempfile::tempdir().unwrap();
        let names = [
            "notes.txt",
            "usage-2020-01.json",
            "usage-.jsonl",
            "usage-2020.jsonl",
            "usage-abcd-ef.jsonl",
            "other-2020-01.jsonl",
        ];
        for name in names {
            std::fs::write(dir.path().join(name), "x").unwrap();
        }

        prune(dir.path(), day(2026, 12, 15));

        for name in names {
            assert!(dir.path().join(name).exists(), "{name}");
        }
    }

    #[test]
    fn prune_of_a_missing_folder_does_nothing() {
        let dir = tempfile::tempdir().unwrap();
        prune(&dir.path().join("absent"), day(2026, 12, 15));
    }
}
