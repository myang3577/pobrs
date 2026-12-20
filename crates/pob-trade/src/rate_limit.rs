//! The rate limits of the trade API from the `X-Rate-Limit-*` headers of GGG
//! (`TradeQueryRateLimiter.lua`, <https://www.pathofexile.com/forum/view-thread/2079853>).
//!
//! A policy has rules (for example `ip` and `account`). A rule has a limit and a state for each
//! window of seconds. The limiter counts its own requests between answers and takes the state of
//! the site from the answer of the last pending request.

use std::collections::{BTreeMap, HashMap};

/// The time that blocks requests of a policy until the first answer tells its limits
/// (`1956528000` upstream).
pub(super) const BLOCKED: i64 = 1_956_528_000;
/// Requests of each window that the app leaves for the browser and other trade tools.
const LIMIT_MARGIN: u32 = 1;

/// The requests and the timeout of one window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Window {
    request: u32,
    timeout: i64,
}

/// The limits and the state of one rule, by window length in seconds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Rule {
    limits: BTreeMap<i64, Window>,
    state: BTreeMap<i64, Window>,
}

/// The rules of one policy, by lowercase rule name.
type Policy = BTreeMap<String, Rule>;

/// Times of the requests of one policy.
#[derive(Debug, Clone, Default)]
struct History {
    /// Newest first.
    timestamps: Vec<i64>,
    max_window: i64,
    last_check: Option<i64>,
}

/// The limits of the trade API.
#[derive(Debug, Default)]
pub(super) struct RateLimiter {
    policies: HashMap<String, Policy>,
    retry_after: HashMap<String, i64>,
    last_update: HashMap<String, i64>,
    history: HashMap<String, History>,
    pending: HashMap<String, Vec<u64>>,
    next_id: u64,
}

/// Lowercase header names and values.
fn header_map(headers: &[(String, String)]) -> HashMap<String, &str> {
    headers
        .iter()
        .map(|(key, value)| (key.to_ascii_lowercase(), value.trim()))
        .collect()
}

/// Windows of a header, for example `8:10:60,15:60:120` (requests, seconds, timeout).
fn parse_windows(value: &str) -> BTreeMap<i64, Window> {
    value
        .split(',')
        .filter_map(|bucket| {
            let mut parts = bucket
                .split(':')
                .map(|part| part.trim().parse::<i64>().ok());
            let (request, window, timeout) = (parts.next()??, parts.next()??, parts.next()??);
            let request = u32::try_from(request).ok()?;
            Some((window, Window { request, timeout }))
        })
        .collect()
}

/// The policy that `headers` describe, with its name (`ParsePolicy`). `default_name` names a
/// policy without an `X-Rate-Limit-Policy` header. The retry time is `now` plus `Retry-After`.
fn parse_policy(
    headers: &[(String, String)],
    default_name: &str,
    now: i64,
) -> (String, Policy, Option<i64>) {
    let headers = header_map(headers);
    let name = headers
        .get("x-rate-limit-policy")
        .map_or(default_name, |name| name)
        .to_owned();
    let retry_after = headers
        .get("retry-after")
        .and_then(|value| value.parse::<i64>().ok())
        .map(|seconds| now + seconds);
    let rules = headers.get("x-rate-limit-rules").map_or("", |rules| rules);
    let policy = rules
        .split(',')
        .map(|rule| rule.trim().to_ascii_lowercase())
        .filter(|rule| !rule.is_empty())
        .filter_map(|rule| {
            let limits = headers.get(&format!("x-rate-limit-{rule}"))?;
            let state = headers.get(&format!("x-rate-limit-{rule}-state"))?;
            let rule_value = Rule {
                limits: parse_windows(limits),
                state: parse_windows(state),
            };
            Some((rule, rule_value))
        })
        .collect();
    (name, policy, retry_after)
}

/// Raises the request counts of `current` to the counts of `answer` (`UpdateFromHeader` while
/// other requests are pending).
fn raise_counts(current: &mut Policy, answer: &Policy) {
    for (rule_name, rule) in answer {
        let Some(current_rule) = current.get_mut(rule_name) else {
            continue;
        };
        for (window, state) in &rule.state {
            if let Some(old) = current_rule.state.get_mut(window) {
                old.request = old.request.max(state.request);
            }
        }
    }
}

/// The request times of a policy.
struct RequestTimes<'a> {
    /// The requests of the app, newest first.
    timestamps: &'a [i64],
    now: i64,
    /// The time of the last answer or request.
    last_update: i64,
}

/// The first time that one window allows a request. One more second makes up for the whole
/// seconds of the clock.
fn window_next_time(window: i64, limit: Window, state: Window, times: &RequestTimes<'_>) -> i64 {
    let RequestTimes {
        timestamps,
        now,
        last_update,
    } = *times;
    let mut next = now;
    if state.timeout > 0 {
        next = next.max(last_update + state.timeout + 1);
    }
    if state.request >= limit.request {
        let in_window = timestamps
            .iter()
            .take_while(|&&timestamp| timestamp >= now - window)
            .count();
        next = match in_window.checked_sub(1) {
            // The site counts requests that the app did not send.
            None => next.max(last_update + limit.timeout + 1),
            Some(oldest) => next.max(timestamps[oldest] + window + 1),
        };
    }
    next
}

