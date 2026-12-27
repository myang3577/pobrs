//! The requests to the economy endpoints of poe.ninja.

use crate::import::TransferError;
use crate::import::transport::{Answer, Request, TIME_LIMIT, https_request, read_text};
use crate::poe_ninja::PoeNinjaHttps;

/// The answer of poe.ninja to one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NinjaAnswer {
    /// HTTP status. 304 says that the version of the request is current.
    pub status: u16,
    /// The version of the body.
    pub etag: Option<String>,
    /// The text of an answer with status 200, else empty.
    pub body: String,
}

/// Where the app gets the prices of poe.ninja.
pub trait PoeNinjaSource: Send + Sync {
    /// Gets `url`. With `etag`, poe.ninja sends the body only if it has another version.
    ///
    /// # Errors
    ///
    /// Returns an error if poe.ninja cannot be reached or the answer cannot be read.
    fn get(&self, url: &str, etag: Option<&str>) -> Result<NinjaAnswer, TransferError>;
}

impl PoeNinjaSource for PoeNinjaHttps {
    fn get(&self, url: &str, etag: Option<&str>) -> Result<NinjaAnswer, TransferError> {
        let request = match etag {
            Some(etag) => Request::GetIfChanged { url, etag },
            None => Request::Get(url),
        };
        ninja_answer(https_request(request, TIME_LIMIT)?)
    }
}

/// Reads an HTTPS answer. An answer without the data can have no body.
pub(super) fn ninja_answer(answer: Answer) -> Result<NinjaAnswer, TransferError> {
    let etag = answer
        .headers
        .into_iter()
        .find_map(|(name, value)| name.eq_ignore_ascii_case("etag").then_some(value));
    let body = match answer.status {
        200 => read_text(answer.body)?,
        _ => String::new(),
    };
    Ok(NinjaAnswer {
        status: answer.status,
        etag,
        body,
    })
}
