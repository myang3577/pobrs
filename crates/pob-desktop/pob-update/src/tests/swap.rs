//! Swap, retry, rollback, timeout, and registry tests for `pob-update`.

use std::fs;
use std::path::PathBuf;

use crate::args::UpdateConfig;
use crate::swap::{APP_EXE, DATA_DIR, HELPER_EXE, SwapError, run};

use super::{FakeOps, TempInstall, TestResult, fast_timing};

#[test]
fn program_only_swap_replaces_executables_keeps_data_and_updates_registry() -> TestResult {
    let env = TempInstall::new("program_only")?;
    env.seed_installed("0.5.0", true)?;
    env.seed_staged("0.6.0", false)?;
    let ops = FakeOps::new().with_running_polls(2);

    let outcome = run(&env.config("0.6.0"), &ops, fast_timing())?;
    assert_eq!(outcome.swapped_items, [HELPER_EXE, APP_EXE]);
    assert_eq!(outcome.registry_warning, None);

    env.assert_installed_versions("0.6.0", "0.6.0", "0.5.0")?;
    assert_eq!(
        fs::read_to_string(env.old_dir().join(APP_EXE))?,
        "app-0.5.0"
    );
    assert_eq!(
        fs::read_to_string(env.old_dir().join(HELPER_EXE))?,
        "helper-0.5.0"
    );
    assert!(!env.old_dir().join(DATA_DIR).exists());

    assert_eq!(*ops.registry_writes.borrow(), ["0.6.0"]);
    assert_eq!(
        *ops.launches.borrow(),
        [(env.install_dir().join(APP_EXE), env.install_dir())]
    );
    assert_eq!(ops.sleeps.borrow().len(), 2);
    Ok(())
}

fn assert_full_swap(env: &TempInstall, ops: &FakeOps) -> TestResult {
    let outcome = run(&env.config("0.6.0"), ops, fast_timing())?;
    assert_eq!(outcome.swapped_items, [DATA_DIR, HELPER_EXE, APP_EXE]);
    env.assert_installed_versions("0.6.0", "0.6.0", "0.6.0")
}

#[test]
fn program_and_data_swap_replaces_all_three_items() -> TestResult {
    let env = TempInstall::new("program_and_data")?;
    env.seed_installed("0.5.0", true)?;
    env.seed_staged("0.6.0", true)?;
    let ops = FakeOps::new();

    assert_full_swap(&env, &ops)?;
    assert_eq!(
        fs::read(env.install_dir().join(DATA_DIR).join("assets/new.webp"))?,
        b"new-art-bytes"
    );
    assert_eq!(
        fs::read_to_string(env.old_dir().join(DATA_DIR).join("game-data.json"))?,
        "data-0.5.0"
    );
    assert_eq!(*ops.registry_writes.borrow(), ["0.6.0"]);
    assert_eq!(ops.launches.borrow().len(), 1);
    Ok(())
}

#[test]
fn swap_succeeds_when_helper_was_not_previously_installed() -> TestResult {
    let env = TempInstall::new("no_prev_helper")?;
    env.seed_installed("0.5.0", false)?;
    env.seed_staged("0.6.0", false)?;
    let ops = FakeOps::new();

    let outcome = run(&env.config("0.6.0"), &ops, fast_timing())?;
    assert_eq!(outcome.swapped_items, [HELPER_EXE, APP_EXE]);
    env.assert_installed_versions("0.6.0", "0.6.0", "0.5.0")?;
    assert!(!env.old_dir().join(HELPER_EXE).exists());
    Ok(())
}

#[test]
fn locked_file_rename_retries_until_lock_clears() -> TestResult {
    let env = TempInstall::new("locked_retry")?;
    env.seed_installed("0.5.0", true)?;
    env.seed_staged("0.6.0", true)?;
    let ops = FakeOps::new();
    // Simulate antivirus locking pobrs.exe and data\ briefly before releasing.
    ops.fail_rename(
        env.install_dir().join(APP_EXE),
        env.old_dir().join(APP_EXE),
        2,
    );
    ops.fail_rename(
        env.staging_dir("0.6.0").join(DATA_DIR),
        env.install_dir().join(DATA_DIR),
        3,
    );

    assert_full_swap(&env, &ops)?;
    assert_eq!(ops.sleeps.borrow().len(), 5);
    Ok(())
}

