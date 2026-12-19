//! Changes of the display stats between two calculations (`Build.lua` `CompareStatList`).

#[cfg(test)]
mod tests;

use pob_core::Game;
use pob_data_gen::display::{DisplayData, DisplayLine, DisplayStat};
use pob_format::localize_number;

use super::actor::Actor;
use super::sidebar::has_flags;
use crate::evaluate::{PreviewStatDelta, UnifiedCalcOutput};

/// Changes up to this size do not show.
const SMALLEST_CHANGE: f64 = 0.001;

/// The changes of the display stats from `before` to `after`, in the order of the sidebar. The
/// stats of the minion come first.
pub(crate) fn stat_deltas(
    data: &DisplayData,
    before: &UnifiedCalcOutput,
    after: &UnifiedCalcOutput,
) -> Vec<PreviewStatDelta> {
    let mut deltas = Vec::new();
    if let (Some(before), Some(after)) = (Actor::minion(before), Actor::minion(after)) {
        let comparison = Comparison {
            game: data.game,
            before,
            after,
            owner: "Minion ",
        };
        deltas.extend(comparison.deltas(&data.minion_sidebar));
    }
    let comparison = Comparison {
        game: data.game,
        before: Actor::player(before),
        after: Actor::player(after),
        owner: "",
    };
    deltas.extend(comparison.deltas(&data.sidebar));
    deltas
}

/// The outputs of one actor in two calculations.
struct Comparison<'a> {
    game: Game,
    before: Actor<'a>,
    after: Actor<'a>,
    /// Start of the label of each stat.
    owner: &'static str,
}

impl Comparison<'_> {
    fn deltas(&self, lines: &[DisplayLine]) -> impl Iterator<Item = PreviewStatDelta> {
        lines.iter().filter_map(|line| match line {
            DisplayLine::Stat(stat) | DisplayLine::Comparison(stat) => self.delta(stat),
            _ => None,
        })
    }

    fn delta(&self, stat: &DisplayStat) -> Option<PreviewStatDelta> {
        let format = stat.fmt.as_ref()?;
        if stat.child_stat.is_some() || !has_flags(stat, &self.before) {
            return None;
        }
        let before = self.value(stat, &self.before)?;
        let after = self.value(stat, &self.after)?;
        let delta = after - before;
        let shows = |value, actor: &Actor<'_>| {
            stat.cond_func
                .as_ref()
                .is_none_or(|condition| condition.holds(value, actor))
        };
        // There is no change between infinite values.
        let is_change = !delta.is_nan() && delta.abs() > SMALLEST_CHANGE;
        if !is_change || !(shows(after, &self.after) || shows(before, &self.before)) {
            return None;
        }
        let change = format.format_change(delta * stat.scale.factor(), self.game == Game::Poe1);
        let has_percent = before != 0.0 && after != 0.0 && delta.is_finite();
        let percent = if stat.comp_percent && has_percent {
            let percent = after / before * 100.0 - 100.0;
            format!(" ({}%)", localize_number(&format!("{percent:+.1}")))
        } else {
            String::new()
        };
        Some(PreviewStatDelta {
            stat: self.after.key(&stat.stat),
            before,
            after,
            delta,
            line: format!("{change} {}{}{percent}", self.owner, stat.label),
            improved: (delta > 0.0) != stat.lower_is_better,
        })
    }

    /// The value of a stat. A stat that one calculation lacks is zero there, except the hit pool,
    /// which has no value when nothing can kill the character.
    fn value(&self, stat: &DisplayStat, actor: &Actor<'_>) -> Option<f64> {
        let (before, after) = (
            self.before.number(&stat.stat),
            self.after.number(&stat.stat),
        );
        let one_sided = before.is_some() != after.is_some();
        if one_sided && matches!(stat.stat.as_str(), "TotalEHP" | "FullDPS") {
            return None;
        }
        Some(actor.number(&stat.stat).unwrap_or(0.0))
    }
}
