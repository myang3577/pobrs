//! Unit tests for the kinds of the achievements.

use pob_core::Game;

use super::achievements::kind;

#[test]
fn a_challenge_has_the_name_of_its_league() {
    for (game, set, first_id, expected) in [
        (Game::Poe1, 2, "FinishNormal", "Achievements"),
        (Game::Poe1, 1, "KillExiles", "Anarchy and Onslaught"),
        (Game::Poe1, 33, "HeistPreparedForBattle", "Heist"),
        (Game::Poe1, 48, "LakeBeginnerChallenge", "Kalandra"),
        (
            Game::Poe1,
            53,
            "CrucibleRuthlessReachLevel90",
            "Crucible (Ruthless)",
        ),
        (Game::Poe1, 27, "Flashback4ReachLevel35", "Flashback"),
        (Game::Poe1, 70, "Aug2025GauntletReward", "Events"),
        (Game::Poe1, 74, "Phrecia2EventReachLevel50", "Events"),
        (Game::Poe2, 5, "060CompleteRituals", "Patch 0.6.0"),
        (Game::Poe2, 8, "Level70", "Achievements"),
    ] {
        assert_eq!(kind(game, set, first_id), expected, "{first_id}");
    }
}
