//! The Streamable HTTP endpoint and the thread that serves it.

use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener as StdTcpListener};
use std::thread;

use pob_session::Sessions;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use crate::handler::PobMcp;
use crate::tools::NumberFormat;

/// The address of the endpoint: port 7627 spells "pobr" on a phone keypad.
pub const ADDRESS: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 7627);

/// The URL path of the endpoint.
pub const PATH: &str = "/mcp";

/// Serves MCP on `listener` at [`PATH`] for the sessions `sessions` until `stop` is cancelled.
///
/// The endpoint accepts only loopback `Host` headers and rejects each request that has an
/// `Origin` header, so that a web page cannot call it.
///
/// # Errors
///
/// Returns an error if the server fails.
pub async fn serve(
    listener: TcpListener,
    sessions: Sessions,
    stop: CancellationToken,
) -> io::Result<()> {
    let config = StreamableHttpServerConfig::default()
        .enforce_origin_validation()
        .with_cancellation_token(stop.child_token());
    let number_format = NumberFormat::from(pob_format::number_locale());
    let service = StreamableHttpService::new(
        move || Ok(PobMcp::new(sessions.clone(), number_format.clone())),
        LocalSessionManager::default().into(),
        config,
    );
    let router = axum::Router::new().route_service(PATH, service);
    axum::serve(listener, router)
        .with_graceful_shutdown(stop.cancelled_owned())
        .await
}

/// The endpoint that serves on its own thread. Dropping it does not stop it: call
/// [`McpEndpoint::stop`].
#[derive(Debug)]
pub struct McpEndpoint {
    address: SocketAddr,
    stop: CancellationToken,
}

impl McpEndpoint {
    /// The address that the endpoint listens on.
    #[must_use]
    pub const fn address(&self) -> SocketAddr {
        self.address
    }

    /// Stops the endpoint. It ends the open connections and accepts no new connection.
    pub fn stop(&self) {
        self.stop.cancel();
    }
}

/// Starts the endpoint at [`ADDRESS`] for `sessions` on a new thread with a single-thread
/// runtime.
///
/// # Errors
///
/// Returns an error if the port is in use or the thread or the runtime cannot start.
pub fn start(sessions: Sessions) -> io::Result<McpEndpoint> {
    start_on(StdTcpListener::bind(ADDRESS)?, sessions)
}

/// Starts the endpoint on `listener` for `sessions` on a new thread.
fn start_on(listener: StdTcpListener, sessions: Sessions) -> io::Result<McpEndpoint> {
    let address = listener.local_addr()?;
    listener.set_nonblocking(true)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()?;
    let stop = CancellationToken::new();
    let serve_stop = stop.clone();
    thread::Builder::new()
        .name("pobrs-mcp".to_owned())
        .spawn(move || {
            // The serve future reports nothing that the app can show after the start.
            let _ = runtime.block_on(async move {
                serve(TcpListener::from_std(listener)?, sessions, serve_stop).await
            });
        })?;
    Ok(McpEndpoint { address, stop })
}

#[cfg(test)]
mod tests;
