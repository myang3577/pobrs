//! Use `WinHTTP` with automatic proxy selection for the current user.

use std::io::Cursor;
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

use ureq::http::Uri;
use winhttp::{DecompressionFlags, DisableFlags, RedirectPolicy, Request, Session, SessionConfig};

use super::{
    Answer, ETAG_CONDITION, FORM_CONTENT_TYPE, JSON_CONTENT_TYPE, MAX_BYTES, TransferError,
    USER_AGENT, system_error,
};

pub(super) fn https_request(
    request: super::Request<'_>,
    deadline: Instant,
) -> Result<Answer, TransferError> {
    let url = request.url().parse::<Uri>().map_err(system_error)?;
    let etag = match request {
        super::Request::GetIfChanged { etag, .. } => Some(etag.to_owned()),
        _ => None,
    };
    let body = match request {
        super::Request::Get(_) | super::Request::GetIfChanged { .. } => None,
        super::Request::Post { body, .. } => Some((FORM_CONTENT_TYPE, body.to_owned())),
        super::Request::PostJson { body, .. } => Some((JSON_CONTENT_TYPE, body.to_owned())),
    };
    let (sender, receiver) = sync_channel(1);
    thread::Builder::new()
        .spawn(move || {
            let body = body.as_ref().map(|(kind, body)| (*kind, body.as_str()));
            let _ = sender.send(send(&url, etag.as_deref(), body, || {
                deadline.saturating_duration_since(Instant::now())
            }));
        })
        .map_err(system_error)?;
    match receiver.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        Ok(result) => result,
        Err(RecvTimeoutError::Timeout) => Err(TransferError::Timeout),
        Err(error) => Err(system_error(error)),
    }
}

/// Sends a GET, with `etag` only for another version, or a POST of `body` with its content type.
fn send(
    url: &Uri,
    etag: Option<&str>,
    body: Option<(&str, &str)>,
    time_left: impl Fn() -> Duration,
) -> Result<Answer, TransferError> {
    if time_left().is_zero() {
        return Err(TransferError::Timeout);
    }
    let host = url.host().ok_or(TransferError::RedirectSite)?;
    let path = url.path_and_query().map_or("/", |path| path.as_str());
    let timeout = u32::try_from(time_left().as_millis())
        .unwrap_or(u32::MAX)
        .max(1);
    let session = Session::with_config(SessionConfig {
        user_agent: USER_AGENT.to_owned(),
        connect_timeout_ms: timeout,
        send_timeout_ms: timeout,
        receive_timeout_ms: timeout,
    })
    .map_err(system_error)?;
    let conn = session
        .connect(host, url.port_u16().unwrap_or(443))
        .map_err(system_error)?;
    let request = match body {
        None => {
            let get = conn.request("GET", path);
            match etag {
                Some(etag) => get.header(ETAG_CONDITION, etag),
                None => get,
            }
        }
        Some((content_type, _)) => conn
            .request("POST", path)
            .header("Content-Type", content_type),
    }
    .secure()
    .build()
    .map_err(system_error)?;
    request
        .set_redirect_policy_typed(RedirectPolicy::Never)
        .map_err(system_error)?;
    request
        .disable_feature_typed(DisableFlags::COOKIES)
        .map_err(system_error)?;
    request
        .set_decompression_typed(DecompressionFlags::GZIP)
        .map_err(system_error)?;
    match body {
        None => request.send(),
        Some((_, body)) => request.send_with_body(body.as_bytes()),
    }
    .map_err(system_error)?;
    if time_left().is_zero() {
        return Err(TransferError::Timeout);
    }
    request.receive_response().map_err(system_error)?;
    let status = request.status_code().map_err(system_error)?;
    let headers = request.raw_headers().map_or_else(
        |_| Vec::new(),
        |headers| {
            headers
                .lines()
                .filter_map(|line| line.split_once(':'))
                .map(|(name, value)| (name.trim().to_owned(), value.trim().to_owned()))
                .collect()
        },
    );
    // A trade site error explains itself in the body of an answer that is not 200.
    let bytes = read_body(&request, time_left)?;
    Ok(Answer {
        status,
        headers,
        body: Box::new(Cursor::new(bytes)),
    })
}

fn read_body(
    request: &Request<'_>,
    time_left: impl Fn() -> Duration,
) -> Result<Vec<u8>, TransferError> {
    let mut buffer = [0; 8192];
    let mut bytes = Vec::new();
    loop {
        if time_left().is_zero() {
            return Err(TransferError::Timeout);
        }
        let len = request.read_data(&mut buffer).map_err(system_error)?;
        if len == 0 {
            return Ok(bytes);
        }
        if bytes.len() + len > MAX_BYTES {
            return Err(TransferError::TooLarge);
        }
        bytes.extend_from_slice(&buffer[..len]);
    }
}
