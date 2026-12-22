//! Download of a build code from a build site.

use std::time::{Duration, Instant};

use pob_build::is_build_site_url;

use super::TransferError;
use super::transport::{Answer, Request, TIME_LIMIT, read_text};

/// Most redirects that one download follows.
const MAX_REDIRECTS: usize = 4;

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

/// Downloads the text at `url` with `send`. Each address, also of a redirect, must be an HTTPS
/// address of a build site.
pub(super) fn download_text(
    url: &str,
    mut send: impl FnMut(Request<'_>, Duration) -> Result<Answer, TransferError>,
) -> Result<String, TransferError> {
    let start = Instant::now();
    let mut url = url.to_owned();
    for _ in 0..=MAX_REDIRECTS {
        if !is_build_site_url(&url) {
            return Err(TransferError::RedirectSite);
        }
        let time_left = TIME_LIMIT.saturating_sub(start.elapsed());
        if time_left.is_zero() {
            return Err(TransferError::Timeout);
        }
        let answer = send(Request::Get(&url), time_left)?;
        let location = answer
            .headers
            .iter()
            .find_map(|(name, value)| name.eq_ignore_ascii_case("location").then(|| value.clone()));
        match (answer.status, location) {
            (200, _) => return read_text(answer.body),
            (301 | 302 | 303 | 307 | 308, Some(location)) => {
                url = redirect_url(&url, &location).ok_or(TransferError::InvalidRedirect)?;
            }
            (404 | 410, _) => return Err(TransferError::BuildMissing),
            (status, _) => return Err(TransferError::Status(status)),
        }
    }
    Err(TransferError::RedirectLimit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(status: u16, location: Option<&str>, body: &'static [u8]) -> Answer {
        Answer {
            status,
            headers: location
                .map(|location| ("Location".to_owned(), location.to_owned()))
                .into_iter()
                .collect(),
            body: Box::new(body),
        }
    }

    /// Downloads from a site that answers with `answers` in order. Also returns the addresses
    /// of the requests.
    fn download(url: &str, answers: Vec<Answer>) -> (Result<String, TransferError>, Vec<String>) {
        let mut answers = answers.into_iter();
        let mut requests = Vec::new();
        let result = download_text(url, |request, _| {
            requests.push(request.url().to_owned());
            answers.next().ok_or(TransferError::Empty)
        });
        (result, requests)
    }

    #[test]
    fn downloads_the_text_of_a_build_site() {
        let (result, requests) =
            download("https://pobb.in/pob/abc", vec![answer(200, None, b"eNrt")]);
        assert_eq!(result.as_deref().ok(), Some("eNrt"));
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
        assert_eq!(result.as_deref().ok(), Some("eNrt"));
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
                result.is_err_and(|err| err.to_string().contains("unsupported site")),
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
        assert!(result.is_err_and(|err| err.to_string().contains("too many redirects")));
        assert_eq!(requests.len(), MAX_REDIRECTS + 1);
    }

    #[test]
    fn rejects_answers_that_are_not_a_build_code() {
        let cases = [
            (answer(404, None, b"no"), "build not found"),
            (answer(500, None, b"no"), "HTTP 500"),
            (answer(302, None, b""), "HTTP 302"),
            (answer(200, None, b""), "empty response"),
            (answer(200, None, b"\xff\xfe"), "valid UTF-8 text"),
        ];
        for (reply, expected) in cases {
            let (result, _) = download("https://pobb.in/pob/abc", vec![reply]);
            assert!(
                result.is_err_and(|err| err.to_string().contains(expected)),
                "{expected}"
            );
        }
    }

    #[test]
    fn rejects_a_download_that_is_too_large() {
        let mut endless = answer(200, None, b"");
        endless.body = Box::new(std::io::repeat(b'a'));
        let (result, _) = download("https://pobb.in/pob/abc", vec![endless]);
        assert!(result.is_err_and(|err| err.to_string().contains("too large")));
    }
}
