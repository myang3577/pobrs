//! Tests for gem hover tooltip data of `PoE` 1 and `PoE` 2 gems.

use pob_core::Game;
use serde_json::{Value, json};

use super::edits_tests::spell_skill;
use super::{GemCost, GemPick, GemReservation, GemStatValue};
use crate::tests::bundle;
use crate::{AppError, AppState};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn gem(name: &str, skill_id: &str, tags: &[&str], is_support: bool) -> Value {
    json!({
        "additional_granted_effect_ids": [],
        "id": format!("Gems/{name}"), "name": name, "granted_effect_id": skill_id,
        "tags": tags, "req_str": 0, "req_dex": 0, "req_int": 100,
        "natural_max_level": 20, "is_support": is_support,
    })
}

/// A spell skill with a level 20 row that needs character level 70 and has `row` fields.
fn skill(id: &str, row: &Value) -> Value {
    let mut skill = spell_skill(id, 10.0, &[], &json!([]));
    let mut level = skill["levels"][0].clone();
    level["level"] = json!(20);
    level["level_requirement"] = json!(70);
    for (key, value) in row.as_object().into_iter().flatten() {
        level[key] = value.clone();
    }
    skill["levels"] = json!([skill["levels"][0].clone(), level]);
    let set = &mut skill["stat_sets"][0];
    let mut set_row = set["levels"][0].clone();
    set_row["level"] = json!(20);
    set_row["values"] = json!([30.0, 40.0]);
    set["levels"] = json!([set["levels"][0].clone(), set_row]);
    skill["quality_stats"] =
        json!([{"stat_set_indexes": [], "stat": "base_cast_speed_+%", "per_quality": 0.5}]);
    skill
}

fn support(id: &str, row: &Value) -> Value {
    let mut support = skill(id, row);
    support["is_support"] = json!(true);
    support["skill_types"] = json!([]);
    support
}

fn state(
    game: Game,
    gems: &[Value],
    skills: &[Value],
) -> Result<AppState, Box<dyn std::error::Error>> {
    let mut data = bundle(game)?;
    data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": game, "upstream_commit": "test", "bases": [], "gems": gems, "skills": skills,
    })))?;
    let mut state = AppState::new();
    state.load_bundle(data);
    Ok(state)
}

fn poe1_state() -> Result<AppState, Box<dyn std::error::Error>> {
    let mut vaal = gem("Vaal Fireball", "VaalFireball", &["spell", "vaal"], false);
    vaal["secondary_granted_effect_id"] = json!("Fireball");
    let mut cleave = skill(
        "Cleave",
        &json!({"attack_speed_multiplier": -10.0, "base_multiplier": 1.5, "cost": {"Mana": 6.0}}),
    );
    cleave["skill_types"] = json!(["Attack"]);
    state(
        Game::Poe1,
        &[
            vaal,
            gem("Cleave", "Cleave", &["attack"], false),
            gem("Added Fire Damage Support", "AddedFire", &["support"], true),
        ],
        &[
            skill(
                "VaalFireball",
                &json!({"cost": {"Soul": 30.0}, "cooldown": 0.5}),
            ),
            skill(
                "Fireball",
                &json!({"cost": {"ManaPerMinute": 120.0},
                        "reservation": {"manaReservationPercent": 25.0}}),
            ),
            cleave,
            support("AddedFire", &json!({"mana_multiplier": 20.0})),
        ],
    )
}

