//! The panic hook and the crash logs: a caught panic has its crash log, and a panic that may stop
//! the app shows once at the next launch.

use std::fs;
use std::time::{Duration, UNIX_EPOCH};

use super::log::{log_text, record_last_crash, take_last_crash, write_log};
use super::{CrashKind, guard, install};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[expect(clippy::panic, reason = "The test operation panics on purpose.")]
fn fail(message: &str) -> u32 {
    panic!("{message}")
}

#[test]
fn guard_returns_the_report_of_a_panic_with_its_crash_log() -> TestResult {
    install();
    let report = guard(|| fail("operation failed")).err().ok_or("no panic")?;
    assert_eq!(report.kind, CrashKind::Operation);
    assert!(
        report.message.starts_with("operation failed at ") && report.message.contains("tests.rs"),
        "{}",
        report.message
    );
    assert!(report.log.contains("operation failed"), "{}", report.log);
    assert!(report.log.contains("Backtrace:"), "{}", report.log);
    // Another test can set the logs folder of the process; the log file then has the same text.
    if let Some(file) = &report.log_file {
        assert_eq!(fs::read_to_string(file)?, report.log);
    }
    assert_eq!(guard(|| 7).ok(), Some(7));
    Ok(())
}

#[test]
fn the_next_launch_shows_the_panic_that_stopped_the_app_once() -> TestResult {
    let root = std::env::temp_dir().join(format!("pobrs-crash-next-launch-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let dir = root.join("logs");
    assert!(take_last_crash(&dir).is_none());

    let time = UNIX_EPOCH + Duration::from_secs(1_797_703_391);
    let log = log_text(time, "main", "task failed at src/app/mod.rs:1:1", "frames");
    let first = write_log(&dir, time, &log).ok_or("no crash log")?;
    let second = write_log(&dir, time, &log).ok_or("no second crash log")?;
    assert_eq!(first, dir.join("crash-20261219-180311.log"));
    assert_eq!(second, dir.join("crash-20261219-180311-1.log"));
    assert!(
        log.contains("Time: 2026-12-19 18:03:11 UTC\nThread: main\n"),
        "{log}"
    );

    record_last_crash(&dir, "task failed at src/app/mod.rs:1:1", Some(&first));
    let last = take_last_crash(&dir).ok_or("no record of the last crash")?;
    assert_eq!(last.kind, CrashKind::LastLaunch);
    assert_eq!(last.message, "task failed at src/app/mod.rs:1:1");
    assert_eq!(last.log, log);
    assert_eq!(last.log_file, Some(first));
    assert!(
        take_last_crash(&dir).is_none(),
        "the next launch shows it once"
    );

    // A record without a log file shows its message.
    record_last_crash(&dir, "lost", None);
    assert_eq!(
        take_last_crash(&dir).map(|last| last.log),
        Some("lost".to_owned())
    );
    fs::remove_dir_all(&root)?;
    Ok(())
}
