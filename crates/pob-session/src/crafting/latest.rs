//! Only the last query of a page runs.

use pob_build::CancelToken;

/// Cancels the work for the last query when a new one starts, or when the page closes.
#[derive(Debug, Default)]
pub struct LatestQuery(CancelToken);

impl LatestQuery {
    /// Cancels the running work and gives the token of the new one.
    #[must_use]
    pub fn start(&mut self) -> CancelToken {
        self.cancel();
        self.0.clone()
    }

    /// Cancels the running work.
    pub fn cancel(&mut self) {
        std::mem::take(&mut self.0).cancel();
    }
}

impl Drop for LatestQuery {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::LatestQuery;

    #[test]
    fn a_new_query_and_a_closed_page_cancel_the_old_one() {
        let mut latest = LatestQuery::default();
        let first = latest.start();
        assert!(!first.is_canceled());
        let second = latest.start();
        assert!(first.is_canceled());
        assert!(!second.is_canceled());
        drop(latest);
        assert!(second.is_canceled());
    }
}