impl RateLimiter {
    /// Takes the limits and the state of an answer (`UpdateFromHeader`). While other requests of
    /// the policy are pending, it only raises the request counts.
    pub(super) fn update_from_headers(
        &mut self,
        headers: &[(String, String)],
        default_name: &str,
        now: i64,
    ) {
        let (name, mut policy, retry_after) = parse_policy(headers, default_name, now);
        if let Some(retry_after) = retry_after {
            self.retry_after.insert(name.clone(), retry_after);
        }
        for rule in policy.values_mut() {
            for window in rule.limits.values_mut() {
                window.request = window.request.saturating_sub(LIMIT_MARGIN).max(1);
            }
        }
        let max_window = policy
            .values()
            .flat_map(|rule| rule.limits.keys().copied())
            .max()
            .unwrap_or(0);
        let no_pending = self.pending.get(&name).is_none_or(Vec::is_empty);
        match self.policies.get_mut(&name) {
            Some(current) if !no_pending => raise_counts(current, &policy),
            _ => {
                self.policies.insert(name.clone(), policy);
            }
        }
        self.last_update.insert(name.clone(), now);
        self.history.entry(name).or_default().max_window = max_window;
    }

    /// Counts a request of `policy` that starts at `now` and returns its ID, or returns the first
    /// time that the request may start (`NextRequestTime` and `InsertRequest` in one step). The
    /// time is [`BLOCKED`] while the first request of the policy waits for the limits.
    pub(super) fn try_acquire(&mut self, policy: &str, now: i64) -> Result<u64, i64> {
        let next = self.next_request_time(policy, now);
        if now < next {
            return Err(next);
        }
        Ok(self.insert_request(policy, now))
    }

    /// The first time that a request of `policy` may start (`NextRequestTime`).
    fn next_request_time(&mut self, policy: &str, now: i64) -> i64 {
        if !self.policies.contains_key(policy) {
            let waiting = self.pending.get(policy).is_some_and(|ids| !ids.is_empty());
            return if waiting { BLOCKED } else { now };
        }
        if let Some(&retry_after) = self.retry_after.get(policy)
            && retry_after >= now
        {
            return retry_after.max(now);
        }
        self.age_out_requests(policy, now);
        let last_update = self.last_update.get(policy).copied().unwrap_or(now);
        let timestamps = self
            .history
            .get(policy)
            .map_or(&[][..], |history| &history.timestamps);
        let mut next = now;
        for rule in self
            .policies
            .get(policy)
            .into_iter()
            .flat_map(BTreeMap::values)
        {
            for (&window, &limit) in &rule.limits {
                let state = rule.state.get(&window).copied().unwrap_or(Window {
                    request: 0,
                    timeout: 0,
                });
                let times = RequestTimes {
                    timestamps,
                    now,
                    last_update,
                };
                next = next.max(window_next_time(window, limit, state, &times));
            }
        }
        next
    }

    /// Counts a request of `policy` that starts at `now` and returns its ID (`InsertRequest`).
    fn insert_request(&mut self, policy: &str, now: i64) -> u64 {
        let history = self.history.entry(policy.to_owned()).or_default();
        let index = history
            .timestamps
            .iter()
            .position(|&timestamp| now >= timestamp)
            .unwrap_or(0);
        history.timestamps.insert(index, now);
        if let Some(rules) = self.policies.get_mut(policy) {
            for window in rules.values_mut().flat_map(|rule| rule.state.values_mut()) {
                window.request += 1;
            }
            self.last_update.insert(policy.to_owned(), now);
        }
        let id = self.next_id;
        self.next_id += 1;
        self.pending.entry(policy.to_owned()).or_default().push(id);
        id
    }

    /// Ends the pending request `id` of `policy` (`FinishRequest`).
    pub(super) fn finish_request(&mut self, policy: &str, id: u64) {
        if let Some(pending) = self.pending.get_mut(policy) {
            pending.retain(|&pending_id| pending_id != id);
        }
    }

    /// Takes the requests that left a window since the last check out of the state, and drops
    /// the times that are older than every window (`AgeOutRequests`). One check takes at most one
    /// request out of each window.
    fn age_out_requests(&mut self, policy: &str, now: i64) {
        let Some(history) = self.history.get_mut(policy) else {
            return;
        };
        let last_check = *history.last_check.get_or_insert(now);
        if last_check == now {
            return;
        }
        let rules = self.policies.entry(policy.to_owned()).or_default();
        let mut decremented: Vec<(String, i64)> = Vec::new();
        for &timestamp in history.timestamps.iter().rev() {
            for (rule_name, rule) in rules.iter_mut() {
                for (&window, state) in &mut rule.state {
                    let left = timestamp >= last_check - window && timestamp < now - window;
                    let key = (rule_name.clone(), window);
                    if left && !decremented.contains(&key) {
                        state.request = state.request.saturating_sub(1);
                        decremented.push(key);
                    }
                }
            }
        }
        let oldest = now - history.max_window;
        history.timestamps.retain(|&timestamp| timestamp >= oldest);
        history.last_check = Some(now);
    }
}

#[cfg(test)]
mod tests;
