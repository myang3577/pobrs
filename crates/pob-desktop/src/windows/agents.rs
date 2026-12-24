//! The MCP endpoint, which serves the sessions of the windows to agents while the app runs.

use std::io;
use std::net::SocketAddr;

use gpui::{App, Global, Task, TaskExt, WindowHandle};
use pob_mcp::McpEndpoint;
use rubigo::Toasts;

use crate::app::DesktopApp;

/// Process-wide status of the MCP endpoint shown in the agent popover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpEndpointStatus {
    /// Endpoint is listening at `url`.
    Listening {
        /// Full HTTP endpoint URL, for example `http://127.0.0.1:7627/mcp`.
        url: String,
    },
    /// Endpoint failed to bind or start.
    Failed {
        /// Endpoint URL that could not be bound.
        url: String,
        /// Bind or startup error message.
        error: String,
    },
    /// Endpoint was not started in this process.
    NotStarted {
        /// Default endpoint URL.
        url: String,
    },
}

impl Global for McpEndpointStatus {}

impl Default for McpEndpointStatus {
    fn default() -> Self {
        Self::NotStarted {
            url: default_endpoint_url(),
        }
    }
}

impl McpEndpointStatus {
    /// Listening status for `address`.
    #[must_use]
    pub fn listening(address: SocketAddr) -> Self {
        Self::Listening {
            url: format!("http://{address}{}", pob_mcp::PATH),
        }
    }

    /// Failed status with bind or startup `error`.
    #[must_use]
    pub fn failed(error: impl Into<String>) -> Self {
        Self::Failed {
            url: default_endpoint_url(),
            error: error.into(),
        }
    }

    /// Full HTTP URL of the endpoint.
    #[must_use]
    pub fn url(&self) -> &str {
        match self {
            Self::Listening { url } | Self::Failed { url, .. } | Self::NotStarted { url } => url,
        }
    }

    /// Bind or startup error message when the endpoint failed to start.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        match self {
            Self::Failed { error, .. } => Some(error),
            Self::Listening { .. } | Self::NotStarted { .. } => None,
        }
    }

    /// Whether the endpoint is currently listening.
    #[must_use]
    pub const fn is_listening(&self) -> bool {
        matches!(self, Self::Listening { .. })
    }
}

/// Default MCP endpoint URL (`http://127.0.0.1:7627/mcp`).
#[must_use]
pub fn default_endpoint_url() -> String {
    format!("http://{}{}", pob_mcp::ADDRESS, pob_mcp::PATH)
}

/// Keeps `endpoint` until the app quits, then stops it. Records the endpoint status for the
/// agent popover. When the endpoint did not start, the app runs without it, and `first_window`
/// shows why.
pub fn serve_agents(
    endpoint: io::Result<McpEndpoint>,
    first_window: Task<gpui::Result<WindowHandle<DesktopApp>>>,
    cx: &mut App,
) {
    match endpoint {
        Ok(endpoint) => {
            cx.set_global(McpEndpointStatus::listening(endpoint.address()));
            cx.on_app_quit(move |_| {
                endpoint.stop();
                async {}
            })
            .detach();
            first_window.detach_and_log_err(cx);
        }
        Err(error) => {
            cx.set_global(McpEndpointStatus::failed(error.to_string()));
            let message = format!(
                "Agents can't connect\nCouldn't listen on {} ({error}). pobrs will run without \
                 its MCP endpoint until you restart with that port free.",
                pob_mcp::ADDRESS
            );
            cx.spawn(async move |cx| -> gpui::Result<()> {
                let window = first_window.await?;
                cx.update(|cx| Toasts::add(window.window_id(), message, cx));
                Ok(())
            })
            .detach_and_log_err(cx);
        }
    }
}
