//! Tests for the monster libraries: their catalogs and the specters and beasts of the build.

use pob_core::Game;
use serde_json::json;

use super::*;

#[test]
fn libraries_list_monsters_and_feed_the_specter_choices() -> TestResult {
    let mut state = loaded_state()?;
    let ids = |library| -> Vec<String> {
        let catalog = state.list_monsters(Game::Poe2, library);
        catalog
            .monsters
            .into_iter()
            .map(|monster| monster.id)
            .collect()
    };
    assert_eq!(ids(MonsterLibrary::Specters), ["Boar", "Ghost"]);
    assert_eq!(ids(MonsterLibrary::Beasts), ["Boar"]);
    let beast_catalog = state.list_monsters(Game::Poe2, MonsterLibrary::Beasts);
    assert_eq!(beast_catalog.level_tables.len(), 50);
    assert_eq!(beast_catalog.es_ratio, 100.0);
    let boar = &beast_catalog.monsters[0];
    assert_eq!(boar.fire_resist, 30.0);
    assert_eq!(boar.skill_names, ["Bite", "Roar"]);
    assert_eq!(boar.specter_reservation, Some(50.0));
    assert_eq!(boar.companion_reservation, Some(40.0));
    assert!(!boar.recommended);

    let minion = choices(&state)?.minion.ok_or("no minion")?;
    assert!(minion.options.is_empty() && minion.selected.is_none());
    let ghosts = ["Ghost", "Boar", "Ghost"].map(str::to_owned).to_vec();
    state.set_monster_library(MonsterLibrary::Specters, ghosts)?;
    assert_eq!(doc(&state)?.meta.specters, ["Ghost", "Boar"]);
    let minion = choices(&state)?.minion.ok_or("no minion")?;
    assert_eq!(minion.selected.as_deref(), Some("Ghost"));
    for (library, id) in [
        (MonsterLibrary::Specters, "Wolf"),
        (MonsterLibrary::Beasts, "Ghost"),
    ] {
        assert!(
            state
                .set_monster_library(library, vec![id.to_owned()])
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn poe1_monster_catalog_includes_stats_block_movement_and_level_tables() -> TestResult {
    let mut game = game_data(Game::Poe1)?;
    game.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test",
        "skills": [
            skill("RaiseSpectre", "Raise Spectre", &json!({
                "stat_sets": [{
                    "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
                    "stat_keys": ["base_number_of_spectres_allowed", "raised_spectre_level"],
                    "constant_stats": [], "stat_map": {}, "base_flags": [],
                    "levels": [{"level": 1, "stat_interpolation": [1, 1], "values": [1.0, 28.0]}],
                }]
            })),
            skill("FlameBreath", "Flame Breath", &json!({})),
        ],
        "minions": {
            "ShieldBear": {
                "name": "Shield Bear", "life": 2.5, "energy_shield": 0.4,
                "armour": 0.75, "evasion": 0.25, "damage": 1.2, "attack_time": 1.5,
                "base_movement_speed": 33.0,
                "fire_resist": 40, "cold_resist": 20, "lightning_resist": 10, "chaos_resist": 0,
                "damage_spread": 0, "base_damage_ignores_attack_speed": false, "hostile": false,
                "skill_list": ["FlameBreath"],
                "mod_list": [
                    {"name": "BlockChance", "mod_type": "BASE", "value": 25, "flags": 0, "keyword_flags": 0, "tags": []},
                    {"name": "SpellBlockChance", "mod_type": "BASE", "value": 15, "flags": 0, "keyword_flags": 0, "tags": []},
                ],
                "monster": {"category": "Beast", "spawn_locations": ["The Forest"],
                    "recommended_spectre": true, "recommended_beast": false, "itemised_corpse": true},
            }
        },
    })))?;
    let mut state = BuildState::new();
    state.load_game_data(game);
    let catalog = state.list_monsters(Game::Poe1, MonsterLibrary::Specters);
    assert_eq!(catalog.level_tables.len(), 40);
    assert_eq!(catalog.es_ratio, 40.0);
    let bear = &catalog.monsters[0];
    assert_eq!(bear.skill_names, ["Flame Breath"]);
    assert_eq!(bear.base_movement_speed, Some(33.0));
    assert_eq!((bear.block_chance, bear.spell_block_chance), (25.0, 15.0));
    assert_eq!(
        (bear.life, bear.energy_shield, bear.armor, bear.evasion),
        (2.5, Some(0.4), Some(0.75), Some(0.25))
    );
    assert!(bear.itemized_corpse);
    Ok(())
}
