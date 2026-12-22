//! The summary and the calculated stats of a build.

use std::collections::BTreeMap;

use pob_build::{AllocationCounts, SidebarRow};
use pob_session::BuildView;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{GameName, NumberFormat, SessionRead, ToolResult, Tools, require_calculated};

/// What the sidebar of pobrs shows about a build.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Summary {
    /// Game of the build.
    pub(crate) game: GameName,
    /// Saved build name. `null` when the build is not saved.
    pub(crate) build_name: Option<String>,
    /// Whether the build has changes that are not saved.
    pub(crate) unsaved_changes: bool,
    /// Class.
    pub(crate) class: Option<String>,
    /// Ascendancy.
    pub(crate) ascendancy: Option<String>,
    /// Character level.
    pub(crate) level: u32,
    /// Passive tree version of the active tree spec.
    pub(crate) tree_version: Option<String>,
    /// Allocated and available passive points. `null` when no game data is loaded.
    pub(crate) points: Option<Points>,
    /// Label of the main skill group.
    pub(crate) main_skill: Option<String>,
    /// Whether pobrs calculated the build. `false` when the game data is not loaded.
    pub(crate) calculated: bool,
    /// Stats of the sidebar of the player.
    pub(crate) stats: Vec<SummaryStat>,
    /// Stats of the sidebar of the minion of the main skill.
    pub(crate) minion_stats: Vec<SummaryStat>,
    /// Problems of the build, such as too many allocated points.
    pub(crate) warnings: Vec<String>,
    /// The separators of the numbers in the text of the answer.
    pub(crate) number_format: NumberFormat,
}

/// Allocated and available passive points.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Points {
    /// Allocated passive points.
    pub(crate) passive: usize,
    /// Available passive points.
    pub(crate) passive_max: u32,
    /// Allocated ascendancy points.
    pub(crate) ascendancy: usize,
    /// Available ascendancy points.
    pub(crate) ascendancy_max: u32,
}

impl Points {
    pub(crate) const fn of(counts: &AllocationCounts) -> Self {
        Self {
            passive: counts.points,
            passive_max: counts.max_points,
            ascendancy: counts.ascendancy,
            ascendancy_max: counts.max_ascendancy,
        }
    }
}

/// A stat of the sidebar.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct SummaryStat {
    /// Name of the calculated stat, as `get_stats` names it.
    pub(crate) key: String,
    /// Label in the sidebar.
    pub(crate) label: String,
    /// Value as the sidebar shows it.
    pub(crate) value: String,
    /// Text after the value.
    pub(crate) note: Option<String>,
    /// The `stat` argument of `get_breakdown` for this stat. `null` when the sidebar has no
    /// breakdown for it.
    pub(crate) breakdown: Option<String>,
}

impl From<&SidebarRow> for SummaryStat {
    fn from(row: &SidebarRow) -> Self {
        Self {
            key: row.key.clone(),
            label: row.label.clone(),
            value: row.text.clone(),
            note: row.note.clone(),
            breakdown: row.breakdown.clone(),
        }
    }
}

/// The arguments of `get_stats`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct StatsParams {
    /// ID of the session, for example `w1`.
    pub(crate) session: String,
    /// Returns only the stats whose name contains this text, ignoring case. All stats when
    /// absent.
    #[serde(default)]
    pub(crate) filter: Option<String>,
}

/// Calculated stats of a build.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Stats {
    /// Numeric stats by name.
    pub(crate) stats: BTreeMap<String, StatValue>,
    /// Text stats by name.
    pub(crate) text_stats: BTreeMap<String, String>,
}

/// The value of a numeric stat.
#[derive(Debug, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
pub(crate) enum StatValue {
    /// A finite number.
    Number(f64),
    /// `Infinity`, `-Infinity`, or `NaN`, which JSON numbers cannot hold.
    NotFinite(String),
}

impl From<f64> for StatValue {
    fn from(value: f64) -> Self {
        if value.is_finite() {
            Self::Number(value)
        } else if value.is_nan() {
            Self::NotFinite("NaN".to_owned())
        } else if value > 0.0 {
            Self::NotFinite("Infinity".to_owned())
        } else {
            Self::NotFinite("-Infinity".to_owned())
        }
    }
}

impl Tools {
    /// The summary of the build of the session `id`.
    pub(crate) fn get_summary(&self, id: &str) -> ToolResult<SessionRead<Summary>> {
        self.read_view(id, |_, view| Ok(summary(&view, self.number_format.clone())))
    }

    /// The calculated stats of the build of the session `id` whose names contain `filter`.
    pub(crate) fn get_stats(
        &self,
        id: &str,
        filter: Option<&str>,
    ) -> ToolResult<SessionRead<Stats>> {
        let filter = filter.map(str::to_lowercase);
        let matches = |name: &String| {
            filter
                .as_ref()
                .is_none_or(|filter| name.to_lowercase().contains(filter))
        };
        self.read_view(id, |_, view| {
            require_calculated(&view)?;
            Ok(Stats {
                stats: view
                    .stats
                    .into_iter()
                    .filter(|(name, _)| matches(name))
                    .map(|(name, value)| (name, value.into()))
                    .collect(),
                text_stats: view
                    .strings
                    .into_iter()
                    .filter(|(name, _)| matches(name))
                    .collect(),
            })
        })
    }
}

fn summary(view: &BuildView, number_format: NumberFormat) -> Summary {
    let stats =
        |blocks: &[Vec<SidebarRow>]| blocks.iter().flatten().map(SummaryStat::from).collect();
    let main_skill = view
        .main_socket_group
        .checked_sub(1)
        .and_then(|index| view.skills.get(usize::try_from(index).ok()?))
        .map(|group| group.display_label.clone());
    Summary {
        game: view.game.into(),
        build_name: view.session.active_build_name.clone(),
        unsaved_changes: view.session.is_dirty,
        class: view.class_name.clone(),
        ascendancy: view.ascend_class_name.clone(),
        level: view.level,
        tree_version: view.tree_version.clone(),
        points: view.allocation_counts.as_ref().map(Points::of),
        main_skill,
        calculated: view.evaluated,
        stats: stats(&view.sidebar.player),
        minion_stats: view.sidebar.minion.as_deref().map_or_else(Vec::new, stats),
        warnings: view.sidebar.warnings.clone(),
        number_format,
    }
}
