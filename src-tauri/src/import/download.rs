//! Download of a build code from a build site.

use std::io::Read;
use std::time::{Duration, Instant};

use pob_app::is_build_site_url;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// Time limit of a download with all its redirects.
const TIME_LIMIT: Duration = Duration::from_secs(20);
/// Size limit of a build code. A large build code has some hundred kilobytes.
const MAX_BYTES: usize = 8 * 1024 * 1024;
/// Most redirects that one download follows.
const MAX_REDIRECTS: usize = 4;
/// Says what the request is for, and nothing about the user or the computer.
const USER_AGENT: &str = "build-importer/1.0";

/// Answer of a site to one request.
pub(super) struct Answer {
    status: u16,
    /// Address of a redirect.
    location: Option<String>,
    body: Box<dyn Read>,
}

/// Sends one HTTPS request. It does not follow a redirect.
pub(super) fn https_get(url: &str, time_limit: Duration) -> Result<Answer, String> {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    let agent = Agent::new_with_config(
        Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .timeout_global(Some(time_limit))
            .user_agent(USER_AGENT)
            .tls_config(tls)
            .build(),
    );
    let response = agent.get(url).call().map_err(|err| err.to_string())?;
    let location = response
        .headers()
        .get("location")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    Ok(Answer {
        status: response.status().as_u16(),
        location,
        body: Box::new(response.into_body().into_reader()),
    })
}

/// Returns the address of a redirect from `url`.
fn redirect_url(url: &str, location: &str) -> Option<String> {
    if location.starts_with("//") {
        return Some(format!("https:{location}"));
    }
    if !location.starts_with('/') {
        return Some(location.to_owned());
    }
    let host = url.strip_prefix("https://")?.split('/').next()?;
    Some(format!("https://{host}{location}"))
}

fn read_text(body: impl Read) -> Result<String, String> {
    let mut bytes = Vec::new();
    body.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|err| format!("the download failed: {err}"))?;
    if bytes.len() > MAX_BYTES {
        return Err("the download is too large for a build".to_owned());
    }
    if bytes.is_empty() {
        return Err("the site sent no data".to_owned());
    }
    String::from_utf8(bytes).map_err(|_| "the download is not text".to_owned())
}

/// Downloads the text at `url` with `get`. Each address, also of a redirect, must be an HTTPS
/// address of a build site.
pub(super) fn download_text(
    url: &str,
    mut get: impl FnMut(&str, Duration) -> Result<Answer, String>,
) -> Result<String, String> {
    let start = Instant::now();
    let mut url = url.to_owned();
    for _ in 0..=MAX_REDIRECTS {
        if !is_build_site_url(&url) {
            return Err("the site sent the app to an address that is not a build site".to_owned());
        }
        let time_left = TIME_LIMIT.saturating_sub(start.elapsed());
        if time_left.is_zero() {
            return Err("the site took too long".to_owned());
        }
        let answer = get(&url, time_left)?;
        match (answer.status, answer.location) {
            (200, _) => return read_text(answer.body),
            (301 | 302 | 303 | 307 | 308, Some(location)) => {
                url = redirect_url(&url, &location).ok_or("the site sent a bad redirect")?;
            }
            (404 | 410, _) => return Err("the site does not have this build".to_owned()),
            (status, _) => return Err(format!("the site answered with status {status}")),
        }
    }
    Err("the site sent too many redirects".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(status: u16, location: Option<&str>, body: &'static [u8]) -> Answer {
        Answer {
            status,
            location: location.map(str::to_owned),
            body: Box::new(body),
        }
    }

    /// Downloads from a site that answers with `answers` in order. Also returns the addresses
    /// of the requests.
    fn download(url: &str, answers: Vec<Answer>) -> (Result<String, String>, Vec<String>) {
        let mut answers = answers.into_iter();
        let mut requests = Vec::new();
        let result = download_text(url, |url, _| {
            requests.push(url.to_owned());
            answers.next().ok_or_else(|| "no more answers".to_owned())
        });
        (result, requests)
    }

    #[test]
    fn downloads_the_text_of_a_build_site() {
        let (result, requests) =
            download("https://pobb.in/pob/abc", vec![answer(200, None, b"eNrt")]);
        assert_eq!(result.as_deref(), Ok("eNrt"));
        assert_eq!(requests, ["https://pobb.in/pob/abc"]);
    }

    #[test]
    fn follows_redirects_between_build_sites() {
        let (result, requests) = download(
            "https://pobb.in/pob/abc",
            vec![
                answer(301, Some("/pob/def"), b""),
                answer(302, Some("//pob.codes/b/ghi"), b""),
                answer(307, Some("https://api.pob.codes/ghi/raw"), b""),
                answer(200, None, b"eNrt"),
            ],
        );
        assert_eq!(result.as_deref(), Ok("eNrt"));
        assert_eq!(
            requests,
            [
                "https://pobb.in/pob/abc",
                "https://pobb.in/pob/def",
                "https://pob.codes/b/ghi",
                "https://api.pob.codes/ghi/raw",
            ]
        );
    }

    #[test]
    fn does_not_request_an_address_that_is_not_an_https_build_site() {
        for location in [
            "https://example.com/abc",
            "http://pobb.in/pob/abc",
            "//example.com/abc",
            "//pobb.in@example.com/abc",
            "file:///etc/passwd",
            "relative",
        ] {
            let (result, requests) = download(
                "https://pobb.in/pob/abc",
                vec![answer(302, Some(location), b""), answer(200, None, b"eNrt")],
            );
            assert!(
                result.is_err_and(|err| err.contains("not a build site")),
                "{location}"
            );
            assert_eq!(requests, ["https://pobb.in/pob/abc"], "{location}");
        }
        let (result, requests) = download("https://example.com/", Vec::new());
        assert!(result.is_err());
        assert_eq!(requests, Vec::<String>::new());
    }

    #[test]
    fn stops_after_too_many_redirects() {
        let loops = (0..10)
            .map(|_| answer(302, Some("/pob/abc"), b""))
            .collect();
        let (result, requests) = download("https://pobb.in/pob/abc", loops);
        assert!(result.is_err_and(|err| err.contains("too many redirects")));
        assert_eq!(requests.len(), MAX_REDIRECTS + 1);
    }

    #[test]
    fn rejects_answers_that_are_not_a_build_code() {
        let cases = [
            (answer(404, None, b"no"), "does not have this build"),
            (answer(500, None, b"no"), "status 500"),
            (answer(302, None, b""), "status 302"),
            (answer(200, None, b""), "no data"),
            (answer(200, None, b"\xff\xfe"), "not text"),
        ];
        for (reply, expected) in cases {
            let (result, _) = download("https://pobb.in/pob/abc", vec![reply]);
            assert!(
                result.is_err_and(|err| err.contains(expected)),
                "{expected}"
            );
        }
    }

    #[test]
    fn rejects_a_download_that_is_too_large() {
        let mut endless = answer(200, None, b"");
        endless.body = Box::new(std::io::repeat(b'a'));
        let (result, _) = download("https://pobb.in/pob/abc", vec![endless]);
        assert!(result.is_err_and(|err| err.contains("too large")));
    }
}
