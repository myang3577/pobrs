//! Unit tests for the kinds of the areas and the quests.

use pob_core::Game;

use super::super::is_unused;
use super::quests::{fill, step_rows};
use super::{areas, quests};

#[test]
fn an_area_has_the_kind_of_its_place_in_the_game() {
    for (game, id, kind) in [
        (Game::Poe1, "1_1_2", Some("Act 1")),
        (Game::Poe1, "2_10_town", Some("Act 10")),
        (Game::Poe1, "2_11_endgame_town", Some("Epilogue")),
        (Game::Poe1, "1_Labyrinth_C_end", Some("The Labyrinth")),
        (Game::Poe1, "EndGame_Labyrinth_C_end", Some("The Labyrinth")),
        (Game::Poe1, "1_SideArea3_1", Some("Vaal Side Areas")),
        (Game::Poe1, "MapSideArea1_1", Some("Vaal Side Areas")),
        (Game::Poe1, "MapWorldsBeach", Some("Maps")),
        (Game::Poe1, "MapEndlessLedge4", Some("Events and PvP")),
        (Game::Poe1, "MenagerieHub", Some("Other Areas")),
        (Game::Poe1, "HideoutCoves", None),
        (Game::Poe1, "Programming_Lite", None),
        (Game::Poe2, "G3_2", Some("Act 3")),
        (Game::Poe2, "G5_WorldMap", None),
        (Game::Poe2, "G_Endgame_Town", Some("Other Areas")),
        (Game::Poe2, "ExpeditionSubArea_Cavern", Some("Expedition")),
    ] {
        assert_eq!(areas::kind(game, id).as_deref(), kind, "{id}");
    }
}

#[test]
fn an_area_has_a_level_only_when_it_is_the_same_for_each_player() {
    for (game, id, level, expected) in [
        (Game::Poe1, "1_1_2", 2, true),
        (Game::Poe1, "2_11_atlas", 0, false),
        (Game::Poe1, "1_Labyrinth_C_end", 33, false),
        (Game::Poe1, "MapWorldsBeach", 68, true),
        (Game::Poe2, "G3_2", 34, true),
        (Game::Poe2, "MapAugury", 65, false),
        (Game::Poe2, "Abyss_Depths1", 79, true),
    ] {
        let kind = areas::kind(game, id).unwrap_or_default();
        assert_eq!(areas::has_level(game, id, &kind, level), expected, "{id}");
    }
}

#[test]
fn a_quest_has_the_act_of_the_campaign_or_another_kind() {
    for (game, act, quest_type, kind) in [
        (Game::Poe1, 10, "Normal", "Act 10"),
        (Game::Poe1, 12, "Normal", "Endgame"),
        (Game::Poe1, 2, "MasterQuest", "Masters and Leagues"),
        (Game::Poe1, 0, "Normal", "Other Quests"),
        (Game::Poe2, 6, "Optional", "Act 6"),
        (Game::Poe2, 10, "Normal", "Endgame"),
    ] {
        assert_eq!(quests::kind(game, act, quest_type).1, kind, "{act}");
    }
}

#[test]
fn the_steps_of_a_quest_have_each_goal_once() {
    let states = [
        ["Talk to Bestel", "Nessa needs a medicine chest."],
        ["", "You have given the chest to Nessa."],
        ["Find the chest", "Find it."],
        ["Find the chest", "Find it and take it back."],
    ];
    let rows = step_rows(states.into_iter().map(|state| state.map(str::to_owned)));
    let goals: Vec<_> = rows.iter().map(|row| row[0].as_str()).collect();
    assert_eq!(goals, ["Talk to Bestel", "Find the chest"]);
}

#[test]
fn the_values_that_the_game_fills_in_have_a_word_or_a_sign() {
    for (text, filled) in [
        (
            "Oak will reward you with {0}.",
            "Oak will reward you with a reward.",
        ),
        (
            "Pursue it in a Tier {0}+ map.",
            "Pursue it in a Tier #+ map.",
        ),
        ("Place the charges ({0}/{1}).", "Place the charges (#/#)."),
    ] {
        assert_eq!(fill(text), filled);
    }
}

#[test]
fn names_of_the_developers_are_unused() {
    for (name, unused) in [
        ("[DNT] Chatter v2", true),
        ("<<HRB19>>", true),
        ("Raven Harpy [DNT-UNUSED]", true),
        ("", true),
        ("It That Crawls", false),
    ] {
        assert_eq!(is_unused(name), unused, "{name}");
    }
}
