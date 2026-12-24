//! The tools of the endpoint, without the protocol: each tool takes its arguments and returns its
//! JSON answer or an error message for the agent.

mod analysis;
mod breakdown;
mod build;
mod edits;
mod export;
mod items;
mod number_format;
mod search;
mod sessions;
mod skills;
mod tree;
mod writes;

#[cfg(test)]
mod tests;

use pob_build::{BuildError, PreviewStatDelta};
use pob_core::Game;
use pob_session::{
    BuildRevision, BuildSession, BuildView, ChangeSource, SessionError, SessionId, SessionIdError,
    Sessions,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub(crate) use analysis::{
    AnointRanking, AnointRankingParams, CompareParams, Comparison, GemRanking, GemRankingParams,
    NodePower, NodePowerParams,
};
pub(crate) use breakdown::{Breakdown, BreakdownParams};
pub(crate) use build::{Stats, StatsParams, Summary};
pub(crate) use edits::{ApplyEditsParams, EvaluateEditsParams, StatChanges};
pub(crate) use export::ExportedBuild;
pub(crate) use items::{BuildConfig, BuildItems};
pub(crate) use number_format::NumberFormat;
pub(crate) use search::{SearchParams, SearchResults};
pub(crate) use sessions::{ClosedSession, OpenSessionParams, SessionInfo, SessionList};
pub(crate) use skills::Skills;
pub(crate) use tree::PassiveTree;
pub(crate) use writes::{History, ImportBuildParams, SaveBuildParams};

/// How many times a read starts again when the build changes while it reads.
const READ_ATTEMPTS: usize = 3;
/// The result count when the arguments do not give one.
const DEFAULT_LIMIT: usize = 20;
/// The largest result count.
const MAX_LIMIT: usize = 100;

/// The tools over the sessions of the process.
#[derive(Debug, Clone)]
pub(crate) struct Tools {
    sessions: Sessions,
    number_format: NumberFormat,
}

/// Why a tool did not answer. The message tells the agent what to change.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ToolError {
    /// The session argument is not a session ID.
    #[error(transparent)]
    SessionId(#[from] SessionIdError),
    /// No open session has the ID.
    #[error("no open session with ID `{0}`; call `list_sessions` to see open sessions")]
    UnknownSession(SessionId),
    /// The session has no active build.
    #[error("session `{0}` has no build")]
    NoBuild(SessionId),
    /// The game data of the game of the build is not loaded.
    #[error("{} game data isn't loaded, so pobrs can't calculate this build", .0.display_name())]
    NoGameData(Game),
    /// The build changed after the version that the edits expected.
    #[error(
        "conflict: session `{0}` changed after the expected version (currently generation \
         {generation}, revision {revision}). Re-read the build before retrying your edits",
        generation = .1.generation,
        revision = .1.revision
    )]
    Conflict(SessionId, BuildRevision),
    /// The build changed during each attempt of a read.
    #[error("session `{0}` changed while reading; please retry the call")]
    Changed(SessionId),
    /// The session or the build refused the request.
    #[error(transparent)]
    Session(#[from] SessionError),
    /// The arguments are not valid for the session.
    #[error("{0}")]
    Invalid(String),
}

impl ToolError {
    /// The error of a change of session `id` that expected a version of the build.
    fn of_edit(id: SessionId, error: SessionError) -> Self {
        match error {
            SessionError::BuildChanged { current, .. } => Self::Conflict(id, current),
            error => error.into(),
        }
    }
}

impl From<BuildError> for ToolError {
    fn from(error: BuildError) -> Self {
        Self::Session(error.into())
    }
}

/// The result of a tool.
pub(crate) type ToolResult<T> = Result<T, ToolError>;

/// The arguments of a tool that reads one session.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SessionParams {
    /// ID of the session, for example `w1` for the first window. `list_sessions` lists the IDs.
    pub(crate) session: String,
}

/// A game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum GameName {
    /// Path of Exile 1.
    Poe1,
    /// Path of Exile 2.
    Poe2,
}

