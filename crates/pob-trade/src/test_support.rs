//! A trade site and a clock for tests, without the network and without sleeping.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use pob_build::CancelToken;
use pob_core::Game;
use serde_json::Value;

use crate::{TradeAnswer, TradeClient, TradeClock, TradeError, TradeRequest, TradeTransport};

/// Start time of the fake clock, in seconds.
pub(super) const START: i64 = 1_000_000;

/// A clock that moves only when the client waits.
#[derive(Debug)]
pub(super) struct FakeClock {
    millis: AtomicI64,
}

impl Default for FakeClock {
    fn default() -> Self {
        Self {
            millis: AtomicI64::new(START * 1000),
        }
    }
}

impl TradeClock for FakeClock {
    fn now(&self) -> i64 {
        self.millis.load(Ordering::SeqCst) / 1000
    }

    fn sleep(&self, duration: Duration) {
        let millis = i64::try_from(duration.as_millis()).unwrap_or(i64::MAX);
        self.millis.fetch_add(millis, Ordering::SeqCst);
    }
}

type Handler = dyn Fn(&TradeRequest) -> Result<TradeAnswer, TradeError> + Send + Sync;

/// A trade site that answers with `handler` and records each request with its time.
pub(super) struct FakeSite {
    clock: Arc<FakeClock>,
    handler: Box<Handler>,
    requests: Mutex<Vec<(i64, TradeRequest)>>,
}

impl FakeSite {
    /// Moves the clock of the client by `seconds`.
    pub(super) fn wait(&self, seconds: i64) {
        self.clock
            .millis
            .fetch_add(seconds * 1000, Ordering::SeqCst);
    }

    /// The requests, with the second of each.
    pub(super) fn requests(&self) -> Vec<(i64, TradeRequest)> {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The addresses of the requests.
    pub(super) fn urls(&self) -> Vec<String> {
        self.requests()
            .into_iter()
            .map(|(_, request)| request.url)
            .collect()
    }

    /// The JSON bodies of the requests.
    pub(super) fn bodies(&self) -> Vec<Value> {
        self.requests()
            .into_iter()
            .filter_map(|(_, request)| serde_json::from_str(request.body.as_deref()?).ok())
            .collect()
    }
}

impl TradeTransport for FakeSite {
    fn send(&self, request: &TradeRequest) -> Result<TradeAnswer, TradeError> {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((self.clock.now(), request.clone()));
        (self.handler)(request)
    }
}

/// A client of `game` with a fake site that answers with `handler`.
pub(super) fn fake_client(
    game: Game,
    handler: impl Fn(&TradeRequest) -> Result<TradeAnswer, TradeError> + Send + Sync + 'static,
) -> (TradeClient, Arc<FakeSite>) {
    let clock = Arc::new(FakeClock::default());
    let site = Arc::new(FakeSite {
        clock: Arc::clone(&clock),
        handler: Box::new(handler),
        requests: Mutex::default(),
    });
    let client = TradeClient::new(game, Arc::clone(&site) as Arc<dyn TradeTransport>, clock);
    (client, site)
}

/// An answer with `status`, the JSON `body`, and `headers`.
pub(super) fn answer(status: u16, body: &Value, headers: &[(&str, &str)]) -> TradeAnswer {
    TradeAnswer {
        status,
        headers: headers
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect(),
        body: body.to_string(),
    }
}

/// An answer to a fetch of the IDs in the address, each with the weight of its number
/// (`item7` has 7).
pub(super) fn fetch_answer(request: &TradeRequest) -> TradeAnswer {
    let ids = request
        .url
        .split("fetch/")
        .nth(1)
        .and_then(|rest| rest.split('?').next())
        .unwrap_or_default();
    let entries: Vec<Value> = ids
        .split(',')
        .map(|id| {
            let weight: f64 = id.trim_start_matches("item").parse().unwrap_or(0.0);
            serde_json::json!({
                "id": id,
                "listing": {
                    "price": { "amount": 1, "currency": "chaos", "type": "~price" },
                    "whisper": "hi",
                    "account": { "name": "seller" },
                },
                "item": {
                    "rarity": "Rare",
                    "name": "Test",
                    "typeLine": "Gold Ring",
                    "pseudoMods": [{ "description": format!("Sum: {weight}") }],
                },
            })
        })
        .collect();
    answer(200, &serde_json::json!({ "result": entries }), &[])
}

/// IDs `item<first>` to `item<last>`.
pub(super) fn item_ids(first: u32, last: u32) -> Vec<String> {
    (first..=last)
        .map(|number| format!("item{number}"))
        .collect()
}

/// A watch that is not canceled and records each wait.
pub(super) struct Waits {
    pub(super) cancel: CancelToken,
    pub(super) waits: Mutex<Vec<i64>>,
}

impl Waits {
    pub(super) fn new() -> Self {
        Self {
            cancel: CancelToken::new(),
            waits: Mutex::default(),
        }
    }

    pub(super) fn record(&self, seconds: i64) {
        self.waits
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(seconds);
    }

    pub(super) fn recorded(&self) -> Vec<i64> {
        self.waits
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// A watch of `waits`.
macro_rules! watch {
    ($waits:expr) => {
        $crate::TradeWatch {
            cancel: &$waits.cancel,
            on_wait: &|seconds| $waits.record(seconds),
        }
    };
}
pub(super) use watch;