fn assert_clean_rollback(
    env: &TempInstall,
    ops: &FakeOps,
    result: &Result<crate::swap::SwapOutcome, SwapError>,
    staged_data: Option<&str>,
) -> TestResult {
    assert!(
        matches!(
            result,
            Err(SwapError::SwapFailed {
                rollback_errors,
                ..
            }) if rollback_errors.is_empty()
        ),
        "{result:?}"
    );
    env.assert_installed_versions("0.5.0", "0.5.0", "0.5.0")?;
    env.assert_staged_versions("0.6.0", "0.6.0", "0.6.0", staged_data)?;
    assert!(
        ops.registry_writes.borrow().is_empty(),
        "DisplayVersion must not change after rollback"
    );
    assert_eq!(
        *ops.launches.borrow(),
        [(env.install_dir().join(APP_EXE), env.install_dir())],
        "old app restarts after rollback"
    );
    Ok(())
}

#[test]
fn failed_rename_rolls_back_all_items_in_reverse_order_and_starts_old_app() -> TestResult {
    let env = TempInstall::new("rollback_on_app_promote")?;
    env.seed_installed("0.5.0", true)?;
    env.seed_staged("0.6.0", true)?;
    let ops = FakeOps::new();
    // Exhaust all retries when promoting staged pobrs.exe after data\, pobrs-update.exe, and old
    // pobrs.exe backup have already moved.
    ops.fail_rename(
        env.staging_dir("0.6.0").join(APP_EXE),
        env.install_dir().join(APP_EXE),
        10,
    );

    let err = run(&env.config("0.6.0"), &ops, fast_timing());
    assert_clean_rollback(&env, &ops, &err, Some("0.6.0"))?;
    assert!(
        !env.install_dir()
            .join(DATA_DIR)
            .join("assets/new.webp")
            .exists()
    );

    // Verify rollback ran in reverse order: pobrs.exe -> pobrs-update.exe -> data\.
    let renames = ops.renames.borrow();
    let rollback_tail = &renames[renames.len() - 5..];
    assert_eq!(
        rollback_tail,
        [
            (env.old_dir().join(APP_EXE), env.install_dir().join(APP_EXE)),
            (
                env.install_dir().join(HELPER_EXE),
                env.staging_dir("0.6.0").join(HELPER_EXE),
            ),
            (
                env.old_dir().join(HELPER_EXE),
                env.install_dir().join(HELPER_EXE),
            ),
            (
                env.install_dir().join(DATA_DIR),
                env.staging_dir("0.6.0").join(DATA_DIR),
            ),
            (
                env.old_dir().join(DATA_DIR),
                env.install_dir().join(DATA_DIR),
            ),
        ]
    );
    Ok(())
}

#[test]
fn failed_data_rename_leaves_executables_untouched_and_restarts_old_app() -> TestResult {
    let env = TempInstall::new("data_fail_no_exe_touched")?;
    env.seed_installed("0.5.0", true)?;
    env.seed_staged("0.6.0", true)?;
    let ops = FakeOps::new();
    ops.fail_rename(
        env.install_dir().join(DATA_DIR),
        env.old_dir().join(DATA_DIR),
        10,
    );

    let err = run(&env.config("0.6.0"), &ops, fast_timing());
    assert_clean_rollback(&env, &ops, &err, Some("0.6.0"))?;

    let touched_exe = ops.renames.borrow().iter().any(|(from, to)| {
        [from, to].iter().any(|path| {
            path.file_name()
                .is_some_and(|name| name == APP_EXE || name == HELPER_EXE)
        })
    });
    assert!(
        !touched_exe,
        "neither executable may be renamed when data\\ fails: {:?}",
        ops.renames.borrow()
    );
    assert!(!env.old_dir().join(APP_EXE).exists());
    assert!(!env.old_dir().join(HELPER_EXE).exists());
    Ok(())
}

#[test]
fn failed_backup_rename_rolls_back_earlier_items_and_starts_old_app() -> TestResult {
    let env = TempInstall::new("rollback_on_app_backup")?;
    env.seed_installed("0.5.0", true)?;
    env.seed_staged("0.6.0", false)?;
    let ops = FakeOps::new();
    // Fail when backing up pobrs.exe after pobrs-update.exe has already been swapped.
    ops.fail_rename(
        env.install_dir().join(APP_EXE),
        env.old_dir().join(APP_EXE),
        10,
    );

    let err = run(&env.config("0.6.0"), &ops, fast_timing());
    assert_clean_rollback(&env, &ops, &err, None)
}

