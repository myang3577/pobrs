use super::*;

const POLICY: &str = "trade-search-request-limit";

fn headers(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

/// An answer with one `Ip` rule of `limits` and `state`.
fn ip_rule(limits: &str, state: &str) -> Vec<(String, String)> {
    headers(&[
        ("X-Rate-Limit-Policy", POLICY),
        ("X-Rate-Limit-Rules", "Ip"),
        ("X-Rate-Limit-Ip", limits),
        ("X-Rate-Limit-Ip-State", state),
    ])
}

fn window(limiter: &RateLimiter, part: fn(&Rule) -> &BTreeMap<i64, Window>, secs: i64) -> Window {
    let rule = &limiter.policies[POLICY]["ip"];
    part(rule)[&secs]
}

#[test]
fn parses_every_rule_of_a_policy() {
    let answer = headers(&[
        ("X-Rate-Limit-Policy", POLICY),
        ("X-Rate-Limit-Rules", "Ip,Account"),
        ("X-Rate-Limit-Ip", "8:10:60,15:60:120"),
        ("X-Rate-Limit-Ip-State", "7:10:60,14:60:120"),
        ("X-Rate-Limit-Account", "2:5:60"),
        ("X-Rate-Limit-Account-State", "1:5:60"),
        ("Retry-After", "10"),
    ]);
    let (name, policy, retry_after) = parse_policy(&answer, "fallback", 1000);
    assert_eq!(name, POLICY);
    assert_eq!(retry_after, Some(1010));
    let ip = &policy["ip"];
    assert_eq!(
        ip.limits[&10],
        Window {
            request: 8,
            timeout: 60
        }
    );
    assert_eq!(
        ip.limits[&60],
        Window {
            request: 15,
            timeout: 120
        }
    );
    assert_eq!(ip.state[&10].request, 7);
    assert_eq!(policy["account"].limits[&5].request, 2);
}

#[test]
fn names_a_policy_without_a_policy_header_by_the_request() {
    let answer = headers(&[("Content-Type", "application/json")]);
    let (name, policy, retry_after) = parse_policy(&answer, POLICY, 0);
    assert_eq!(name, POLICY);
    assert!(policy.is_empty());
    assert_eq!(retry_after, None);
}

#[test]
fn leaves_a_margin_of_one_request_in_each_window() {
    let mut limiter = RateLimiter::default();
    limiter.update_from_headers(&ip_rule("5:10:60,1:300:60", "4:10:0,0:300:0"), POLICY, 1000);
    assert_eq!(window(&limiter, |rule| &rule.limits, 10).request, 4);
    assert_eq!(window(&limiter, |rule| &rule.limits, 300).request, 1);
    assert_eq!(limiter.history[POLICY].max_window, 300);
}

#[test]
fn the_first_request_goes_and_the_next_waits_for_its_answer() {
    let mut limiter = RateLimiter::default();
    assert_eq!(limiter.next_request_time(POLICY, 1000), 1000);
    let id = limiter.insert_request(POLICY, 1000);
    assert_eq!(limiter.next_request_time(POLICY, 1000), BLOCKED);
    limiter.finish_request(POLICY, id);
    // A request that ended without an answer does not block the next one.
    assert_eq!(limiter.next_request_time(POLICY, 1001), 1001);
    limiter.update_from_headers(&ip_rule("8:10:60", "1:10:0"), POLICY, 1001);
    assert_eq!(limiter.next_request_time(POLICY, 1001), 1001);
}

#[test]
fn waits_for_the_retry_after_time() {
    let mut limiter = RateLimiter::default();
    limiter.update_from_headers(&ip_rule("8:10:60", "1:10:0"), POLICY, 1000);
    limiter.retry_after.insert(POLICY.to_owned(), 1010);
    assert_eq!(limiter.next_request_time(POLICY, 1000), 1010);
    assert_eq!(limiter.next_request_time(POLICY, 1011), 1011);
}

#[test]
fn waits_until_the_oldest_request_leaves_a_full_window() {
    let mut limiter = RateLimiter::default();
    // Two requests of a window of 10 seconds, with the margin one.
    limiter.update_from_headers(&ip_rule("2:10:60", "0:10:0"), POLICY, 1000);
    let id = limiter.insert_request(POLICY, 1000);
    limiter.finish_request(POLICY, id);
    assert_eq!(limiter.next_request_time(POLICY, 1005), 1011);
    assert_eq!(limiter.next_request_time(POLICY, 1011), 1011);
}

#[test]
fn a_window_full_of_requests_of_other_tools_waits_for_its_timeout() {
    let mut limiter = RateLimiter::default();
    limiter.update_from_headers(&ip_rule("2:10:60", "5:10:0"), POLICY, 1000);
    assert_eq!(limiter.next_request_time(POLICY, 1000), 1061);
}

#[test]
fn a_restricted_state_waits_for_its_timeout() {
    let mut limiter = RateLimiter::default();
    limiter.update_from_headers(&ip_rule("8:10:60", "9:10:60"), POLICY, 1000);
    assert_eq!(limiter.next_request_time(POLICY, 1000), 1061);
}

#[test]
fn an_answer_during_other_requests_only_raises_the_counts() {
    let mut limiter = RateLimiter::default();
    limiter.update_from_headers(&ip_rule("8:10:60", "1:10:0"), POLICY, 1000);
    let first = limiter.insert_request(POLICY, 1001);
    let second = limiter.insert_request(POLICY, 1001);
    assert_eq!(window(&limiter, |rule| &rule.state, 10).request, 3);
    limiter.finish_request(POLICY, first);
    limiter.update_from_headers(&ip_rule("8:10:60", "2:10:0"), POLICY, 1002);
    assert_eq!(window(&limiter, |rule| &rule.state, 10).request, 3);
    limiter.update_from_headers(&ip_rule("8:10:60", "5:10:0"), POLICY, 1002);
    assert_eq!(window(&limiter, |rule| &rule.state, 10).request, 5);
    limiter.finish_request(POLICY, second);
    limiter.update_from_headers(&ip_rule("8:10:60", "2:10:0"), POLICY, 1003);
    assert_eq!(window(&limiter, |rule| &rule.state, 10).request, 2);
}

#[test]
fn ages_out_old_requests_once_per_window() {
    let mut limiter = RateLimiter::default();
    limiter.update_from_headers(&ip_rule("8:10:60", "2:10:0"), POLICY, 990);
    let history = limiter.history.entry(POLICY.to_owned()).or_default();
    history.timestamps = vec![995, 985];
    history.max_window = 10;
    history.last_check = Some(990);
    limiter.age_out_requests(POLICY, 1000);
    assert_eq!(window(&limiter, |rule| &rule.state, 10).request, 1);
    assert_eq!(limiter.history[POLICY].timestamps, [995]);
}
