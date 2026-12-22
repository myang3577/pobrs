//! Upload of a build code to pobb.in, which upstream "Share" does (`buildSites.UploadBuild`).

use std::time::Duration;

use super::TransferError;
use super::transport::{Answer, Request, TIME_LIMIT, https_request, read_text};
use crate::SessionError;

/// Name of the site that shares builds.
pub const SHARE_SITE: &str = "pobb.in";
/// Address that takes a build code (upstream `postUrl`).
const UPLOAD_URL: &str = "https://pobb.in/pob/";
/// Start of a build link, before the build ID that the site sends (upstream `codeOut`).
const LINK_PREFIX: &str = "https://pobb.in/";
/// Longest build ID that the app takes. A pobb.in ID has about 12 characters.
const MAX_ID_LEN: usize = 64;

/// Uploads a build code to pobb.in and returns the link to the build. The request has the code
/// and nothing about the user or the computer.
///
/// # Errors
///
/// Returns an error if the upload fails or the site does not send a build ID.
pub fn share_build_code(code: &str) -> Result<String, SessionError> {
    upload_build_code(code, https_request).map_err(|source| SessionError::Upload {
        site: SHARE_SITE,
        source,
    })
}

/// Uploads `code` with `send` and returns the link to the build.
fn upload_build_code(
    code: &str,
    send: impl FnOnce(Request<'_>, Duration) -> Result<Answer, TransferError>,
) -> Result<String, TransferError> {
    let answer = send(
        Request::Post {
            url: UPLOAD_URL,
            body: code,
        },
        TIME_LIMIT,
    )?;
    if answer.status != 200 {
        return Err(TransferError::Status(answer.status));
    }
    build_link(&read_text(answer.body)?)
}

/// The link of the build whose ID the site sent.
fn build_link(answer: &str) -> Result<String, TransferError> {
    let id = answer.trim();
    let is_id = !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !is_id {
        return Err(TransferError::InvalidBuildId);
    }
    Ok(format!("{LINK_PREFIX}{id}"))
}

#[cfg(test)]
mod tests {
    use pob_build::{BuildLinkSource, find_build_link};
    use pob_core::Game;

    use super::*;

    fn answer(status: u16, body: &'static [u8]) -> Answer {
        Answer {
            status,
            headers: Vec::new(),
            body: Box::new(body),
        }
    }

    /// Uploads `code` to a site that answers with `reply`. Also returns the request.
    fn upload(
        code: &str,
        reply: Result<Answer, TransferError>,
    ) -> (Result<String, TransferError>, Option<(String, String)>) {
        let mut request = None;
        let result = upload_build_code(code, |sent, time_limit| {
            assert_eq!(time_limit, TIME_LIMIT);
            if let Request::Post { url, body } = sent {
                request = Some((url.to_owned(), body.to_owned()));
            }
            reply
        });
        (result, request)
    }

    #[test]
    fn posts_the_code_to_pobbin_and_returns_the_build_link() {
        let (result, request) = upload("eNrt-_x", Ok(answer(200, b"xz9HuGz0QQKc\n")));
        assert_eq!(result.ok().as_deref(), Some("https://pobb.in/xz9HuGz0QQKc"));
        assert_eq!(
            request,
            Some(("https://pobb.in/pob/".to_owned(), "eNrt-_x".to_owned()))
        );
    }

    #[test]
    fn the_build_link_imports_from_pobbin() -> Result<(), Box<dyn std::error::Error>> {
        let link = build_link("xz9HuGz0QQKc")?;
        for game in [Game::Poe1, Game::Poe2] {
            let found = find_build_link(&link, game)?.ok_or("expected a build link")?;
            assert_eq!(found.site, SHARE_SITE);
            assert_eq!(
                found.source,
                BuildLinkSource::Code("https://pobb.in/pob/xz9HuGz0QQKc".to_owned())
            );
        }
        Ok(())
    }

    #[test]
    fn rejects_answers_that_are_not_a_build_id() {
        let cases = [
            (answer(500, b"xz9HuGz0QQKc"), "HTTP 500"),
            (answer(413, b"too large"), "HTTP 413"),
            (answer(302, b""), "HTTP 302"),
            (answer(200, b""), "empty response"),
            (answer(200, b"\xff\xfe"), "valid UTF-8 text"),
            (
                answer(200, b"<html>error</html>"),
                "didn't return a build link",
            ),
            (answer(200, b"abc/../def"), "didn't return a build link"),
            (answer(200, b"   \n"), "didn't return a build link"),
            (
                answer(200, &[b'a'; MAX_ID_LEN + 1]),
                "didn't return a build link",
            ),
        ];
        for (reply, expected) in cases {
            let (result, _) = upload("eNrt", Ok(reply));
            assert!(
                result.is_err_and(|err| err.to_string().contains(expected)),
                "{expected}"
            );
        }
    }

    #[test]
    fn a_failed_request_is_an_upload_error() {
        let (result, _) = upload("eNrt", Err(TransferError::Timeout));
        assert!(matches!(result, Err(TransferError::Timeout)));
        let error = SessionError::Upload {
            site: SHARE_SITE,
            source: TransferError::Timeout,
        };
        assert_eq!(error.to_string(), "pobb.in: request timed out");
    }
}