#[test]
fn invalid_config_fails_before_waiting_or_touching_files() -> TestResult {
    let env = TempInstall::new("invalid_config")?;
    env.seed_installed("0.5.0", true)?;
    env.seed_staged("0.6.0", false)?;

    let invalid_configs = [
        UpdateConfig {
            pid: 4242,
            install_dir: PathBuf::from("relative/pobrs"),
            version: "0.6.0".to_owned(),
        },
        UpdateConfig {
            pid: 4242,
            install_dir: env.install_dir().join("..").join("pobrs"),
            version: "0.6.0".to_owned(),
        },
        UpdateConfig {
            pid: 4242,
            install_dir: env.install_dir(),
            version: "old".to_owned(),
        },
        UpdateConfig {
            pid: 4242,
            install_dir: env.install_dir(),
            version: "..".to_owned(),
        },
        UpdateConfig {
            pid: 4242,
            install_dir: env.install_dir(),
            version: "0.6.0/sub".to_owned(),
        },
    ];
    for config in invalid_configs {
        let ops = FakeOps::new().with_running_polls(20);
        let err = run(&config, &ops, fast_timing());
        assert!(matches!(err, Err(SwapError::InvalidConfig(_))), "{err:?}");
        assert!(ops.sleeps.borrow().is_empty(), "must not wait on PID");
        assert!(ops.renames.borrow().is_empty(), "must not rename files");
        assert!(ops.launches.borrow().is_empty(), "must not launch app");
    }
    assert!(!env.old_dir().exists(), "must not create .update/old");
    env.assert_installed_versions("0.5.0", "0.5.0", "0.5.0")?;
    Ok(())
}

#[test]
fn wait_timeout_aborts_without_modifying_files_or_launching_duplicate_app() -> TestResult {
    let env = TempInstall::new("wait_timeout")?;
    env.seed_installed("0.5.0", true)?;
    env.seed_staged("0.6.0", false)?;
    let ops = FakeOps::new().with_running_polls(20);

    let err = run(&env.config("0.6.0"), &ops, fast_timing());
    assert!(matches!(err, Err(SwapError::WaitTimeout { pid: 4242 })));
    env.assert_installed_versions("0.5.0", "0.5.0", "0.5.0")?;
    assert!(ops.registry_writes.borrow().is_empty());
    assert!(ops.launches.borrow().is_empty());
    Ok(())
}

#[test]
fn registry_error_keeps_swapped_files_and_launches_new_app() -> TestResult {
    let env = TempInstall::new("registry_warning")?;
    env.seed_installed("0.5.0", true)?;
    env.seed_staged("0.6.0", false)?;
    let ops = FakeOps::new();
    *ops.registry_error.borrow_mut() = Some("access denied".to_owned());

    let outcome = run(&env.config("0.6.0"), &ops, fast_timing())?;
    assert_eq!(outcome.registry_warning.as_deref(), Some("access denied"));
    env.assert_installed_versions("0.6.0", "0.6.0", "0.5.0")?;
    assert_eq!(ops.launches.borrow().len(), 1);
    Ok(())
}

#[test]
fn incomplete_staging_leaves_install_untouched_and_restarts_old_app() -> TestResult {
    let env = TempInstall::new("incomplete_staging")?;
    env.seed_installed("0.5.0", true)?;
    let staging = env.staging_dir("0.6.0");
    fs::create_dir_all(&staging)?;
    fs::write(staging.join(HELPER_EXE), b"helper-0.6.0")?;
    // pobrs.exe is missing.
    let ops = FakeOps::new();

    let err = run(&env.config("0.6.0"), &ops, fast_timing());
    assert!(matches!(err, Err(SwapError::InvalidStaging(_))), "{err:?}");
    env.assert_installed_versions("0.5.0", "0.5.0", "0.5.0")?;
    assert_eq!(
        *ops.launches.borrow(),
        [(env.install_dir().join(APP_EXE), env.install_dir())]
    );
    Ok(())
}
