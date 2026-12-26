//! Synthetic game data fixture with active/support gems and recommended monsters for Skills tests.

use std::path::PathBuf;

use gpui::{InputEvent, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, VisualTestContext};
use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_fixtures::{DesktopFixture, complete_game_data, complete_skill, desktop_tree};
use serde_json::json;

fn gem_json(name: &str, is_support: bool, tags: &[&str]) -> serde_json::Value {
    json!({
        "additional_granted_effect_ids": [],
        "granted_effect_display_order": [],
        "listing": "listed",
        "id": format!("Gems/{name}"),
        "game_id": format!("Gems/{name}"),
        "name": name,
        "granted_effect_id": name,
        "tags": tags,
        "req_str": 0,
        "req_dex": 0,
        "req_int": 100,
        "natural_max_level": 20,
        "tag_string": "",
        "is_lineage": false,
        "is_support": is_support,
    })
}

fn skill_json(
    id: &str,
    is_support: bool,
    skill_types: &[&str],
    require_skill_types: &[&str],
    base_damage: f64,
    support_more: Option<f64>,
) -> serde_json::Value {
    let (stat_keys, stat_values, stat_map) = if let Some(more) = support_more {
        let more_mod = json!({
            "name": "Damage",
            "mod_type": "MORE",
            "value": null,
            "flags": 0,
            "keyword_flags": 0,
            "tags": [],
        });
        (
            json!(["support_more_damage"]),
            json!([more]),
            json!({"support_more_damage": {"groups": [], "mods": [more_mod]}}),
        )
    } else {
        (
            json!([
                "spell_minimum_base_fire_damage",
                "spell_maximum_base_fire_damage"
            ]),
            json!([base_damage, base_damage]),
            json!({}),
        )
    };
    complete_skill(json!({
        "id": id,
        "name": id,
        "is_support": is_support,
        "cast_time": 1.0,
        "skill_types": skill_types,
        "require_skill_types": require_skill_types,
        "exclude_skill_types": [],
        "add_skill_types": [],
        "base_mods": [],
        "quality_stats": [],
        "alt_quality_stats": [],
        "levels": [{
            "level": 1,
            "level_requirement": 1,
            "crit_chance": 0.0,
            "damage_effectiveness": 1.0,
            "cost": {},
            "reservation": {},
            "stat_interpolation": [],
            "cooldown": null,
            "stored_uses": null,
            "base_multiplier": null,
            "attack_speed_multiplier": null,
        }],
        "stat_sets": [{
            "label": null,
            "base_flags": [],
            "stat_keys": stat_keys,
            "stat_map": stat_map,
            "constant_stats": [],
            "base_effectiveness": null,
            "incremental_effectiveness": null,
            "levels": [{"level": 1, "values": stat_values, "stat_interpolation": []}],
        }],
    }))
}

