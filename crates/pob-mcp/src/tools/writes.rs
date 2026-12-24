//! The tools that undo and redo edits, import a build, and save a build.

use pob_build::{BuildInputKind, build_input_game};
use pob_session::{BuildSession, SessionKind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::sessions::{SessionInfo, validate_build_input};
use super::{SessionRead, ToolError, ToolResult, Tools, agent_changed, session_read};

/// The undo history of a build after an undo or a redo.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct History {
    /// Whether an edit can be undone.
    pub(crate) can_undo: bool,
    /// Whether an undone edit can be redone.
    pub(crate) can_redo: bool,
}

/// The arguments of `import_build`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ImportBuildParams {
    /// ID of the session, for example `w1`.
    pub(crate) session: String,
    /// The build.
    #[serde(flatten)]
    pub(crate) build: BuildText,
}

/// A build as text.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum BuildText {
    /// A Path of Building share code. Links to build sites are not supported.
    Code(String),
    /// Path of Building build XML.
    Xml(String),
}

/// The arguments of `save_build`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SaveBuildParams {
    /// ID of the session, for example `w1`.
    pub(crate) session: String,
    /// Path of the saved build in the build library, without `.xml`, for example
    /// `Folder/My Build`. `null` saves the build at its own saved path.
    pub(crate) name: Option<String>,
}

impl Tools {
    /// Undoes the last edit of the build of the session `id`.
    pub(crate) fn undo(&self, id: &str) -> ToolResult<SessionRead<History>> {
        self.step_history(id, "undo", BuildSession::undo_build)
    }

    /// Applies the last undone edit of the build of the session `id` again.
    pub(crate) fn redo(&self, id: &str) -> ToolResult<SessionRead<History>> {
        self.step_history(id, "redo", BuildSession::redo_build)
    }

    fn step_history<T>(
        &self,
        id: &str,
        label: &str,
        step: impl FnOnce(&BuildSession) -> Result<T, pob_session::SessionError>,
    ) -> ToolResult<SessionRead<History>> {
        let (id, session) = self.session(id)?;
        let before = session.evaluate_active_output().ok().flatten();
        step(&session)?;
        let changes = before
            .as_ref()
            .and_then(|before| session.stat_changes_since(before).ok())
            .unwrap_or_default();
        agent_changed(&session, label, changes);
        Ok(session_read(
            id,
            session.revision()?,
            History {
                can_undo: session.can_undo(),
                can_redo: session.can_redo(),
            },
        ))
    }

    /// Imports `build` as the build of its game and makes that game active in the session `id`.
    /// Refuses to replace an unsaved build that the window does not show.
    pub(crate) fn import_build(&self, params: &ImportBuildParams) -> ToolResult<SessionInfo> {
        let (id, session) = self.session(&params.session)?;
        let (input, expected) = match &params.build {
            BuildText::Code(code) => (code.as_str(), BuildInputKind::Code),
            BuildText::Xml(xml) => (xml.as_str(), BuildInputKind::Xml),
        };
        validate_build_input(&session, input, &expected)?;
        // The handle fails when another build becomes active after the check.
        let session = session.for_generation(session.revision()?.generation);
        let kept = session.status()?.session_status.kept_build;
        if id.kind() == SessionKind::Window
            && let Some(kept) = kept.filter(|kept| kept.has_unsaved_work)
            && build_input_game(input) == Some(kept.game)
        {
            return Err(ToolError::Invalid(format!(
                "session `{id}` has an unsaved {} build that it does not show. Ask the user to \
                 save it, or open a new session with `open_session`",
                kept.game
            )));
        }
        session.import_build(input)?;
        agent_changed(&session, "import_build", Vec::new());
        self.entry(id)
    }

    /// Saves the build of the session `id` in the build library, at `name` or at its own saved
    /// path. A save never replaces another saved build.
    pub(crate) fn save_build(&self, params: &SaveBuildParams) -> ToolResult<SessionInfo> {
        let (id, session) = self.session(&params.session)?;
        match &params.name {
            Some(name) => {
                session.save_build(name)?;
            }
            None => {
                if !session.save_active_build()? {
                    return Err(ToolError::Invalid(
                        "the build has no saved path. Give `name`".to_owned(),
                    ));
                }
            }
        }
        agent_changed(&session, "save_build", Vec::new());
        self.entry(id)
    }
}
