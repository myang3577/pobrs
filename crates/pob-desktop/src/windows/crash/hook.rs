//! The panic hook, the guard of an operation, and the delivery of the reports to the windows.

use std::backtrace::Backtrace;
use std::cell::{Cell, RefCell};
use std::panic::{self, AssertUnwindSafe, PanicHookInfo};
use std::path::PathBuf;
use std::sync::{Mutex, Once, OnceLock, PoisonError};
use std::time::SystemTime;

use async_channel::{Receiver, Sender};
use gpui::App;

use super::log::{clear_last_crash, log_text, record_last_crash, take_last_crash, write_log};
use super::{CrashKind, CrashReport};

/// The `logs/` folder of the user folder. `None` until the user picks the user folder.
static LOGS_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The reports of the panics outside [`guard`], for the windows.
static REPORTS: OnceLock<(Sender<CrashReport>, Receiver<CrashReport>)> = OnceLock::new();

thread_local! {
    /// The number of [`guard`] calls that run on this thread.
    static GUARDS: Cell<usize> = const { Cell::new(0) };
    /// The report of the last panic in a [`guard`] call of this thread.
    static CAUGHT: RefCell<Option<CrashReport>> = const { RefCell::new(None) };
}

fn reports() -> &'static (Sender<CrashReport>, Receiver<CrashReport>) {
    REPORTS.get_or_init(async_channel::unbounded)
}

fn logs_dir() -> Option<PathBuf> {
    LOGS_DIR
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Writes the crash logs to `dir` from now on.
pub fn set_logs_dir(dir: PathBuf) {
    *LOGS_DIR.lock().unwrap_or_else(PoisonError::into_inner) = Some(dir);
}

/// Sets the panic hook of the app. The hook keeps the default output and writes a crash log.
pub fn install() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        let default_hook = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            default_hook(info);
            on_panic(info);
        }));
    });
}

fn on_panic(info: &PanicHookInfo<'_>) {
    let guarded = GUARDS.try_with(Cell::get).unwrap_or(0) > 0;
    let payload = info.payload_as_str().unwrap_or("a panic without a message");
    let message = match info.location() {
        Some(location) => format!("{payload} at {location}"),
        None => payload.to_owned(),
    };
    let time = SystemTime::now();
    let thread = std::thread::current();
    let backtrace = Backtrace::force_capture().to_string();
    let log = log_text(
        time,
        thread.name().unwrap_or("unnamed"),
        &message,
        &backtrace,
    );
    let dir = logs_dir();
    let log_file = dir.as_deref().and_then(|dir| write_log(dir, time, &log));
    if guarded {
        let caught = CrashReport {
            kind: CrashKind::Operation,
            message,
            log,
            log_file,
        };
        let _ = CAUGHT.try_with(|slot| slot.replace(Some(caught)));
        return;
    }
    // A panic on the UI thread stops the app, so the next launch shows this record.
    if let Some(dir) = &dir {
        record_last_crash(dir, &message, log_file.as_deref());
    }
    report(CrashReport {
        kind: CrashKind::Task,
        message,
        log,
        log_file,
    });
}

/// Runs `work` and catches its panic. The report of a panic has the crash log that the hook
/// wrote.
///
/// # Errors
///
/// Returns the report of the panic when `work` panics.
pub fn guard<T>(work: impl FnOnce() -> T) -> Result<T, CrashReport> {
    GUARDS.set(GUARDS.get() + 1);
    let result = panic::catch_unwind(AssertUnwindSafe(work));
    GUARDS.set(GUARDS.get() - 1);
    result.map_err(|payload| {
        CAUGHT.take().unwrap_or_else(|| {
            // Without the hook of the app, as in tests, the report has only the message.
            let message = payload
                .downcast_ref::<&str>()
                .map(|message| (*message).to_owned())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "a panic without a message".to_owned());
            CrashReport {
                kind: CrashKind::Operation,
                log: message.clone(),
                message,
                log_file: None,
            }
        })
    })
}

/// Sends `report` to the error dialog of the active window. It can run on any thread.
fn report(report: CrashReport) {
    let _ = reports().0.try_send(report);
}

/// Shows the panic that stopped the last launch, and then each panic outside [`guard`], in the
/// active window. Call it after [`set_logs_dir`].
pub fn serve(cx: &mut App) {
    if let Some(last) = logs_dir().and_then(|dir| take_last_crash(&dir)) {
        super::show(last, cx);
    }
    let receiver = reports().1.clone();
    cx.spawn(async move |cx| {
        while let Ok(report) = receiver.recv().await {
            // The app runs on after this panic, so the next launch must not show it.
            if report.kind == CrashKind::Task
                && let Some(dir) = logs_dir()
            {
                clear_last_crash(&dir);
            }
            cx.update(|cx| super::show(report, cx));
        }
    })
    .detach();
}
