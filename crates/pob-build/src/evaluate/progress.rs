//! Estimated player progress for the allocated passive points (upstream
//! `Build:EstimatePlayerProgress`).

use pob_core::Game;
use pob_data_gen::constants::GameConstants;

use super::allocation::POE2_QUEST_POINTS;

const MAX_LEVEL: u32 = 100;
/// `PoE` 1 shows "Endgame" from this level.
const POE1_ENDGAME_LEVEL: u32 = 90;
/// `PoE` 1 shows "Endgame" after this act.
const POE1_LAST_ACT: u32 = 10;

/// Level and quest points at the start of an act.
#[derive(Debug, Clone, Copy)]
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

/// `PoE` 2 campaign acts (upstream `Build.lua` `83-90`). The endgame follows them from the client
/// `EndgameStartLevel` with all quest points.
const POE2_CAMPAIGN_ACTS: [Act; 6] = [
    act(1, 0),
    act(16, 4),
    act(33, 8),
    act(46, 12),
    act(54, 16),
    act(61, 20),
];

/// The labyrinth that upstream suggests for a level (`labSuggest`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Labyrinth {
    /// Levels 33 to 54.
    Normal,
    /// Levels 55 to 67.
    Cruel,
    /// Levels 68 to 74.
    Merciless,
    /// Levels 75 to 89.
    Uber,
}

impl Labyrinth {
    const fn for_level(level: u32) -> Option<Self> {
        match level {
            33..=54 => Some(Self::Normal),
            55..=67 => Some(Self::Cruel),
            68..=74 => Some(Self::Merciless),
            75..=89 => Some(Self::Uber),
            _ => None,
        }
    }
}

/// The progress that the allocated passive points need: the point tooltip of upstream.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlayerProgress {
    /// Character level that the points need.
    pub required_level: u32,
    /// Act of that level. `None` is "Endgame".
    pub act: Option<u32>,
    /// Quest points until that act. `PoE` 1 only.
    pub quest_points: Option<u32>,
    /// Points from other sources (`ExtraPoints`). `PoE` 1 counts them from act 3.
    pub extra_points: u32,
    /// Labyrinth that upstream suggests for the level.
    pub labyrinth: Option<Labyrinth>,
}

/// Extra points that the player has at the act with this position. `PoE` 1 gives the bandit
/// point after act 2.
const fn extra_at(game: Game, position: usize, extra: u32) -> u32 {
    match game {
        Game::Poe1 if position < 2 => 0,
        Game::Poe1 | Game::Poe2 => extra,
    }
}

/// The acts of the game of `constants`, with the `PoE` 2 endgame.
fn acts(constants: &GameConstants) -> Vec<Act> {
    match constants {
        GameConstants::Poe1(_) => POE1_ACTS.to_vec(),
        GameConstants::Poe2(constants) => {
            let endgame = act(
                constants.game_constants.endgame_start_level,
                POE2_QUEST_POINTS,
            );
            POE2_CAMPAIGN_ACTS
                .iter()
                .copied()
                .chain([endgame])
                .collect()
        }
    }
}

/// The required level and the act position in `acts` that `points` passive points need with
/// `extra` points from other sources.
fn level_and_act(game: Game, acts: &[Act], points: u32, extra: u32) -> (u32, usize) {
    let mut level = 1;
    let mut position = 0;
    for (index, act) in acts.iter().enumerate() {
        position = index;
        let free = act.quest_points + extra_at(game, index, extra);
        level = (points + 1)
            .saturating_sub(free)
            .clamp(act.level, MAX_LEVEL);
        if acts.get(index + 1).is_none_or(|next| level <= next.level) {
            break;
        }
    }
    (level, position)
}

