//! The tools that calculate and apply build edits.

use pob_build::PreviewStatDelta;
use pob_session::edit::build_edits::BuildEdit;
use pob_session::{BuildRevision, SessionError};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::build::StatValue;
use super::{NumberFormat, SessionRead, ToolError, ToolResult, Tools, agent_changed, session_read};

/// The arguments of `evaluate_edits`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct EvaluateEditsParams {
    /// ID of the session, for example `w1`.
    pub(crate) session: String,
    /// The edits, in order.
    pub(crate) edits: Vec<BuildEdit>,
}

/// The arguments of `apply_edits`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ApplyEditsParams {
    /// ID of the session, for example `w1`.
    pub(crate) session: String,
    /// The edits, in order.
    pub(crate) edits: Vec<BuildEdit>,
    /// The version of the build that the edits are for: the `generation` and `revision` of the
    /// last read.
    pub(crate) expected: ExpectedVersion,
    /// A short description of the edits, which pobrs shows to the user.
    pub(crate) label: String,
}

/// A version of a build.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
pub(crate) struct ExpectedVersion {
    /// Count of build replacements of the session.
    pub(crate) generation: u64,
    /// Count of changes of the build.
    pub(crate) revision: u64,
}

impl From<ExpectedVersion> for BuildRevision {
    fn from(version: ExpectedVersion) -> Self {
        Self {
            generation: version.generation,
            revision: version.revision,
        }
    }
}

/// The stat changes of edits.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct StatChanges {
    /// The sidebar stats that the edits change.
    pub(crate) changes: Vec<StatChange>,
    /// The separators of the numbers in the text of the answer.
    pub(crate) number_format: NumberFormat,
}

/// The change of a stat.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct StatChange {
    /// Name of the stat, for example `Life` or `TotalDPS`.
    pub(crate) stat: String,
    /// Value before the edits.
    pub(crate) before: StatValue,
    /// Value after the edits.
    pub(crate) after: StatValue,
    /// `after` minus `before`.
    pub(crate) change: StatValue,
    /// The change as the sidebar of pobrs shows it, for example `+33 Life (+0.8%)`.
    pub(crate) line: String,
    /// Whether the change is an improvement.
    pub(crate) improved: bool,
}

impl From<PreviewStatDelta> for StatChange {
    fn from(delta: PreviewStatDelta) -> Self {
        Self {
            stat: delta.stat,
            before: delta.before.into(),
            after: delta.after.into(),
            change: delta.delta.into(),
            line: delta.line,
            improved: delta.improved,
        }
    }
}

impl Tools {
    /// The stat changes of `edits` on a copy of the build of the session `id`. The session does
    /// not change. The answer has the version of the build that the copy came from.
    pub(crate) fn evaluate_edits(
        &self,
        id: &str,
        edits: &[BuildEdit],
    ) -> ToolResult<SessionRead<StatChanges>> {
        let (id, session) = self.session(id)?;
        let evaluated = session.evaluate_edits(edits)?;
        Ok(session_read(
            id,
            evaluated.revision,
            self.stat_changes(evaluated.changes),
        ))
    }

    /// Applies `edits` to the build of the session `id` as one undo step, if the build is at the
    /// version `expected`. The answer has the new version of the build.
    pub(crate) fn apply_edits(
        &self,
        params: &ApplyEditsParams,
    ) -> ToolResult<SessionRead<StatChanges>> {
        let (id, session) = self.session(&params.session)?;
        let applied = session
            .apply_edits(&params.edits, params.expected.into())
            .map_err(|error| match error {
                SessionError::BuildChanged { current, .. } => ToolError::Conflict(id, current),
                error => error.into(),
            })?;
        agent_changed(&session, &params.label, applied.changes.clone());
        Ok(session_read(
            id,
            applied.revision,
            self.stat_changes(applied.changes),
        ))
    }

    fn stat_changes(&self, changes: Vec<PreviewStatDelta>) -> StatChanges {
        StatChanges {
            changes: changes.into_iter().map(StatChange::from).collect(),
            number_format: self.number_format.clone(),
        }
    }
}
