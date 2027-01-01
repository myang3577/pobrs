use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};
use std::time::Duration;

use super::*;

mod data_uniques;
mod items;
mod requests;

/// The league list has the form of the poe.ninja documentation.
const LEAGUES: &str = r#"[
    {"id": "Covens", "name": "Covens"},
    {"id": "Hardcore Covens", "name": "Hardcore Covens"},
    {"id": "Standard", "name": "Standard"}
]"#;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// poe.ninja with saved answers, and the clock.
#[derive(Default)]
struct FakeNinja {
    /// The bodies by the end of the address. All other addresses answer 404.
    bodies: Mutex<HashMap<&'static str, String>>,
    /// The version of all bodies.
    etag: Mutex<Option<String>>,
    /// The address and the version of each request.
    requests: Mutex<Vec<(String, Option<String>)>>,
    now: AtomicI64,
}

impl FakeNinja {
    fn new(bodies: &[(&'static str, &str)]) -> Arc<Self> {
        let bodies = bodies
            .iter()
            .map(|(url, body)| (*url, (*body).to_owned()))
            .collect();
        Arc::new(Self {
            bodies: Mutex::new(bodies),
            etag: Mutex::new(Some("W/one".to_owned())),
            now: AtomicI64::new(1_800_000_000),
            ..Self::default()
        })
    }

    fn set(&self, url: &'static str, body: &str) {
        lock(&self.bodies).insert(url, body.to_owned());
    }

    fn remove(&self, url: &str) {
        lock(&self.bodies).remove(url);
    }

    fn set_etag(&self, etag: &str) {
        *lock(&self.etag) = Some(etag.to_owned());
    }

    fn wait(&self, minutes: i64) {
        self.now.fetch_add(minutes * 60, Ordering::Relaxed);
    }

    /// The requests since the last call.
    fn requests(&self) -> Vec<(String, Option<String>)> {
        std::mem::take(&mut *lock(&self.requests))
    }
}

fn lock<T>(value: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

impl PoeNinjaSource for FakeNinja {
    fn get(&self, url: &str, etag: Option<&str>) -> Result<NinjaAnswer, TransferError> {
        lock(&self.requests).push((url.to_owned(), etag.map(str::to_owned)));
        let version = lock(&self.etag).clone();
        let bodies = lock(&self.bodies);
        let body = bodies
            .iter()
            .find_map(|(end, body)| url.ends_with(end).then_some(body));
        let (status, body) = match body {
            None => (404, String::new()),
            Some(_) if etag.is_some() && etag == version.as_deref() => (304, String::new()),
            Some(body) => (200, body.clone()),
        };
        Ok(NinjaAnswer {
            status,
            etag: version,
            body,
        })
    }
}

impl TradeClock for FakeNinja {
    fn now(&self) -> i64 {
        self.now.load(Ordering::Relaxed)
    }

    fn sleep(&self, _: Duration) {}
}

/// A folder of one test. It is removed at the end of the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("pobrs-ninja-prices-{}-{count}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }

    fn prices(&self, ninja: &Arc<FakeNinja>) -> PoeNinjaPrices {
        PoeNinjaPrices::new(
            Arc::<FakeNinja>::clone(ninja),
            Arc::<FakeNinja>::clone(ninja),
            &self.0,
        )
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