/// The progress that `points` passive points need with `extra` points from other sources.
/// `constants` gives the game and the start of the `PoE` 2 endgame.
pub(super) fn estimate_progress(
    constants: &GameConstants,
    points: u32,
    extra: u32,
) -> PlayerProgress {
    let game = constants.game();
    let (level, position) = level_and_act(game, &acts(constants), points, extra);
    let act_number = u32::try_from(position + 1).unwrap_or(u32::MAX);
    let (act, quest_points) = match game {
        Game::Poe1 => {
            let act =
                (level < POE1_ENDGAME_LEVEL && act_number <= POE1_LAST_ACT).then_some(act_number);
            (act, Some(POE1_ACTS[position].quest_points))
        }
        Game::Poe2 => (
            (position < POE2_CAMPAIGN_ACTS.len()).then_some(act_number),
            None,
        ),
    };
    PlayerProgress {
        required_level: level,
        act,
        quest_points,
        extra_points: extra_at(game, position, extra),
        labyrinth: Labyrinth::for_level(level),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), serde_json::Error>;

    fn level_for(constants: &GameConstants, points: u32, extra: u32) -> u32 {
        estimate_progress(constants, points, extra).required_level
    }

    #[test]
    fn poe1_level_follows_the_points_of_each_act() -> TestResult {
        let poe1 = pob_fixtures::constants(Game::Poe1)?;
        let levels =
            |extra| [0, 5, 13, 14, 30, 60, 90, 123, 200].map(|p| level_for(&poe1, p, extra));
        assert_eq!(levels(0), [1, 6, 12, 13, 27, 50, 68, 100, 100]);
        // The bandit point counts after act 2.
        assert_eq!(levels(1), [1, 6, 12, 13, 26, 50, 67, 100, 100]);
        Ok(())
    }

    #[test]
    fn poe2_level_follows_the_points_of_each_act() -> TestResult {
        let poe2 = pob_fixtures::constants(Game::Poe2)?;
        let levels = [0, 5, 16, 40, 100, 130].map(|p| level_for(&poe2, p, 0));
        assert_eq!(levels, [1, 6, 16, 33, 77, 100]);
        Ok(())
    }

    /// Upstream: "Required Level: 50, Act: 7, Questpoints: 12, Extra Skillpoints: 1,
    /// Labyrinth: Normal Lab" for 62 points with the bandit point.
    #[test]
    fn poe1_progress_has_the_act_quest_points_and_labyrinth() -> TestResult {
        let poe1 = pob_fixtures::constants(Game::Poe1)?;
        assert_eq!(
            estimate_progress(&poe1, 62, 1),
            PlayerProgress {
                required_level: 50,
                act: Some(7),
                quest_points: Some(12),
                extra_points: 1,
                labyrinth: Some(Labyrinth::Normal),
            }
        );
        // Act 1 and 2 have no bandit point; level 1 suggests no labyrinth.
        let start = estimate_progress(&poe1, 0, 1);
        assert_eq!(
            (start.act, start.extra_points, start.labyrinth),
            (Some(1), 0, None)
        );
        // From level 90 the act is "Endgame".
        let end = estimate_progress(&poe1, 113, 0);
        assert_eq!(
            (end.required_level, end.act, end.quest_points),
            (91, None, Some(23))
        );
        assert_eq!(
            estimate_progress(&poe1, 100, 0).labyrinth,
            Some(Labyrinth::Uber)
        );
        Ok(())
    }

    #[test]
    fn poe2_progress_ends_at_the_last_act_without_quest_points() -> TestResult {
        let poe2 = pob_fixtures::constants(Game::Poe2)?;
        let mid = estimate_progress(&poe2, 40, 0);
        assert_eq!(
            (mid.required_level, mid.act, mid.quest_points),
            (33, Some(3), None)
        );
        assert_eq!(mid.labyrinth, Some(Labyrinth::Normal));
        let end = estimate_progress(&poe2, 130, 2);
        assert_eq!((end.act, end.extra_points), (None, 2));
        Ok(())
    }

    /// The endgame starts at the client `EndgameStartLevel`; before it, the points need the last
    /// campaign act.
    #[test]
    fn poe2_endgame_starts_at_the_client_level() -> TestResult {
        let poe2 = pob_fixtures::constants(Game::Poe2)?;
        let progress = estimate_progress(&poe2, 90, 0);
        assert_eq!((progress.required_level, progress.act), (67, None));
        let later = pob_fixtures::constants_with(
            Game::Poe2,
            serde_json::json!({"game_constants": {"EndgameStartLevel": 75}}),
        )?;
        let at_later = estimate_progress(&later, 90, 0);
        assert_eq!((at_later.required_level, at_later.act), (71, Some(6)));
        Ok(())
    }
}
