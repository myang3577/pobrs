//! The HTTPS requests and the clock of the trade search. They are traits, so that tests answer
//! without the network and wait without sleeping.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::TradeError;

/// One request to the trade site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeRequest {
    /// The address.
    pub url: String,
    /// JSON body. A request with a body is a POST, else a GET.
    pub body: Option<String>,
}

/// The answer of the site to one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeAnswer {
    /// HTTP status.
    pub status: u16,
    /// Headers, as names and values.
    pub headers: Vec<(String, String)>,
    /// Body text.
    pub body: String,
}

impl TradeAnswer {
    /// The value of the header `name`, which is not case-sensitive.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// Whether the status is a success (2xx).
    #[must_use]
    pub const fn is_success(&self) -> bool {
        self.status >= 200 && self.status < 300
    }
}

/// Sends trade site requests. It sends the User-Agent of the app and no data about the user.
pub trait TradeTransport: Send + Sync {
    /// Sends `request` and returns the answer of any HTTP status.
    ///
    /// # Errors
    ///
    /// Returns [`TradeError::Request`] when the site cannot be reached or the answer cannot be
    /// read.
    fn send(&self, request: &TradeRequest) -> Result<TradeAnswer, TradeError>;
}

/// The time of the rate limits, in whole seconds as upstream `os.time()`.
pub trait TradeClock: Send + Sync {
    /// Seconds since the Unix epoch.
    fn now(&self) -> i64;
    /// Waits for `duration`.
    fn sleep(&self, duration: Duration);
}

/// The clock of the system.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl TradeClock for SystemClock {
    fn now(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|elapsed| i64::try_from(elapsed.as_secs()).ok())
            .unwrap_or_default()
    }

    fn sleep(&self, duration: Duration) {
        std::thread::sleep(duration);
    }
}
