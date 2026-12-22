//! The comparison of the stats of two builds, as the Summary view of the Compare tab shows it
//! (`CompareTab:DrawSummary`).

use pob_build::BuildInputKind;
use pob_session::views::DeltaDirection;
use pob_session::views::compare::summary::{SummaryRow, summary_blocks};
use pob_session::{BuildSession, BuildView};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::tools::{NumberFormat, SessionRead, ToolError, ToolResult, Tools, require_calculated};

/// The arguments of `compare`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CompareParams {
    /// ID of the session, for example `w1`.
    pub(crate) session: String,
    /// The other build.
    pub(crate) with: OtherBuild,
}

/// The build that `compare` compares with the build of the session.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum OtherBuild {
    /// The build of another session, by its ID.
    Session(String),
    /// A Path of Building share code. Links to build sites are not supported.
    Code(String),
}

/// The stat differences of two builds.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Comparison {
    /// The sidebar stats that differ, in the order of the Summary view of the Compare tab.
    pub(crate) stats: Vec<ComparedStat>,
    /// The separators of the numbers in the text of the answer.
    pub(crate) number_format: NumberFormat,
}

/// A sidebar stat that differs between the two builds.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct ComparedStat {
    /// Name of the calculated stat, as `get_stats` names it.
    pub(crate) stat: String,
    /// Label in the sidebar.
    pub(crate) label: String,
    /// Value in the build of the session, as the sidebar shows it.
    pub(crate) value: String,
    /// Value in the other build, as the sidebar shows it.
    pub(crate) other_value: String,
    /// Change from the build of the session to the other build, for example `+124 (+4.2%)`.
    /// `null` for a stat that shows only a text.
    pub(crate) change: Option<String>,
    /// Whether the other build is better in the stat. `null` when the change has no direction.
    pub(crate) other_is_better: Option<bool>,
}

impl Tools {
    /// The stat differences of the build of the session of `params` and the other build.
    pub(crate) fn compare(&self, params: &CompareParams) -> ToolResult<SessionRead<Comparison>> {
        self.read_view(&params.session, |session, view| {
            require_calculated(&view)?;
            let other = match &params.with {
                OtherBuild::Session(id) => self.other_session_view(id, &view)?,
                OtherBuild::Code(code) => code_view(session, code)?,
            };
            require_calculated(&other)?;
            Ok(comparison(&view, &other, self.number_format.clone()))
        })
    }

    /// The view of the build of the session `id`, which must be of the game of `view`.
    fn other_session_view(&self, id: &str, view: &BuildView) -> ToolResult<BuildView> {
        let (id, session) = self.session(id)?;
        let other = session.build_view()?.ok_or(ToolError::NoBuild(id))?;
        if other.game != view.game {
            return Err(ToolError::Invalid(format!(
                "cannot compare a {} build with a {} build",
                other.game.display_name(),
                view.game.display_name()
            )));
        }
        Ok(other)
    }
}

/// The view of the build of the share code `code`, calculated with the game data of `session`.
fn code_view(session: &BuildSession, code: &str) -> ToolResult<BuildView> {
    match session.check_build_input(code)? {
        BuildInputKind::Code => Ok(session.compared_build_view(code)?),
        BuildInputKind::Link { .. } => Err(ToolError::Invalid(
            "`code` is a URL, and pobrs doesn't fetch links—pass a share code instead".to_owned(),
        )),
        BuildInputKind::Xml | BuildInputKind::Planner | BuildInputKind::Invalid => Err(
            ToolError::Invalid("`code` is not a valid share code".to_owned()),
        ),
    }
}

fn comparison(view: &BuildView, other: &BuildView, number_format: NumberFormat) -> Comparison {
    Comparison {
        stats: summary_blocks(view, other)
            .into_iter()
            .flatten()
            .filter(|row| row.change.is_some() || row.primary_text != row.compared_text)
            .map(compared_stat)
            .collect(),
        number_format,
    }
}

fn compared_stat(row: SummaryRow) -> ComparedStat {
    let (change, other_is_better) = row.change.map_or((None, None), |change| {
        let better = match change.direction {
            DeltaDirection::Positive => Some(true),
            DeltaDirection::Negative => Some(false),
            DeltaDirection::Neutral => None,
        };
        (Some(change.text), better)
    });
    ComparedStat {
        stat: row.key,
        label: row.label,
        value: row.primary_text,
        other_value: row.compared_text,
        change,
        other_is_better,
    }
}