#[test]
fn poe1_vaal_gem_lists_the_base_skill_first_with_requirements_and_stats() -> TestResult {
    let state = poe1_state()?;
    let tooltip = state.gem_tooltip(Game::Poe1, &GemPick::named("Vaal Fireball"), 20, 10)?;
    assert_eq!(tooltip.gem_id.as_deref(), Some("Gems/Vaal Fireball"));
    assert_eq!((tooltip.color.as_str(), tooltip.max_level), ("int", 20));
    assert_eq!(tooltip.skill_id, "VaalFireball");
    // `round((20 + 67 * 3) * 0.7) = 155` (`calcLib.getGemStatRequirement`).
    assert_eq!(
        (tooltip.requirements.level, tooltip.requirements.int),
        (70, 155)
    );
    assert_eq!((tooltip.requirements.str, tooltip.requirements.dex), (0, 0));
    let names: Vec<_> = tooltip
        .effects
        .iter()
        .map(|e| e.skill_id.as_str())
        .collect();
    assert_eq!(names, ["Fireball", "VaalFireball"]);

    let base = &tooltip.effects[0];
    assert_eq!(
        base.costs,
        [GemCost {
            resource: "ManaPerMinute".to_owned(),
            amount: 2.0,
        }]
    );
    assert_eq!(
        base.reservations,
        [GemReservation {
            resource: "Mana".to_owned(),
            amount: 25.0,
            percent: true,
        }]
    );
    assert_eq!(base.cast_time_secs, Some(1.0));
    assert_eq!(base.damage_effectiveness_percent, Some(100.0));
    assert_eq!(
        base.quality_stats,
        [GemStatValue {
            stat: "base_cast_speed_+%".to_owned(),
            value: 5.0,
        }]
    );
    let base_stats = &base.stat_sets[0].stats;
    assert!(base_stats.contains(&GemStatValue {
        stat: "spell_minimum_base_fire_damage".to_owned(),
        value: 30.0,
    }));
    assert!(base_stats.contains(&GemStatValue {
        stat: "base_cast_speed_+%".to_owned(),
        value: 5.0,
    }));
    assert_eq!(tooltip.effects[1].cooldown_secs, Some(0.5));
    Ok(())
}

#[test]
fn poe1_attack_and_support_gems_show_their_own_fields() -> TestResult {
    let state = poe1_state()?;
    let cleave = state.gem_tooltip(Game::Poe1, &GemPick::named("Cleave"), 20, 0)?;
    let effect = &cleave.effects[0];
    assert_eq!(effect.cast_time_secs, None);
    assert_eq!(effect.attack_speed_percent, Some(90.0));
    assert_eq!(effect.attack_damage_percent, Some(150.0));
    assert_eq!(effect.quality_stats, []);

    let pick = GemPick {
        name: "",
        gem_id: None,
        skill_id: Some("AddedFire"),
    };
    let support = state.gem_tooltip(Game::Poe1, &pick, 20, 0)?;
    assert!(support.is_support);
    assert_eq!(support.color, "int");
    // Support gems use the 0.5 support factor: `round(221 * 0.5) = 111`.
    assert_eq!(support.requirements.int, 111);
    let effect = &support.effects[0];
    assert_eq!(effect.cost_multiplier, Some(120.0));
    assert_eq!((effect.cast_time_secs, effect.crit_chance), (None, None));
    Ok(())
}

#[test]
fn poe2_gems_show_spirit_reservations_and_labelled_stat_sets() -> TestResult {
    let mut active = skill(
        "Herald",
        &json!({"reservation": {"spiritReservationFlat": 30.0}, "crit_chance": 5.0}),
    );
    active["stat_sets"][0]["label"] = json!("Herald");
    let mut second_set = active["stat_sets"][0].clone();
    second_set["label"] = json!("Explosion");
    active["stat_sets"] = json!([active["stat_sets"][0].clone(), second_set]);
    let state = state(
        Game::Poe2,
        &[
            gem("Herald", "Herald", &["buff"], false),
            gem("Spirit Support", "SpiritSupport", &["support"], true),
        ],
        &[
            active,
            support(
                "SpiritSupport",
                &json!({"reservation": {"spiritReservationFlat": 10.0}}),
            ),
        ],
    )?;
    let tooltip = state.gem_tooltip(Game::Poe2, &GemPick::named("Herald"), 20, 0)?;
    // `round((5 + 67 * 1.7) * 1) + 4 = 123` (`PoE` 2 `calcLib.getGemStatRequirement`).
    assert_eq!(tooltip.requirements.int, 123);
    let effect = &tooltip.effects[0];
    assert_eq!(
        effect.reservations,
        [GemReservation {
            resource: "Spirit".to_owned(),
            amount: 30.0,
            percent: false,
        }]
    );
    assert_eq!(effect.crit_chance, Some(5.0));
    let labels: Vec<_> = effect
        .stat_sets
        .iter()
        .map(|set| set.label.as_deref())
        .collect();
    assert_eq!(labels, [Some("Herald"), Some("Explosion")]);

    let support = state.gem_tooltip(Game::Poe2, &GemPick::named("Spirit Support"), 20, 0)?;
    assert_eq!(
        support.requirements.int, 0,
        "PoE 2 supports have no attribute requirement"
    );
    assert_eq!(support.effects[0].reservations[0].amount, 10.0);
    Ok(())
}

