//! Swap, retry, rollback, timeout, and registry tests for `pob-update`.

use std::fs;

use crate::swap::{APP_EXE, DATA_DIR, HELPER_EXE, SwapError, run};

use super::{FakeOps, TempInstall, TestResult, fast_timing};

#[test]
fn program_only_swap_replaces_executables_keeps_data_and_updates_registry() -> TestResult {
    let env = TempInstall::new("program_only")?;
    env.seed_installed("0.5.0", true)?;
    env.seed_staged("0.6.0", false)?;
    let ops = FakeOps::new().with_running_polls(2);

    let outcome = run(&env.config("0.6.0"), &ops, fast_timing())?;
    assert_eq!(outcome.swapped_items, [APP_EXE, HELPER_EXE]);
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
    assert_eq!(outcome.swapped_items, [APP_EXE, HELPER_EXE, DATA_DIR]);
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
    assert_eq!(outcome.swapped_items, [APP_EXE, HELPER_EXE]);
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

#[test]
fn failed_rename_rolls_back_all_items_and_starts_old_app() -> TestResult {
    let env = TempInstall::new("rollback_on_data_promote")?;
    env.seed_installed("0.5.0", true)?;
    env.seed_staged("0.6.0", true)?;
    let ops = FakeOps::new();
    // Exhaust all retries when promoting staged data\ after pobrs.exe, pobrs-update.exe, and old
    // data\ backup have already moved.
    ops.fail_rename(
        env.staging_dir("0.6.0").join(DATA_DIR),
        env.install_dir().join(DATA_DIR),
        10,
    );

    let err = run(&env.config("0.6.0"), &ops, fast_timing());
    assert!(
        matches!(
            err,
            Err(SwapError::SwapFailed {
                ref rollback_errors,
                ..
            }) if rollback_errors.is_empty()
        ),
        "{err:?}"
    );

    env.assert_installed_versions("0.5.0", "0.5.0", "0.5.0")?;
    assert!(
        !env.install_dir()
            .join(DATA_DIR)
            .join("assets/new.webp")
            .exists()
    );
    env.assert_staged_versions("0.6.0", "0.6.0", "0.6.0", Some("0.6.0"))?;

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
fn failed_backup_rename_rolls_back_earlier_items_and_starts_old_app() -> TestResult {
    let env = TempInstall::new("rollback_on_helper_backup")?;
    env.seed_installed("0.5.0", true)?;
    env.seed_staged("0.6.0", false)?;
    let ops = FakeOps::new();
    // Fail when backing up pobrs-update.exe after pobrs.exe has already been swapped.
    ops.fail_rename(
        env.install_dir().join(HELPER_EXE),
        env.old_dir().join(HELPER_EXE),
        10,
    );

    let err = run(&env.config("0.6.0"), &ops, fast_timing());
    assert!(matches!(err, Err(SwapError::SwapFailed { .. })), "{err:?}");
    env.assert_installed_versions("0.5.0", "0.5.0", "0.5.0")?;
    env.assert_staged_versions("0.6.0", "0.6.0", "0.6.0", None)?;
    assert!(ops.registry_writes.borrow().is_empty());
    assert_eq!(ops.launches.borrow().len(), 1);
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
