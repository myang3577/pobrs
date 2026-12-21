//! Tests for skill group reorder and paste edits with `main_socket_group` updates.

use std::fmt::Write as _;

use pob_core::Game;
use pob_core::build_xml::{SkillCount, SkillWeaponSets};
use serde_json::json;

use super::edits_tests::{active_gem, spell_skill};
use super::groups::main_group_after_move;
use super::{GemCorruption, GemPaste, SkillGroupPaste};
use crate::tests::edit::{doc, state_with};
use crate::tests::game_data;
use crate::{BuildError, BuildState};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A `game` build with skill groups labeled `A`, `B`, `C`, and `D`, and main socket group 2.
fn four_groups(game: Game) -> String {
    let root = match game {
        Game::Poe1 => "PathOfBuilding",
        Game::Poe2 => "PathOfBuilding2",
    };
    let mut groups = String::new();
    for label in ["A", "B", "C", "D"] {
        let _ = write!(
            groups,
            r#"<Skill label="{label}" enabled="true"><Gem nameSpec="{label} Gem" level="1" quality="0" enabled="true" count="1"/></Skill>"#
        );
    }
    format!(
        r#"<{root}><Build level="10" mainSocketGroup="2"/><Skills activeSkillSet="1"><SkillSet id="1">{groups}</SkillSet></Skills></{root}>"#
    )
}

fn labels(state: &BuildState) -> Result<Vec<String>, BuildError> {
    Ok(doc(state)?.skill_sets[0]
        .groups
        .iter()
        .map(|group| group.label.clone().unwrap_or_default())
        .collect())
}

fn main_group(state: &BuildState) -> Result<u32, BuildError> {
    Ok(doc(state)?.meta.main_socket_group)
}

/// Undoes `edits` edits and checks that the groups and main group of [`four_groups`] are back.
fn undo_to_original(state: &mut BuildState, edits: usize) -> Result<(), BuildError> {
    for _ in 0..edits {
        state.undo()?;
    }
    assert_eq!(labels(state)?, ["A", "B", "C", "D"]);
    assert_eq!(main_group(state)?, 2);
    Ok(())
}

#[test]
fn main_group_follows_the_moved_and_shifted_groups() {
    // Groups 1..=4; move group 2 (index 1) to position 4 (index 3).
    assert_eq!(main_group_after_move(2, 1, 3), 4);
    assert_eq!(main_group_after_move(3, 1, 3), 2);
    assert_eq!(main_group_after_move(4, 1, 3), 3);
    assert_eq!(main_group_after_move(1, 1, 3), 1);
    // Move group 4 (index 3) to position 1 (index 0).
    assert_eq!(main_group_after_move(4, 3, 0), 1);
    assert_eq!(main_group_after_move(1, 3, 0), 2);
    assert_eq!(main_group_after_move(3, 3, 0), 4);
    assert_eq!(main_group_after_move(0, 3, 0), 0);
}

#[test]
fn move_keeps_the_main_group_and_undoes_in_one_step() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let mut state = state_with(&four_groups(game))?;
        state.move_skill_group(1, 3)?;
        assert_eq!(labels(&state)?, ["A", "C", "D", "B"]);
        assert_eq!(main_group(&state)?, 4, "main group B moves with its group");

        state.move_skill_group(3, 0)?;
        assert_eq!(labels(&state)?, ["B", "A", "C", "D"]);
        assert_eq!(main_group(&state)?, 1);

        state.move_skill_group(2, 1)?;
        assert_eq!(labels(&state)?, ["B", "C", "A", "D"]);
        assert_eq!(
            main_group(&state)?,
            1,
            "a move past the main group keeps it"
        );

        state.undo()?;
        assert_eq!(labels(&state)?, ["B", "A", "C", "D"]);
        undo_to_original(&mut state, 2)?;
        assert!(!state.can_undo());

        state.redo()?;
        assert_eq!(labels(&state)?, ["A", "C", "D", "B"]);
        assert_eq!(main_group(&state)?, 4);
    }
    Ok(())
}

