//! The launcher of real processes.

use std::fs;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use super::super::{Launcher, SystemLauncher};
use super::{DesktopFixture, TestResult};

/// The relaunch script must outlive the app, so it must not share the app's process group.
#[test]
fn starts_the_process_in_a_new_process_group() -> TestResult {
    let fixture = DesktopFixture::new("updater_launcher_group")?;
    let out = fixture.root().join("group");
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            r#"{ ps -o pgid= -p $$ | tr -d ' '; echo $$; } > "$1.part" && mv "$1.part" "$1""#,
            "sh",
        ])
        .arg(&out);
    SystemLauncher.spawn(command)?;

    let deadline = Instant::now() + Duration::from_secs(10);
    while !out.exists() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    let text = fs::read_to_string(&out)?;
    let mut lines = text.lines();
    let (group, pid) = (lines.next(), lines.next());
    assert!(pid.is_some(), "the script wrote its process ID: {text:?}");
    assert_eq!(group, pid, "the child leads its own process group");
    Ok(())
}
