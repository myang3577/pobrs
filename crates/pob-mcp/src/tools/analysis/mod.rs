//! The analysis tools: node power, gem and anoint ranking, and the comparison of two builds. Each
//! calculates the build many times on a copy, and stops when the build or the session changes.

pub(super) mod anoint_ranking;
pub(super) mod compare;
pub(super) mod gem_ranking;
pub(super) mod node_power;

use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use pob_build::CancelToken;
use pob_session::{BuildSession, SessionId};

pub(crate) use anoint_ranking::{AnointRanking, AnointRankingParams};
pub(crate) use compare::{CompareParams, Comparison};
pub(crate) use gem_ranking::{GemRanking, GemRankingParams};
pub(crate) use node_power::{NodePower, NodePowerParams};

use super::{SessionRead, ToolError, ToolResult, Tools};

/// How often a running analysis checks if its build or its session changed.
const WATCH_INTERVAL: Duration = Duration::from_millis(50);

impl Tools {
    /// Runs the analysis `run` on the session `id` as a read. The cancel token of `run` cancels
    /// when the build changes or the session closes, so that the read starts again on the new
    /// build, or fails.
    pub(in crate::tools) fn analyze<T>(
        &self,
        id: &str,
        run: impl Fn(&BuildSession, &CancelToken) -> ToolResult<T>,
    ) -> ToolResult<SessionRead<T>> {
        let session_id: SessionId = id.parse()?;
        self.read(id, |session| {
            self.watched(session_id, session, |cancel| run(session, cancel))
        })
    }

    /// Runs `run` with a cancel token that cancels when the build of `session` changes or the
    /// session `id` closes.
    fn watched<T>(
        &self,
        id: SessionId,
        session: &BuildSession,
        run: impl FnOnce(&CancelToken) -> ToolResult<T>,
    ) -> ToolResult<T> {
        let revision = session.revision()?;
        let cancel = CancelToken::new();
        let watcher_cancel = cancel.clone();
        let (done, finished) = mpsc::channel::<()>();
        let result = thread::scope(|scope| {
            scope.spawn(move || {
                while finished.recv_timeout(WATCH_INTERVAL) == Err(RecvTimeoutError::Timeout) {
                    let changed = session.revision().map_or(true, |now| now != revision);
                    if changed || self.sessions.get(&id).is_none() {
                        watcher_cancel.cancel();
                        return;
                    }
                }
            });
            let result = run(&cancel);
            drop(done);
            result
        });
        if cancel.is_canceled() && self.sessions.get(&id).is_none() {
            return Err(ToolError::UnknownSession(id));
        }
        result
    }
}