#[test]
fn item_skill_without_a_gem_and_lookup_errors() -> TestResult {
    let state = poe1_state()?;
    assert!(matches!(
        state.gem_tooltip(Game::Poe1, &GemPick::named("Unknown"), 20, 0),
        Err(AppError::NotFound(_))
    ));
    // No gem grants `Fireball` as its main skill, so the tooltip shows the skill alone.
    let pick = GemPick {
        name: "Item Fireball",
        gem_id: None,
        skill_id: Some("Fireball"),
    };
    let tooltip = state.gem_tooltip(Game::Poe1, &pick, 20, 0)?;
    assert_eq!((tooltip.gem_id, tooltip.color.as_str()), (None, "none"));
    assert_eq!(tooltip.effects.len(), 1);
    assert_eq!(tooltip.requirements.int, 0);
    assert!(matches!(
        state.gem_tooltip(Game::Poe2, &pick, 20, 0),
        Err(AppError::BundleNotLoaded(Game::Poe2))
    ));
    Ok(())
}

#[test]
fn item_skill_colliding_with_gem_name_does_not_shadow_with_gem() -> TestResult {
    let mut cry_gem = gem("Intimidating Cry", "IntimidatingCry", &["warcry"], false);
    cry_gem["req_str"] = json!(100);
    cry_gem["req_int"] = json!(0);
    let mut item_skill = skill(
        "CatsStealthTriggeredIntimidatingCry",
        &json!({"cooldown": 4.0}),
    );
    item_skill["name"] = json!("Intimidating Cry");
    let state = state(
        Game::Poe1,
        &[cry_gem],
        &[
            skill("IntimidatingCry", &json!({"cost": {"Mana": 16.0}})),
            item_skill,
        ],
    )?;
    let pick = GemPick {
        name: "Intimidating Cry",
        gem_id: None,
        skill_id: Some("CatsStealthTriggeredIntimidatingCry"),
    };
    let tooltip = state.gem_tooltip(Game::Poe1, &pick, 20, 0)?;
    assert_eq!(tooltip.gem_id, None);
    assert_eq!(tooltip.skill_id, "CatsStealthTriggeredIntimidatingCry");
    assert_eq!(tooltip.color, "none");
    assert_eq!(tooltip.requirements.str, 0);
    assert_eq!(tooltip.effects.len(), 1);
    assert_eq!(tooltip.effects[0].cooldown_secs, Some(4.0));
    assert_eq!(tooltip.effects[0].costs, []);
    Ok(())
}

#[test]
fn level_clamps_zero_and_uses_max_row_for_poe2_stat_sets_and_crit() -> TestResult {
    let mut meta = spell_skill("MetaCast", 10.0, &[], &json!([]));
    let mut row8 = meta["levels"][0].clone();
    row8["level"] = json!(8);
    row8["level_requirement"] = json!(52);
    meta["levels"] = json!([meta["levels"][0].clone(), row8]);
    let set = &mut meta["stat_sets"][0];
    set["levels"][0]["crit_chance"] = json!(5.0);
    let mut set_row8 = set["levels"][0].clone();
    set_row8["level"] = json!(8);
    set_row8["crit_chance"] = json!(9.5);
    set_row8["values"] = json!([80.0, 90.0]);
    set["levels"] = json!([set["levels"][0].clone(), set_row8]);

    let state = state(
        Game::Poe2,
        &[gem("Meta Cast", "MetaCast", &["spell"], false)],
        &[meta],
    )?;

    let zero = state.gem_tooltip(Game::Poe2, &GemPick::named("Meta Cast"), 0, 0)?;
    assert_eq!(zero.level, 1);
    assert_eq!(zero.effects[0].crit_chance, Some(5.0));
    assert!(zero.effects[0].stat_sets[0].stats.contains(&GemStatValue {
        stat: "spell_minimum_base_fire_damage".to_owned(),
        value: 10.0,
    }));

    let above = state.gem_tooltip(Game::Poe2, &GemPick::named("Meta Cast"), 20, 0)?;
    assert_eq!(above.level, 20);
    assert_eq!(above.requirements.level, 52);
    assert_eq!(above.effects[0].crit_chance, Some(9.5));
    assert!(above.effects[0].stat_sets[0].stats.contains(&GemStatValue {
        stat: "spell_minimum_base_fire_damage".to_owned(),
        value: 80.0,
    }));

    let extreme = state.gem_tooltip(Game::Poe2, &GemPick::named("Meta Cast"), 99, 0)?;
    assert_eq!(extreme.level, 40);
    assert_eq!(extreme.effects[0].crit_chance, Some(9.5));
    Ok(())
}

