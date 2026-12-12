//! Links of the `pob:` and `pob2:` protocol handler that started the app or that the system sends
//! to it later. As upstream `Main.lua` does with `arg[1]`, the UI imports each one.
//!
//! The bundle registers the schemes of `plugins.deep-link.desktop` in `tauri.conf.json`. Windows
//! and Linux start the app with the link as an argument. macOS sends it as an `Opened` event.

use std::sync::{Arc, Mutex, PoisonError};

use tauri::{AppHandle, Manager};

/// Protocol links that wait for the UI.
#[derive(Debug, Clone, Default)]
pub(crate) struct OpenedLinks(Arc<Mutex<Vec<String>>>);

/// Whether a text is a link of the protocol handler.
fn is_protocol_link(text: &str) -> bool {
    text.starts_with("pob:") || text.starts_with("pob2:")
}

impl OpenedLinks {
    /// The protocol links in the command line arguments of the app.
    pub(crate) fn from_args(args: impl IntoIterator<Item = String>) -> Self {
        let links = Self::default();
        links.push(args);
        links
    }

    fn push<I>(&self, links: I)
    where
        I: IntoIterator,
        I::Item: ToString,
    {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(
                links
                    .into_iter()
                    .map(|link| link.to_string())
                    .filter(|link| is_protocol_link(link)),
            );
    }

    /// Returns the waiting links, in the order they came, and forgets them.
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Keeps the protocol links that macOS sends while the app runs.
#[cfg(target_os = "macos")]
pub(crate) fn handle_run_event(app: &AppHandle, event: &tauri::RunEvent) {
    if let tauri::RunEvent::Opened { urls } = event {
        app.state::<OpenedLinks>().push(urls);
    }
}

#[tauri::command]
pub(crate) async fn take_opened_links(app: AppHandle) -> Vec<String> {
    app.state::<OpenedLinks>().take()
}

#[cfg(test)]
mod tests {
    use super::OpenedLinks;

    #[test]
    fn the_ui_takes_each_protocol_link_once_in_order() {
        let links = OpenedLinks::from_args(
            [
                "--flag",
                "pob://pobbin/a",
                "pob2://pobbin/b",
                "https://pobb.in/c",
            ]
            .map(String::from),
        );
        assert_eq!(links.take(), ["pob://pobbin/a", "pob2://pobbin/b"]);
        assert_eq!(links.take(), Vec::<String>::new());
    }
}