#[test]
fn move_rejects_indexes_outside_the_set_and_keeps_history() -> TestResult {
    let mut state = state_with(&four_groups(Game::Poe1))?;
    assert!(matches!(
        state.move_skill_group(4, 0),
        Err(BuildError::NotFound(_))
    ));
    assert!(matches!(
        state.move_skill_group(0, 4),
        Err(BuildError::NotFound(_))
    ));
    state.move_skill_group(2, 2)?;
    assert_eq!(labels(&state)?, ["A", "B", "C", "D"]);
    assert!(!state.can_undo(), "a move to the same index is not an edit");
    assert!(matches!(
        BuildState::new().move_skill_group(0, 0),
        Err(BuildError::NoActiveBuild)
    ));
    Ok(())
}

fn paste(gems: Vec<GemPaste>) -> SkillGroupPaste {
    SkillGroupPaste {
        label: Some("  Copied  ".to_owned()),
        slot: Some(" ".to_owned()),
        enabled: true,
        include_in_full_dps: true,
        weapon_sets: SkillWeaponSets::only(2),
        gems,
    }
}

fn gem_paste(name: &str, level: u32, enabled: bool) -> GemPaste {
    GemPaste {
        name_spec: name.to_owned(),
        gem_id: None,
        skill_id: None,
        level,
        quality: 150,
        enabled,
        count: SkillCount::from(0),
        corruption: GemCorruption::None,
    }
}

#[test]
fn paste_appends_a_resolved_group_in_one_undo_step() -> TestResult {
    let mut state = state_with(&four_groups(Game::Poe1))?;
    let mut data = game_data(Game::Poe1)?;
    data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test", "bases": [],
        "gems": [active_gem("Fireball", "Fireball")],
        "skills": [spell_skill("Fireball", 1.0, &[], &json!([]))],
    })))?;
    state.load_game_data(data);

    let mut over_count = gem_paste("Unknown Support", 0, false);
    over_count.count = SkillCount::from(5_000);
    let index =
        state.paste_skill_group(paste(vec![gem_paste("Fireball", 99, true), over_count]))?;
    assert_eq!(index, 4);
    let group = &doc(&state)?.skill_sets[0].groups[4];
    assert_eq!(group.label.as_deref(), Some("Copied"));
    assert_eq!(group.slot, None);
    assert!(group.include_in_full_dps);
    assert_eq!(group.weapon_sets, SkillWeaponSets::only(2));
    let fireball = &group.gems[0];
    assert_eq!(fireball.gem_id.as_deref(), Some("Gems/Fireball"));
    assert_eq!(fireball.skill_id.as_deref(), Some("Fireball"));
    assert_eq!((fireball.level, fireball.quality), (Some(40), Some(100)));
    assert_eq!(fireball.count, SkillCount::from(0));
    let unknown = &group.gems[1];
    assert_eq!((unknown.gem_id.clone(), unknown.level), (None, Some(1)));
    assert_eq!(unknown.count, SkillCount::from(999));
    assert!(!unknown.enabled);
    assert_eq!(main_group(&state)?, 2);

    state.undo()?;
    assert_eq!(labels(&state)?, ["A", "B", "C", "D"]);
    Ok(())
}

#[test]
fn a_pasted_gem_has_its_corruption_only_in_poe2() -> TestResult {
    for (game, expected) in [
        (Game::Poe1, [(false, 0), (false, 0), (false, 0)]),
        (Game::Poe2, [(true, 1), (true, 0), (true, -1)]),
    ] {
        let mut state = state_with(&four_groups(game))?;
        let gems = [
            GemCorruption::LevelUp,
            GemCorruption::Corrupted,
            GemCorruption::LevelDown,
        ]
        .map(|corruption| GemPaste {
            corruption,
            ..gem_paste("Arc", 1, true)
        });
        let index = state.paste_skill_group(paste(gems.to_vec()))?;
        let gems = &doc(&state)?.skill_sets[0].groups[index].gems;
        let corruption: Vec<_> = gems
            .iter()
            .map(|g| (g.corrupted, g.corrupt_level))
            .collect();
        assert_eq!(corruption, expected, "{game:?}");
    }
    Ok(())
}