fn skills_game_data(game: Game) -> Result<GameDataBundle, serde_json::Error> {
    let minions = json!({
        "Metadata/Monsters/RaisedSpectre/CarnageChieftain": {
            "name": "Carnage Chieftain",
            "life": 2.4,
            "fire_resist": 40.0,
            "cold_resist": 20.0,
            "lightning_resist": 0.0,
            "chaos_resist": 0.0,
            "damage": 1.2,
            "damage_spread": 0.2,
            "attack_time": 1.25,
            "base_damage_ignores_attack_speed": false,
            "hostile": false,
            "attack_range": 10.0,
            "skill_list": [],
            "mod_list": [],
            "monster": {
                "category": "Beast",
                "spawn_locations": ["Act 2 - The Old Fields"],
                "recommended_spectre": true,
                "recommended_beast": true,
                "itemised_corpse": false,
            }
        }
    });
    let mut wildfire = gem_json("Wildfire Support", true, &["support", "fire"]);
    if game == Game::Poe2 {
        wildfire["tier"] = json!(3);
    }
    serde_json::from_value(complete_game_data(json!({
        "timeless_index": {
            "size": 0,
            "size_notable": 0,
            "local_to_global": [],
            "nodes": [{"id": 1, "index": 0, "size": 0}],
        },
        "bases": [],
        "gems": [
            gem_json("Arc", false, &["grants_active_skill", "lightning"]),
            gem_json("Controlled Destruction Support", true, &["support", "spell"]),
            gem_json("Fireball", false, &["grants_active_skill", "fire", "area"]),
            gem_json("Spell Echo Support", true, &["support", "spell"]),
            wildfire,
        ],
        "skills": [
            skill_json("Arc", false, &["Spell", "Damage", "Hit", "Lightning"], &[], 100.0, None),
            skill_json("Controlled Destruction Support", true, &[], &["Spell"], 0.0, Some(50.0)),
            skill_json("Fireball", false, &["Spell", "Damage", "Hit", "Fire"], &[], 120.0, None),
            skill_json("Spell Echo Support", true, &[], &["Spell"], 0.0, Some(20.0)),
            skill_json("Wildfire Support", true, &[], &["Fire"], 0.0, Some(80.0)),
        ],
        "minions": minions,
        "upstream_commit": "test",
        "game": game,
    })))
}

/// Writes the Skills game data of both games.
///
/// # Errors
///
/// Returns an error if a tree or the game data fails to build or to write.
pub(crate) fn write_skills_games(
    fixture: &DesktopFixture,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    for game in [Game::Poe1, Game::Poe2] {
        fixture.write_game_data_with_tree(
            "data",
            &desktop_tree(game)?,
            &skills_game_data(game)?,
        )?;
    }
    Ok(fixture.root().join("data"))
}

pub(crate) fn click_selector(selector: &'static str, visual: &mut VisualTestContext) {
    click_selector_with(selector, MouseButton::Left, Modifiers::none(), visual);
}

/// Clicks `selector` without running the executor, so that the next frame paints before the
/// background tasks of the click finish. `simulate_mouse_*` would run them.
pub(crate) fn press_selector_now(selector: &'static str, visual: &mut VisualTestContext) {
    let _ = visual.refresh();
    let bounds = visual.debug_bounds(selector);
    assert!(
        bounds.is_some(),
        "expected debug selector `{selector}` to be painted"
    );
    let Some(bounds) = bounds else {
        return;
    };
    let position = bounds.center();
    visual.update(|window, cx| {
        let down = MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        };
        window.dispatch_event(down.to_platform_input(), cx);
        let up = MouseUpEvent {
            button: MouseButton::Left,
            position,
            modifiers: Modifiers::none(),
            click_count: 1,
        };
        window.dispatch_event(up.to_platform_input(), cx);
    });
}

pub(crate) fn click_selector_with(
    selector: &'static str,
    button: MouseButton,
    modifiers: Modifiers,
    visual: &mut VisualTestContext,
) {
    press_selector_with(selector, button, modifiers, visual);
    visual.run_until_parked();
}

fn press_selector_with(
    selector: &'static str,
    button: MouseButton,
    modifiers: Modifiers,
    visual: &mut VisualTestContext,
) {
    let _ = visual.refresh();
    let bounds = visual.debug_bounds(selector);
    assert!(
        bounds.is_some(),
        "expected debug selector `{selector}` to be painted"
    );
    if let Some(bounds) = bounds {
        let pos = bounds.center();
        visual.simulate_mouse_down(pos, button, modifiers);
        visual.simulate_mouse_up(pos, button, modifiers);
    }
}

pub(crate) const fn row_selector(index: usize) -> &'static str {
    match index {
        0 => "socket-group-row-0",
        1 => "socket-group-row-1",
        2 => "socket-group-row-2",
        _ => "socket-group-row-3",
    }
}

pub(crate) fn click_row(
    index: usize,
    button: MouseButton,
    modifiers: Modifiers,
    visual: &mut VisualTestContext,
) {
    click_selector_with(row_selector(index), button, modifiers, visual);
}
