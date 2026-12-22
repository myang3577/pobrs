//! The tools that list, open, and close sessions.

use pob_build::{BuildInputKind, OldVersion};
use pob_session::{BuildSession, SessionEntry, SessionId, SessionKind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{GameName, ToolError, ToolResult, Tools};

/// The open sessions.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct SessionList {
    /// The open sessions in the order in which they opened.
    pub(crate) sessions: Vec<SessionInfo>,
}

/// An open session and its build.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct SessionInfo {
    /// ID of the session: `w1`, `w2`, ... for a window, `s1`, `s2`, ... for a session without a
    /// window.
    pub(crate) session: String,
    /// Whether the session shows in a window of pobrs.
    pub(crate) has_window: bool,
    /// Whether the window of the session is the last active window of pobrs.
    pub(crate) focused: bool,
    /// Game of the build.
    pub(crate) game: GameName,
    /// Saved build name of the build. `null` when the build is not saved.
    pub(crate) build_name: Option<String>,
    /// Class of the build.
    pub(crate) class: Option<String>,
    /// Ascendancy of the build.
    pub(crate) ascendancy: Option<String>,
    /// Character level of the build.
    pub(crate) level: Option<u32>,
    /// Whether the build has changes that are not saved.
    pub(crate) unsaved_changes: bool,
    /// Count of build replacements of the session.
    pub(crate) generation: u64,
    /// Count of changes of the build.
    pub(crate) revision: u64,
}

impl From<SessionEntry> for SessionInfo {
    fn from(entry: SessionEntry) -> Self {
        Self {
            session: entry.id.to_string(),
            has_window: entry.kind == SessionKind::Window,
            focused: entry.focused,
            game: entry.game.into(),
            build_name: entry.build_name,
            class: entry.class_name,
            ascendancy: entry.ascendancy,
            level: entry.level,
            unsaved_changes: entry.is_dirty,
            generation: entry.revision.generation,
            revision: entry.revision.revision,
        }
    }
}

/// The arguments of `open_session`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct OpenSessionParams {
    /// The build of the new session.
    pub(crate) from: BuildSource,
}

/// The build of a new session.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum BuildSource {
    /// A Path of Building share code. Links to build sites are not supported.
    Code(String),
    /// Path of Building build XML.
    Xml(String),
    /// Path of a saved build in the build library of pobrs, without `.xml`, for example
    /// `Folder/My Build`.
    SavedBuild(String),
    /// A new, empty build of a game.
    New(GameName),
}

/// A closed session.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct ClosedSession {
    /// ID of the closed session.
    pub(crate) session: String,
}

impl Tools {
    /// Lists the open sessions.
    pub(crate) fn list_sessions(&self) -> SessionList {
        SessionList {
            sessions: self
                .sessions
                .list()
                .into_iter()
                .map(SessionInfo::from)
                .collect(),
        }
    }

    /// Opens a session without a window with the build `from`.
    pub(crate) fn open_session(&self, from: &BuildSource) -> ToolResult<SessionInfo> {
        let game = match from {
            BuildSource::New(game) => (*game).into(),
            // An import or a saved build replaces the build, and its game with it.
            _ => pob_core::Game::Poe1,
        };
        let (id, session) = self.sessions.open(SessionKind::Windowless, game);
        if let Err(error) = open_build(&session, from) {
            let _ = self.sessions.close(&id);
            return Err(error);
        }
        // The session opened with a new build, which the opened build replaced.
        if !matches!(from, BuildSource::New(_)) {
            super::agent_changed(&session, "open_session", Vec::new());
        }
        self.entry(id)
    }

    /// Closes the session `id`, which must not have a window.
    pub(crate) fn close_session(&self, id: &str) -> ToolResult<ClosedSession> {
        let (id, _) = self.session(id)?;
        if id.kind() == SessionKind::Window {
            return Err(ToolError::Invalid(format!(
                "session `{id}` belongs to an open window; only the user can close it"
            )));
        }
        let _ = self.sessions.close(&id);
        Ok(ClosedSession {
            session: id.to_string(),
        })
    }

    /// The list entry of the open session `id`.
    pub(super) fn entry(&self, id: SessionId) -> ToolResult<SessionInfo> {
        self.sessions
            .list()
            .into_iter()
            .find(|entry| entry.id == id)
            .map(SessionInfo::from)
            .ok_or(ToolError::UnknownSession(id))
    }
}

/// Makes the build `from` the active build of `session`. A build for another game version opens
/// converted to the live version, as after the convert prompt of the desktop.
fn open_build(session: &BuildSession, from: &BuildSource) -> ToolResult<()> {
    match from {
        BuildSource::Code(code) => import_input(session, code, &BuildInputKind::Code)?,
        BuildSource::Xml(xml) => import_input(session, xml, &BuildInputKind::Xml)?,
        BuildSource::SavedBuild(path) => {
            session.load_saved_build(path, OldVersion::Convert)?;
        }
        BuildSource::New(_) => {}
    }
    Ok(())
}

/// Validates that `input` is of the kind `expected` for `session`.
pub(super) fn validate_build_input(
    session: &BuildSession,
    input: &str,
    expected: &BuildInputKind,
) -> ToolResult<()> {
    let kind = session.check_build_input(input)?;
    if kind == *expected {
        return Ok(());
    }
    let message = match kind {
        BuildInputKind::Link { .. } => {
            "URLs aren't fetched automatically—pass a share code or build XML instead"
        }
        BuildInputKind::Code => "input is a share code; pass it as `code`",
        BuildInputKind::Xml => "input is build XML; pass it as `xml`",
        BuildInputKind::Planner => {
            "input is a build planner file, which only the app can import; pass a share code or \
             build XML instead"
        }
        BuildInputKind::Invalid => "input isn't a valid share code or build XML",
    };
    Err(ToolError::Invalid(message.to_owned()))
}

/// Imports `input`, which must be of the kind `expected`, as the build of `session`.
pub(super) fn import_input(
    session: &BuildSession,
    input: &str,
    expected: &BuildInputKind,
) -> ToolResult<()> {
    validate_build_input(session, input, expected)?;
    session.import_build(input)?;
    Ok(())
}
