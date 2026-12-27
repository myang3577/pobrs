//! HTTPS requests to build sites, to the trade site, and to poe.ninja: the system proxy, the TLS
//! roots of the platform, and limits.

use std::io::Read;
use std::time::Duration;
#[cfg(windows)]
use std::time::Instant;

use super::TransferError;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::{Agent, Proxy};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

/// Time limit of a transfer with all its redirects.
pub(crate) const TIME_LIMIT: Duration = Duration::from_secs(20);
/// Size limit of an answer. The largest one, a price list of poe.ninja, has more than 5 MB.
pub(super) const MAX_BYTES: usize = 32 * 1024 * 1024;
/// Says which app sends the request, and nothing about the user or the computer.
const USER_AGENT: &str = concat!(
    "pobrs/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/myang3577/pobrs)"
);
/// Content type of a POST. Upstream curl sends the build code as form data.
const FORM_CONTENT_TYPE: &str = "application/x-www-form-urlencoded";
/// Content type of a POST of JSON, such as a trade search.
const JSON_CONTENT_TYPE: &str = "application/json";
/// The header with the version that the app has.
const ETAG_CONDITION: &str = "If-None-Match";

/// One HTTPS request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Request<'a> {
    /// Gets the text at the address.
    Get(&'a str),
    /// Gets the text at `url` if the site has another version than `etag`. The answer has the
    /// status 304 and no text if the version is current.
    GetIfChanged {
        /// The address.
        url: &'a str,
        /// The `ETag` header of the last answer.
        etag: &'a str,
    },
    /// Posts `body` to `url` as form data.
    Post {
        /// The address.
        url: &'a str,
        /// The data.
        body: &'a str,
    },
    /// Posts the JSON `body` to `url`.
    PostJson {
        /// The address.
        url: &'a str,
        /// The JSON text.
        body: &'a str,
    },
}

impl Request<'_> {
    /// The address of the request.
    pub(super) const fn url(&self) -> &str {
        match self {
            Self::Get(url)
            | Self::GetIfChanged { url, .. }
            | Self::Post { url, .. }
            | Self::PostJson { url, .. } => url,
        }
    }
}

/// Answer of a site to one request.
pub(crate) struct Answer {
    pub(crate) status: u16,
    /// Names and values of the headers.
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Box<dyn Read + Send>,
}

/// Sends one HTTPS request. It does not follow a redirect.
pub(crate) fn https_request(
    request: Request<'_>,
    time_limit: Duration,
) -> Result<Answer, TransferError> {
    let url = request.url();
    let proxy = Proxy::try_from_env();
    #[cfg(windows)]
    if proxy.is_none() {
        return windows::https_request(request, Instant::now() + time_limit);
    }
    #[cfg(target_os = "macos")]
    let proxy = proxy.or_else(|| macos::system_proxy(url));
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
            .proxy(proxy)
            .build(),
    );
    let response = match request {
        Request::Get(_) => agent.get(url).call(),
        Request::GetIfChanged { etag, .. } => agent.get(url).header(ETAG_CONDITION, etag).call(),
        Request::Post { body, .. } => agent.post(url).content_type(FORM_CONTENT_TYPE).send(body),
        Request::PostJson { body, .. } => {
            agent.post(url).content_type(JSON_CONTENT_TYPE).send(body)
        }
    }
    .map_err(request_error)?;
    let headers = response
        .headers()
        .iter()
        .filter_map(|(name, value)| {
            Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned()))
        })
        .collect();
    Ok(Answer {
        status: response.status().as_u16(),
        headers,
        body: Box::new(response.into_body().into_reader()),
    })
}

fn request_error(error: ureq::Error) -> TransferError {
    match error {
        ureq::Error::Timeout(_) => TransferError::Timeout,
        error => TransferError::Request(error),
    }
}

/// The ureq body reader wraps its errors, a timeout too, in `io::Error`.
fn read_error(error: std::io::Error) -> TransferError {
    match ureq::Error::from(error) {
        ureq::Error::Timeout(_) => TransferError::Timeout,
        ureq::Error::Io(error) => TransferError::Read(error),
        error => TransferError::Request(error),
    }
}

#[cfg(windows)]
fn system_error(error: impl std::error::Error + Send + Sync + 'static) -> TransferError {
    TransferError::SystemRequest(Box::new(error))
}

/// Reads the text of an answer.
pub(crate) fn read_text(body: impl Read) -> Result<String, TransferError> {
    let mut bytes = Vec::new();
    body.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(read_error)?;
    if bytes.len() > MAX_BYTES {
        return Err(TransferError::TooLarge);
    }
    if bytes.is_empty() {
        return Err(TransferError::Empty);
    }
    String::from_utf8(bytes).map_err(|_| TransferError::Encoding)
}

#[cfg(test)]
mod tests {
    use std::io;

    use ureq::Timeout;

    use super::*;

    #[test]
    fn the_user_agent_names_only_the_app() {
        assert_eq!(
            USER_AGENT,
            format!(
                "pobrs/{} (+https://github.com/myang3577/pobrs)",
                env!("CARGO_PKG_VERSION")
            )
        );
    }

    #[test]
    fn a_read_that_times_out_is_a_timeout() {
        struct Slow;
        impl Read for Slow {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(ureq::Error::Timeout(Timeout::Global).into_io())
            }
        }
        assert!(matches!(read_text(Slow), Err(TransferError::Timeout)));
    }

    #[test]
    fn a_read_that_fails_is_a_read_error() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::new(io::ErrorKind::ConnectionReset, "reset"))
            }
        }
        assert!(matches!(read_text(Broken), Err(TransferError::Read(_))));
    }
}
