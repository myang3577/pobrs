//! The MCP endpoint, which serves the sessions of the windows to agents while the app runs.

use std::io;

use gpui::{App, Task, TaskExt, WindowHandle};
use pob_mcp::McpEndpoint;
use rubigo::Toasts;

use crate::app::DesktopApp;

/// Keeps `endpoint` until the app quits, then stops it. When the endpoint did not start, the app
/// runs without it, and the window of `first_window` shows why.
pub fn serve_agents(
    endpoint: io::Result<McpEndpoint>,
    first_window: Task<gpui::Result<WindowHandle<DesktopApp>>>,
    cx: &mut App,
) {
    match endpoint {
        Ok(endpoint) => {
            cx.on_app_quit(move |_| {
                endpoint.stop();
                async {}
            })
            .detach();
            first_window.detach_and_log_err(cx);
        }
        Err(error) => {
            let message = format!(
                "Agents cannot connect\npobrs cannot listen on {}: {error}. pobrs runs without \
                 its MCP endpoint until it starts again with the port free.",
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
