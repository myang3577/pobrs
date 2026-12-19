//! Queue of build links received from the operating system.

use std::sync::{Arc, Mutex, PoisonError};

/// Protocol links that wait for the UI.
#[derive(Debug, Clone, Default)]
pub struct OpenedLinks(Arc<Mutex<Vec<String>>>);

/// Whether a text is a link of the protocol handler.
fn is_protocol_link(text: &str) -> bool {
    text.starts_with("pob:") || text.starts_with("pob2:")
}

impl OpenedLinks {
    /// The protocol links in the command line arguments of the app.
    #[must_use]
    pub fn from_args(args: impl IntoIterator<Item = String>) -> Self {
        let links = Self::default();
        links.push(args);
        links
    }

    /// Queues new protocol links in the order received.
    pub fn push<I>(&self, links: I)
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
    #[must_use]
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

#[cfg(test)]
mod tests {
    use super::OpenedLinks;

    #[test]
    fn each_consumer_takes_protocol_link_once_in_order() {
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
