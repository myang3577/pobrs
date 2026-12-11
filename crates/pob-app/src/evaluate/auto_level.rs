//! Character level that the allocated passive points need.

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::PassiveTreeData;

use super::allocation::{allocation_counts, point_stat};
use super::{UnifiedCalcOutput, active_spec, evaluate_build_with_config};
use crate::{AppError, GameBundle};

const MAX_LEVEL: u32 = 100;

/// Level and quest points at the start of an act.
struct Act {
    level: u32,
    quest_points: u32,
}

const fn act(level: u32, quest_points: u32) -> Act {
    Act {
        level,
        quest_points,
    }
}

/// `PoE` 1 acts (`acts` of upstream `Build.lua`).
const POE1_ACTS: [Act; 11] = [
    act(1, 0),
    act(12, 2),
    act(22, 4),
    act(32, 6),
    act(40, 7),
    act(44, 9),
    act(50, 12),
    act(54, 15),
    act(60, 18),
    act(64, 20),
    act(67, 23),
];

/// `PoE` 2 acts, which upstream `Build.lua` adds up from `Data/QuestRewards.lua`.
const POE2_ACTS: [Act; 7] = [
    act(1, 0),
    act(12, 4),
    act(28, 8),
    act(44, 12),
    act(51, 16),
    act(64, 22),
    act(62, 24),
];

/// Extra points that the player has at the act with this position. `PoE` 1 gives the bandit
/// point after act 2.
const fn extra_at(game: Game, position: usize, extra: u32) -> u32 {
    match game {
        Game::Poe1 if position < 2 => 0,
        Game::Poe1 | Game::Poe2 => extra,
    }
}

/// Level that `points` passive points need with `extra` points from other sources.
fn level_for(game: Game, points: u32, extra: u32) -> u32 {
    let acts: &[Act] = match game {
        Game::Poe1 => &POE1_ACTS,
        Game::Poe2 => &POE2_ACTS,
    };
    let mut level = 1;
    for (position, act) in acts.iter().enumerate() {
        let free = act.quest_points + extra_at(game, position, extra);
        level = (points + 1)
            .saturating_sub(free)
            .clamp(act.level, MAX_LEVEL);
        if acts
            .get(position + 1)
            .is_none_or(|next| level <= next.level)
        {
            break;
        }
    }
    level
}

/// Level of `doc` when it follows the allocated points, or `None` when the user sets it.
/// `output` is the calculation of `doc`.
fn auto_level(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    output: &UnifiedCalcOutput,
) -> Option<u32> {
    doc.meta.character_level_auto_mode.then(|| {
        let counts = allocation_counts(doc, Some(tree), Some(output));
        let points = u32::try_from(counts.budget_points).unwrap_or(u32::MAX - 1);
        level_for(doc.game, points, point_stat(Some(output), "ExtraPoints"))
    })
}

/// Calculates `doc`. When its level follows the allocated points, this sets the level first
/// (`Build:EstimatePlayerProgress`).
///
/// # Errors
///
/// Returns an error if the calculation fails.
pub(crate) fn evaluate_with_auto_level(
    doc: &mut BuildDocument,
    bundle: &GameBundle,
) -> Result<UnifiedCalcOutput, AppError> {
    let output = evaluate_build_with_config(doc, bundle)?;
    let version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
    let level = auto_level(doc, bundle.tree_for_version(version)?, &output);
    match level.filter(|&level| level != doc.meta.level) {
        Some(level) => {
            doc.meta.level = level;
            evaluate_build_with_config(doc, bundle)
        }
        None => Ok(output),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poe1_level_follows_the_points_of_each_act() {
        let levels =
            |extra| [0, 5, 13, 14, 30, 60, 90, 123, 200].map(|p| level_for(Game::Poe1, p, extra));
        assert_eq!(levels(0), [1, 6, 12, 13, 27, 50, 68, 100, 100]);
        // The bandit point counts after act 2.
        assert_eq!(levels(1), [1, 6, 12, 13, 26, 50, 67, 100, 100]);
    }

    #[test]
    fn poe2_level_follows_the_points_of_each_act() {
        let levels = [0, 5, 16, 40, 100, 130].map(|p| level_for(Game::Poe2, p, 0));
        assert_eq!(levels, [1, 6, 13, 33, 77, 100]);
    }
}
