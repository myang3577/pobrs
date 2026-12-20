//! The HTTPS transport of the trade search: the transport of build downloads, with JSON bodies
//! and all response headers.

use pob_trade::{TradeAnswer, TradeError, TradeRequest, TradeTransport};

use crate::import::TransferError;
use crate::import::transport::{Answer, Request, TIME_LIMIT, https_request, read_text};

/// Sends the requests of the trade search over HTTPS with the proxy of the system. The requests
/// have the User-Agent of the app and nothing about the user or the computer.
#[derive(Debug, Clone, Copy, Default)]
pub struct TradeHttps;

/// The HTTPS request of a trade request: a POST of JSON with a body, else a GET.
fn https_request_of(request: &TradeRequest) -> Request<'_> {
    match &request.body {
        Some(body) => Request::PostJson {
            url: &request.url,
            body,
        },
        None => Request::Get(&request.url),
    }
}

fn request_error(error: &TransferError) -> TradeError {
    TradeError::Request(error.to_string())
}

/// The trade answer of an HTTPS answer. An answer without a body has an empty body.
fn trade_answer(answer: Answer) -> Result<TradeAnswer, TradeError> {
    let Answer {
        status,
        headers,
        body,
    } = answer;
    let body = match read_text(body) {
        Ok(body) => body,
        Err(TransferError::Empty) => String::new(),
        Err(error) => return Err(request_error(&error)),
    };
    Ok(TradeAnswer {
        status,
        headers,
        body,
    })
}

impl TradeTransport for TradeHttps {
    fn send(&self, request: &TradeRequest) -> Result<TradeAnswer, TradeError> {
        let answer = https_request(https_request_of(request), TIME_LIMIT)
            .map_err(|error| request_error(&error))?;
        trade_answer(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_with_a_body_posts_json() {
        let search = TradeRequest {
            url: "https://www.pathofexile.com/api/trade/search/Standard".to_owned(),
            body: Some("{}".to_owned()),
        };
        assert_eq!(
            https_request_of(&search),
            Request::PostJson {
                url: "https://www.pathofexile.com/api/trade/search/Standard",
                body: "{}",
            }
        );
        let fetch = TradeRequest {
            url: "https://www.pathofexile.com/api/trade/fetch/a?query=b".to_owned(),
            body: None,
        };
        assert_eq!(https_request_of(&fetch), Request::Get(&fetch.url));
    }

    #[test]
    fn keeps_the_status_headers_and_body_of_an_answer() -> Result<(), TradeError> {
        let headers = vec![("Retry-After".to_owned(), "5".to_owned())];
        let answer = |body: &'static [u8]| Answer {
            status: 429,
            headers: headers.clone(),
            body: Box::new(body),
        };
        let found = trade_answer(answer(b"{}"))?;
        assert_eq!(
            (found.status, found.header("retry-after")),
            (429, Some("5"))
        );
        assert_eq!(found.body, "{}");
        assert_eq!(trade_answer(answer(b""))?.body, "");
        let error = trade_answer(answer(b"\xff"));
        assert!(matches!(error, Err(TradeError::Request(_))));
        Ok(())
    }
}