impl From<Game> for GameName {
    fn from(game: Game) -> Self {
        match game {
            Game::Poe1 => Self::Poe1,
            Game::Poe2 => Self::Poe2,
        }
    }
}

impl From<GameName> for Game {
    fn from(game: GameName) -> Self {
        match game {
            GameName::Poe1 => Self::Poe1,
            GameName::Poe2 => Self::Poe2,
        }
    }
}

/// A set of a build: a tree spec, an item set, a skill set, or a config set.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct NamedSet {
    /// ID of the set.
    pub(crate) id: u32,
    /// Title of the set.
    pub(crate) title: String,
}

/// The answer of a read of a session: the session, the version of its build that the read saw,
/// and the data.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct SessionRead<T> {
    /// ID of the session.
    pub(crate) session: String,
    /// Count of build replacements of the session. A new, opened, or imported build increases it.
    pub(crate) generation: u64,
    /// Count of changes of the build. Each edit, undo, redo, or import increases it.
    pub(crate) revision: u64,
    /// The data that the read returns.
    #[serde(flatten)]
    pub(crate) data: T,
}

impl Tools {
    /// Creates the tools over `sessions`, whose number text uses `number_format`.
    pub(crate) const fn new(sessions: Sessions, number_format: NumberFormat) -> Self {
        Self {
            sessions,
            number_format,
        }
    }

    /// The separators of the numbers in answer text.
    pub(crate) const fn number_format(&self) -> &NumberFormat {
        &self.number_format
    }

    /// The open session with the ID text `id`.
    fn session(&self, id: &str) -> ToolResult<(SessionId, BuildSession)> {
        let id: SessionId = id.parse()?;
        let session = self
            .sessions
            .get(&id)
            .ok_or(ToolError::UnknownSession(id))?;
        Ok((id, session))
    }

    /// Runs `read` on the session `id` and returns its result with the version of the build that
    /// it read. A read starts again when the build changes while it reads, also after it failed,
    /// so the answer is of one version.
    fn read<T>(
        &self,
        id: &str,
        read: impl Fn(&BuildSession) -> ToolResult<T>,
    ) -> ToolResult<SessionRead<T>> {
        let (id, session) = self.session(id)?;
        for _ in 0..READ_ATTEMPTS {
            let before = session.revision()?;
            let data = read(&session);
            if session.revision()? == before {
                return data.map(|data| session_read(id, before, data));
            }
        }
        Err(ToolError::Changed(id))
    }

    /// Runs `read` on the session `id` and the view of its active build.
    fn read_view<T>(
        &self,
        id: &str,
        read: impl Fn(&BuildSession, BuildView) -> ToolResult<T>,
    ) -> ToolResult<SessionRead<T>> {
        let session_id: SessionId = id.parse()?;
        self.read(id, |session| {
            let view = session
                .build_view()?
                .ok_or(ToolError::NoBuild(session_id))?;
            read(session, view)
        })
    }
}

fn session_read<T>(id: SessionId, revision: BuildRevision, data: T) -> SessionRead<T> {
    SessionRead {
        session: id.to_string(),
        generation: revision.generation,
        revision: revision.revision,
        data,
    }
}

/// Tells the window of `session`, if it has one, and the agents that watch it, that an agent
/// changed its build. `label` says what the agent did and `changes` holds the sidebar stat diffs.
fn agent_changed(session: &BuildSession, label: &str, changes: Vec<PreviewStatDelta>) {
    session.notify_change(ChangeSource::Agent {
        label: label.to_owned(),
        changes,
    });
}

/// Fails when `view` was not calculated, because the game data of its game is not loaded.
fn require_calculated(view: &BuildView) -> ToolResult<()> {
    if view.evaluated {
        Ok(())
    } else {
        Err(ToolError::NoGameData(view.game))
    }
}

/// The result count of `limit`: [`DEFAULT_LIMIT`] when absent, from 1 to [`MAX_LIMIT`].
fn result_limit(limit: Option<usize>) -> usize {
    limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT)
}

/// The serde name of a unit enum variant, such as `jewel_socket`.
fn serde_name(value: &impl Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}