#[test]
fn costs_follow_upstream_resource_order_and_skip_supports() -> TestResult {
    let active = skill(
        "MultiCost",
        &json!({
            "cost": {
                "Zeta": 1.0,
                "Soul": 20.0,
                "ManaPercent": 10.0,
                "Rage": 5.0,
                "ES": 10.0,
                "Life": 12.0,
                "Mana": 15.0,
                "UnreservedManaPercent": 8.0,
                "Alpha": 2.0,
            }
        }),
    );
    let life_mana_pct = skill(
        "LifeManaPct",
        &json!({"cost": {"ManaPercent": 10.0, "Life": 20.0}}),
    );
    let rage_mana_pct = skill(
        "RageManaPct",
        &json!({"cost": {"ManaPercent": 10.0, "Rage": 5.0}}),
    );
    let sup = support("CostSupport", &json!({"cost": {"Mana": 99.0}}));
    let state = state(
        Game::Poe1,
        &[
            gem("Multi Cost", "MultiCost", &["spell"], false),
            gem("Life Mana Pct", "LifeManaPct", &["spell"], false),
            gem("Rage Mana Pct", "RageManaPct", &["spell"], false),
            gem("Cost Support", "CostSupport", &["support"], true),
        ],
        &[active, life_mana_pct, rage_mana_pct, sup],
    )?;

    let resource_names = |name: &str| -> Result<Vec<String>, AppError> {
        let tip = state.gem_tooltip(Game::Poe1, &GemPick::named(name), 20, 0)?;
        Ok(tip.effects[0]
            .costs
            .iter()
            .map(|cost| cost.resource.clone())
            .collect())
    };
    assert_eq!(
        resource_names("Multi Cost")?,
        [
            "Mana",
            "Life",
            "ES",
            "Rage",
            "ManaPercent",
            "UnreservedManaPercent",
            "Soul",
            "Alpha",
            "Zeta",
        ]
    );
    assert_eq!(resource_names("Life Mana Pct")?, ["Life", "ManaPercent"]);
    assert_eq!(resource_names("Rage Mana Pct")?, ["Rage", "ManaPercent"]);

    let sup_tip = state.gem_tooltip(Game::Poe1, &GemPick::named("Cost Support"), 20, 0)?;
    assert_eq!(sup_tip.effects[0].costs, []);
    Ok(())
}

#[test]
fn poe2_costs_follow_upstream_resource_order_including_ward() -> TestResult {
    let active = skill(
        "Poe2MultiCost",
        &json!({
            "cost": {
                "Soul": 20.0,
                "WardPerMinute": 60.0,
                "RagePerMinute": 120.0,
                "ESPercent": 15.0,
                "WardPercent": 5.0,
                "ManaPercent": 10.0,
                "Ward": 25.0,
                "Rage": 5.0,
                "Life": 12.0,
            }
        }),
    );
    let state = state(
        Game::Poe2,
        &[gem("Poe2 Multi Cost", "Poe2MultiCost", &["spell"], false)],
        &[active],
    )?;

    let tip = state.gem_tooltip(Game::Poe2, &GemPick::named("Poe2 Multi Cost"), 20, 0)?;
    let resources: Vec<_> = tip.effects[0]
        .costs
        .iter()
        .map(|cost| cost.resource.as_str())
        .collect();
    assert_eq!(
        resources,
        [
            "Life",
            "Rage",
            "Ward",
            "ManaPercent",
            "WardPercent",
            "ESPercent",
            "RagePerMinute",
            "WardPerMinute",
            "Soul",
        ]
    );
    Ok(())
}
