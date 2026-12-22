//! The crash log files in `logs/` of the user folder, and the record of a panic that stopped the
//! app.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::{CrashKind, CrashReport};

/// The record of a panic that the app did not catch. The next launch shows it.
const LAST_CRASH_FILE: &str = "last-crash.json";

#[derive(Debug, Serialize, Deserialize)]
struct LastCrash {
    message: String,
    log_file: Option<PathBuf>,
}

/// The text of a crash log.
pub(super) fn log_text(time: SystemTime, thread: &str, message: &str, backtrace: &str) -> String {
    format!(
        "pobrs {version} encountered an unexpected error.\nTime: {time}\nThread: {thread}\n\n{message}\n\n\
         Backtrace:\n{backtrace}\n",
        version = env!("CARGO_PKG_VERSION"),
        time = log_time(time)
    )
}

/// Writes `log` to a new file in `dir`, which it creates when missing. Returns the file.
pub(super) fn write_log(dir: &Path, time: SystemTime, log: &str) -> Option<PathBuf> {
    fs::create_dir_all(dir).ok()?;
    let stamp = file_stamp(time);
    for attempt in 0..100u32 {
        let name = match attempt {
            0 => format!("crash-{stamp}.log"),
            _ => format!("crash-{stamp}-{attempt}.log"),
        };
        let path = dir.join(name);
        let Ok(mut file) = OpenOptions::new().write(true).create_new(true).open(&path) else {
            continue;
        };
        return file.write_all(log.as_bytes()).is_ok().then_some(path);
    }
    None
}

/// Records in `dir` that the panic of `message` may stop the app.
pub(super) fn record_last_crash(dir: &Path, message: &str, log_file: Option<&Path>) {
    let record = LastCrash {
        message: message.to_owned(),
        log_file: log_file.map(Path::to_path_buf),
    };
    if let Ok(json) = serde_json::to_string(&record) {
        let _ = fs::create_dir_all(dir);
        let _ = fs::write(dir.join(LAST_CRASH_FILE), json);
    }
}

/// Removes the record of the last crash in `dir`, because the app showed it.
pub(super) fn clear_last_crash(dir: &Path) {
    let _ = fs::remove_file(dir.join(LAST_CRASH_FILE));
}

/// Takes the record of a panic that stopped the last launch from `dir`.
pub(super) fn take_last_crash(dir: &Path) -> Option<CrashReport> {
    let path = dir.join(LAST_CRASH_FILE);
    let json = fs::read_to_string(&path).ok()?;
    let _ = fs::remove_file(&path);
    let record: LastCrash = serde_json::from_str(&json).ok()?;
    let log = record
        .log_file
        .as_deref()
        .and_then(|file| fs::read_to_string(file).ok())
        .unwrap_or_else(|| record.message.clone());
    Some(CrashReport {
        kind: CrashKind::LastLaunch,
        message: record.message,
        log,
        log_file: record.log_file,
    })
}

/// `time` in UTC, as `2026-12-19 18:03:11 UTC`.
fn log_time(time: SystemTime) -> String {
    let [year, month, day, hour, minute, second] = utc_parts(time);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
}

/// `time` in UTC for a file name, as `20261219-180311`, so that the logs sort by time.
fn file_stamp(time: SystemTime) -> String {
    let [year, month, day, hour, minute, second] = utc_parts(time);
    format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}")
}

/// The year, month, day, hour, minute, and second of `time` in UTC.
fn utc_parts(time: SystemTime) -> [u64; 6] {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let (year, month, day) = civil_date(secs / 86_400);
    let day_secs = secs % 86_400;
    [
        year,
        month,
        day,
        day_secs / 3600,
        day_secs % 3600 / 60,
        day_secs % 60,
    ]
}

/// The year, month, and day of the day `days` after 1970-01-01 (Howard Hinnant's
/// `civil_from_days`).
const fn civil_date(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

#[cfg(test)]
mod time_tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::{file_stamp, log_time};

    #[test]
    fn formats_utc_times() {
        let time = UNIX_EPOCH + Duration::from_secs(1_797_703_391);
        assert_eq!(log_time(time), "2026-12-19 18:03:11 UTC");
        assert_eq!(file_stamp(time), "20261219-180311");
        let leap_day = UNIX_EPOCH + Duration::from_hours(264_384);
        assert_eq!(log_time(leap_day), "2000-02-29 00:00:00 UTC");
    }
}
