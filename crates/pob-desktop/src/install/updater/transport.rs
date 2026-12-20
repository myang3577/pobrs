//! HTTPS requests of the updater. Tests give the updater an in-memory transport instead.

use std::io::{self, Read};
use std::time::Duration;

use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::{Agent, Proxy};

use super::UpdateError;

/// GitHub serves release assets through redirects to its download host.
const MAX_REDIRECTS: u32 = 5;
/// A download fails when no byte arrives for this time.
const READ_TIMEOUT: Duration = Duration::from_secs(60);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Says which app sends the request, and nothing about the user or the computer.
const USER_AGENT: &str = concat!(
    "pobrs/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/myang3577/pobrs)"
);

/// The body of a successful response.
pub struct Response {
    /// The `Content-Length` of the response, when the server sends one.
    pub content_length: Option<u64>,
    /// The body. The caller reads it to the end as it arrives.
    pub body: Box<dyn Read + Send>,
}

impl std::fmt::Debug for Response {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Response")
            .field("content_length", &self.content_length)
            .finish_non_exhaustive()
    }
}

/// Gets the body at an HTTPS address.
pub trait UpdateTransport: Send + Sync {
    /// Starts a GET request of `url`. A status other than success is an error.
    ///
    /// # Errors
    ///
    /// Returns an error if the request fails or the server answers with an error status.
    fn get(&self, url: &str) -> io::Result<Response>;
}

/// The HTTPS transport of the app: the TLS roots of the platform, HTTPS for every request and
/// redirect, and the proxy of the `HTTPS_PROXY` and `ALL_PROXY` variables.
#[derive(Debug)]
pub struct UreqTransport {
    agent: Agent,
}

impl Default for UreqTransport {
    fn default() -> Self {
        let tls = TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        let config = Agent::config_builder()
            .https_only(true)
            .max_redirects(MAX_REDIRECTS)
            .max_redirects_will_error(true)
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_per_read(Some(READ_TIMEOUT))
            .user_agent(USER_AGENT)
            .tls_config(tls)
            .proxy(Proxy::try_from_env())
            .build();
        Self {
            agent: Agent::new_with_config(config),
        }
    }
}

impl UpdateTransport for UreqTransport {
    fn get(&self, url: &str) -> io::Result<Response> {
        let response = self.agent.get(url).call().map_err(ureq::Error::into_io)?;
        let content_length = response.body().content_length();
        Ok(Response {
            content_length,
            body: Box::new(response.into_body().into_reader()),
        })
    }
}

/// Reads all of a small response, such as the manifest or its signature. A body larger than
/// `limit` is an error.
pub(super) fn get_small(
    transport: &dyn UpdateTransport,
    url: &str,
    limit: u64,
) -> Result<Vec<u8>, UpdateError> {
    let network = |source| UpdateError::Network {
        url: url.to_owned(),
        source,
    };
    let response = transport.get(url).map_err(network)?;
    let mut bytes = Vec::new();
    response
        .body
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(network)?;
    if bytes.len() as u64 > limit {
        return Err(UpdateError::TooLarge(url.to_owned()));
    }
    Ok(bytes)
}
