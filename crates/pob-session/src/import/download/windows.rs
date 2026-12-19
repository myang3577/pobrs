//! Use `WinHTTP` with automatic proxy selection for the current user.

use std::io::Cursor;
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

use ureq::http::Uri;
use winhttp::{DecompressionFlags, DisableFlags, RedirectPolicy, Request, Session, SessionConfig};

use super::{Answer, DownloadError, MAX_BYTES, USER_AGENT, system_error};

pub(super) fn https_get(url: &str, deadline: Instant) -> Result<Answer, DownloadError> {
    let url = url.parse::<Uri>().map_err(system_error)?;
    let (sender, receiver) = sync_channel(1);
    thread::Builder::new()
        .spawn(move || {
            let _ = sender.send(get(&url, || {
                deadline.saturating_duration_since(Instant::now())
            }));
        })
        .map_err(system_error)?;
    match receiver.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        Ok(result) => result,
        Err(RecvTimeoutError::Timeout) => Err(DownloadError::Timeout),
        Err(error) => Err(system_error(error)),
    }
}

fn get(url: &Uri, time_left: impl Fn() -> Duration) -> Result<Answer, DownloadError> {
    if time_left().is_zero() {
        return Err(DownloadError::Timeout);
    }
    let host = url.host().ok_or(DownloadError::RedirectSite)?;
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
    let request = conn
        .request("GET", path)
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
    request.send().map_err(system_error)?;
    if time_left().is_zero() {
        return Err(DownloadError::Timeout);
    }
    request.receive_response().map_err(system_error)?;
    let status = request.status_code().map_err(system_error)?;
    let location = request.raw_headers().ok().and_then(|headers| {
        headers
            .lines()
            .filter_map(|line| line.split_once(':'))
            .find_map(|(name, value)| {
                name.eq_ignore_ascii_case("location")
                    .then(|| value.trim().to_owned())
            })
    });
    let bytes = if status == 200 {
        read_body(&request, time_left)?
    } else {
        Vec::new()
    };
    Ok(Answer {
        status,
        location,
        body: Box::new(Cursor::new(bytes)),
    })
}

fn read_body(
    request: &Request<'_>,
    time_left: impl Fn() -> Duration,
) -> Result<Vec<u8>, DownloadError> {
    let mut buffer = [0; 8192];
    let mut bytes = Vec::new();
    loop {
        if time_left().is_zero() {
            return Err(DownloadError::Timeout);
        }
        let len = request.read_data(&mut buffer).map_err(system_error)?;
        if len == 0 {
            return Ok(bytes);
        }
        if bytes.len() + len > MAX_BYTES {
            return Err(DownloadError::TooLarge);
        }
        bytes.extend_from_slice(&buffer[..len]);
    }
}