#[test]
fn paste_rejects_empty_groups_and_blank_gem_names() -> TestResult {
    let mut state = state_with(&four_groups(Game::Poe2))?;
    assert!(matches!(
        state.paste_skill_group(paste(Vec::new())),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.paste_skill_group(paste(vec![gem_paste(" ", 1, true)])),
        Err(BuildError::InvalidInput(_))
    ));
    assert_eq!(labels(&state)?, ["A", "B", "C", "D"]);
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn delete_all_removes_every_group_in_one_undoable_edit() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let mut state = state_with(&four_groups(game))?;
        state.remove_all_skill_groups()?;
        assert_eq!(labels(&state)?, Vec::<String>::new());
        assert_eq!(main_group(&state)?, 2, "upstream keeps the main group");
        undo_to_original(&mut state, 1)?;
    }
    Ok(())
}

#[test]
fn pasted_parry_uses_the_default_grant_of_the_selected_weapon_set() -> TestResult {
    let xml = r#"<PathOfBuilding2><Build/><Skills>
        <Skill source="Default Attack" slot="Weapon 2">
            <Gem skillId="ParryPlayer" nameSpec="Parry" level="1"/>
        </Skill>
        <Skill source="Default Attack" slot="Weapon 1 Swap">
            <Gem skillId="ParrySwordTwoHandPlayer" nameSpec="Parry" level="1"/>
        </Skill>
        </Skills></PathOfBuilding2>"#;
    let mut state = state_with(xml)?;
    let index = state.paste_skill_group(paste(vec![gem_paste("Parry", 1, true)]))?;
    let group = &doc(&state)?.skill_sets[0].groups[index];
    assert_eq!(
        group.gems[0].skill_id.as_deref(),
        Some("ParrySwordTwoHandPlayer")
    );
    Ok(())
}

#[test]
fn poe2_paste_maps_spectre_and_companion_and_adds_monsters_to_libraries() -> TestResult {
    let mut state = state_with(&four_groups(Game::Poe2))?;
    let mut data = game_data(Game::Poe2)?;
    let mut spectre_gem = active_gem("Spectre: {0}", "SummonSpectrePlayer");
    spectre_gem["id"] = json!("Metadata/Items/Gems/SkillGemSummonSpectre");
    let mut beast_gem = active_gem("Companion: {0}", "SummonBeastPlayer");
    beast_gem["id"] = json!("Metadata/Items/Gems/SkillGemSummonBeast");
    let mut spectre_skill = spell_skill("SummonSpectrePlayer", 1.0, &[], &json!([]));
    spectre_skill["name"] = json!("Spectre: {0} ");
    let mut beast_skill = spell_skill("SummonBeastPlayer", 1.0, &[], &json!([]));
    beast_skill["name"] = json!("Companion: {0}");
    let monster = |name: &str, category: &str| {
        json!({
            "name": name, "life": 1.0, "damage": 1.0, "attack_time": 1.0,
            "fire_resist": 0.0, "cold_resist": 0.0, "lightning_resist": 0.0, "chaos_resist": 0.0,
            "damage_spread": 0.0, "base_damage_ignores_attack_speed": false, "hostile": false,
            "skill_list": [], "mod_list": [],
            "monster": {"category": category, "spawn_locations": [], "recommended_spectre": false,
                "recommended_beast": false, "itemised_corpse": false}
        })
    };
    data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test", "bases": [],
        "gems": [spectre_gem, beast_gem],
        "skills": [spectre_skill, beast_skill],
        "minions": {
            "Metadata/Monsters/VaalGuard": monster("Vaal Guard", "Humanoid"),
            "Metadata/Monsters/DiretuskBoar": monster("Diretusk Boar", "Beast"),
        }
    })))?;
    state.load_game_data(data);

    let index = state.paste_skill_group(paste(vec![
        gem_paste("Spectre: Vaal Guard", 20, true),
        gem_paste("Companion: Diretusk Boar", 18, true),
        gem_paste("Spectre: Unknown Monster", 15, true),
    ]))?;
    let doc_ref = doc(&state)?;
    assert_eq!(doc_ref.meta.specters, ["Metadata/Monsters/VaalGuard"]);
    assert_eq!(
        doc_ref.meta.beast_companions,
        ["Metadata/Monsters/DiretuskBoar"]
    );
    let gems = &doc_ref.skill_sets[0].groups[index].gems;
    assert_eq!(gems[0].name_spec, "Summon Spectre");
    assert_eq!(
        gems[0].gem_id.as_deref(),
        Some("Metadata/Items/Gems/SkillGemSummonSpectre")
    );
    assert_eq!(gems[0].skill_id.as_deref(), Some("SummonSpectrePlayer"));
    assert_eq!(
        gems[0].minion.minion.as_deref(),
        Some("Metadata/Monsters/VaalGuard")
    );
    assert_eq!(
        gems[0].calcs.minion.minion.as_deref(),
        Some("Metadata/Monsters/VaalGuard")
    );

    assert_eq!(gems[1].name_spec, "Tamed Companion");
    assert_eq!(
        gems[1].gem_id.as_deref(),
        Some("Metadata/Items/Gems/SkillGemSummonBeast")
    );
    assert_eq!(gems[1].skill_id.as_deref(), Some("SummonBeastPlayer"));
    assert_eq!(
        gems[1].minion.minion.as_deref(),
        Some("Metadata/Monsters/DiretuskBoar")
    );
    assert_eq!(
        gems[1].calcs.minion.minion.as_deref(),
        Some("Metadata/Monsters/DiretuskBoar")
    );

    // Unknown monster still maps the gem name without selecting a minion.
    assert_eq!(gems[2].name_spec, "Summon Spectre");
    assert_eq!(gems[2].minion.minion, None);

    // Pasting the same spectre again does not duplicate the library entry.
    state.paste_skill_group(paste(vec![gem_paste("Spectre: Vaal Guard", 20, true)]))?;
    assert_eq!(doc(&state)?.meta.specters, ["Metadata/Monsters/VaalGuard"]);

    // Undoing removes both pasted groups and their library additions.
    state.undo()?;
    state.undo()?;
    assert_eq!(doc(&state)?.meta.specters, Vec::<String>::new());
    assert_eq!(doc(&state)?.meta.beast_companions, Vec::<String>::new());
    Ok(())
}

