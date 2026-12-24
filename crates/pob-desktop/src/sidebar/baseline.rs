//! The pinned build with its stats, and the split of a stat: its change since the pin.

use std::collections::BTreeMap;
use std::sync::Arc;

use pob_build::{SidebarRow, SidebarView};
use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_format::localize_number;
use pob_session::BuildView;

/// The smallest change that shows, in percent or in points of a percentage.
const MIN_CHANGE: f64 = 0.05;
/// The change from which the split has no decimal place.
const LARGE_CHANGE: f64 = 100.;

/// The stats of a build when the user pinned them, or when the build opened.
pub(super) struct StatBaseline {
    pub(super) game: Game,
    /// The open build that the stats are of.
    build_id: u64,
    /// The build that has the stats, for the Compare page.
    pub(super) document: Arc<BuildDocument>,
    pub(super) stats: BTreeMap<String, f64>,
    pub(super) sidebar: SidebarView,
}

/// The change of a stat since the pin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Split {
    /// The change in percent, or in points for a stat that is a percentage.
    pub(super) text: String,
    pub(super) improved: bool,
}

impl StatBaseline {
    /// The stats of `build`. `None` before the build is calculated.
    pub(super) fn of(build: &BuildView) -> Option<Self> {
        build.evaluated.then(|| Self {
            game: build.game,
            build_id: build.session.open_build_id,
            document: Arc::clone(&build.document),
            stats: build.stats.clone(),
            sidebar: build.sidebar.clone(),
        })
    }

    /// Whether the stats are of the open build that `build` shows.
    pub(super) fn is_of(&self, build: &BuildView) -> bool {
        self.build_id == build.session.open_build_id
    }

    /// The change of the stat of `row` to its value in `stats`. `None` for no change that shows,
    /// and for a row without a numeric stat.
    pub(super) fn split(&self, row: &SidebarRow, stats: &BTreeMap<String, f64>) -> Option<Split> {
        let value = |stats: &BTreeMap<String, f64>| stats.get(&row.key).copied();
        let (before, after) = (value(&self.stats), value(stats));
        before.or(after)?;
        split(
            before.unwrap_or(0.) * row.scale,
            after.unwrap_or(0.) * row.scale,
            row.text.ends_with('%'),
            row.lower_is_better,
        )
    }

    /// Whether the build had the stat of `row` at the pin and has none of it in `stats`.
    pub(super) fn is_lost(&self, row: &SidebarRow, stats: &BTreeMap<String, f64>) -> bool {
        let is_zero = |stats: &BTreeMap<String, f64>| {
            stats
                .get(&row.key)
                .is_none_or(|value| value.abs() < f64::EPSILON)
        };
        !is_zero(&self.stats) && is_zero(stats)
    }

    /// Whether a row of the stats list differs from the pin.
    pub(super) fn has_changes(&self, build: &BuildView) -> bool {
        let rows = |sidebar: &SidebarView, predicate: &dyn Fn(&SidebarRow) -> bool| {
            sidebar
                .minion
                .iter()
                .chain([&sidebar.player])
                .flatten()
                .flatten()
                .any(predicate)
        };
        rows(&build.sidebar, &|row| {
            self.split(row, &build.stats).is_some()
        }) || rows(&self.sidebar, &|row| self.is_lost(row, &build.stats))
    }
}

fn split(before: f64, after: f64, in_points: bool, lower_is_better: bool) -> Option<Split> {
    if !before.is_finite() || !after.is_finite() {
        return None;
    }
    let difference = after - before;
    let improved = (difference > 0.) != lower_is_better;
    let size = if in_points {
        difference.abs()
    } else if before.abs() < f64::EPSILON {
        return (difference.abs() > f64::EPSILON).then(|| Split {
            text: "new".to_owned(),
            improved,
        });
    } else {
        (difference / before).abs() * 100.
    };
    if size < MIN_CHANGE {
        return None;
    }
    let decimals = usize::from(size < LARGE_CHANGE);
    let sign = if difference > 0. { '+' } else { '-' };
    let unit = if in_points { "" } else { "%" };
    Some(Split {
        text: format!(
            "{sign}{}{unit}",
            localize_number(&format!("{size:.decimals$}"))
        ),
        improved,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use pob_build::SidebarRow;

    use super::{Split, split};

    /// A row of the stat `key` without a value.
    pub(crate) fn row(key: &str) -> SidebarRow {
        SidebarRow {
            key: key.to_owned(),
            label: key.to_owned(),
            color: None,
            text: String::new(),
            note: None,
            skill_part: None,
            source: None,
            negative: false,
            breakdown: None,
            scale: 1.,
            lower_is_better: false,
        }
    }

    fn gain(text: &str) -> Split {
        Split {
            text: text.to_owned(),
            improved: true,
        }
    }

    fn loss(text: &str) -> Split {
        Split {
            text: text.to_owned(),
            improved: false,
        }
    }

    #[test]
    fn a_split_is_the_change_in_percent() {
        assert_eq!(split(200., 210.8, false, false), Some(gain("+5.4%")));
        assert_eq!(split(200., 100., false, false), Some(loss("-50.0%")));
        assert_eq!(split(10., 210., false, false), Some(gain("+2,000%")));
        assert_eq!(split(200., 200.05, false, false), None, "too small to show");
        assert_eq!(split(0., 42., false, false), Some(gain("new")));
        assert_eq!(split(0., 0., false, false), None);
        assert_eq!(split(f64::INFINITY, 10., false, false), None);
    }

    #[test]
    fn a_higher_cost_is_a_loss() {
        assert_eq!(split(100., 120., false, true), Some(loss("+20.0%")));
        assert_eq!(split(100., 80., false, true), Some(gain("-20.0%")));
    }

    #[test]
    fn a_split_of_a_percentage_is_in_points() {
        assert_eq!(split(75., 60., true, false), Some(loss("-15.0")));
        assert_eq!(split(0., 60., true, false), Some(gain("+60.0")));
        assert_eq!(split(-20., 75., true, false), Some(gain("+95.0")));
    }

    /// The change from a negative value goes in the direction of the change.
    #[test]
    fn a_negative_stat_that_rises_is_a_gain() {
        assert_eq!(split(-100., -50., false, false), Some(gain("+50.0%")));
        assert_eq!(split(-100., 20., false, false), Some(gain("+120%")));
    }
}