#[test]
fn poe2_paste_honors_matching_skill_id_and_ignores_mismatched_skill_id() -> TestResult {
    let mut state = state_with(&four_groups(Game::Poe2))?;
    let mut data = game_data(Game::Poe2)?;
    let mut parry_a = spell_skill("ParryPlayer", 1.0, &[], &json!([]));
    parry_a["name"] = json!("Parry");
    let mut parry_b = spell_skill("ParrySwordTwoHandPlayer", 1.0, &[], &json!([]));
    parry_b["name"] = json!("Parry");
    let mut spear = spell_skill("LightningSpearPlayer", 1.0, &[], &json!([]));
    spear["name"] = json!("Lightning Spear");
    data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test", "bases": [],
        "gems": [active_gem("Lightning Spear", "LightningSpearPlayer")],
        "skills": [parry_a, parry_b, spear],
    })))?;
    state.load_game_data(data);

    let mut matching_item_skill = gem_paste("Parry", 1, true);
    matching_item_skill.skill_id = Some("ParrySwordTwoHandPlayer".to_owned());
    let mut mismatched = gem_paste("Lightning Spear", 20, true);
    mismatched.skill_id = Some("ParryPlayer".to_owned());
    let mut unknown = gem_paste("Lightning Spear", 20, true);
    unknown.skill_id = Some("DoesNotExist".to_owned());

    let index = state.paste_skill_group(paste(vec![matching_item_skill, mismatched, unknown]))?;
    let gems = &doc(&state)?.skill_sets[0].groups[index].gems;
    assert_eq!(
        (gems[0].gem_id.as_deref(), gems[0].skill_id.as_deref()),
        (None, Some("ParrySwordTwoHandPlayer"))
    );
    // Mismatched or unknown skill_id falls back to name resolution.
    assert_eq!(
        (gems[1].gem_id.as_deref(), gems[1].skill_id.as_deref()),
        (Some("Gems/Lightning Spear"), Some("LightningSpearPlayer"))
    );
    assert_eq!(
        (gems[2].gem_id.as_deref(), gems[2].skill_id.as_deref()),
        (Some("Gems/Lightning Spear"), Some("LightningSpearPlayer"))
    );
    Ok(())
}
