//! Spectres of the build: their tables, and the modifiers that they give to their allies.

use serde_json::{Value, json};

use super::fixtures::{SUMMON_GROUP, World, ZERO_ENEMY_MITIGATION, group, modifier};
use crate::calc::fixtures::{START_NODE, assert_close};
use crate::{Node, Spec, TestResult};
use pob_poe1::calc::Poe1CalcOutput;

const RAISE: &str = "RaiseTestSpectre";

/// A build that raises the spectre `TestSpectre` with the fields `fields`, after `groups`.
fn raise(
    fields: Value,
    groups: &str,
    nodes: &[u32],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut world = World::new()?;
    world.minion("TestSpectre", json!({"limit": "ActiveSpectreLimit"}));
    let mut spectre = fields;
    spectre["limit"] = json!("ActiveSpectreLimit");
    world.minion("TestSpectre", spectre);
    world.skill(
        RAISE,
        json!({"skill_types": ["Spell", "Minion", "CreatesMinion"],
            "stat_sets": [{"base_flags": ["spell", "minion", "spectre"], "stat_map": {},
                "stat_keys": [], "constant_stats": [], "levels": []}]}),
    );
    let groups = format!("{groups}{}", group(RAISE, "", ""));
    let spec = Spec {
        groups: &groups,
        nodes,
        config: &ZERO_ENEMY_MITIGATION,
        ..Spec::default()
    };
    let shield = Node(
        2,
        "Spectre Shield",
        "notable",
        &[
            "+3 to maximum number of Spectres",
            "20% of Damage from Hits is taken from your Spectres' Life before you",
        ],
    );
    world.run_edited(&spec, &[START_NODE, shield], |doc| {
        doc.meta.spectres = vec!["TestSpectre".to_owned()];
    })
}

#[test]
fn a_spectre_uses_the_tables_of_monsters() -> TestResult {
    let out = raise(json!({}), "", &[])?;
    // The damage table has 40 and the life table 50. The spectre has twice the life.
    assert_close(out.stat("Minion.TotalDPS"), 40.6);
    assert_close(out.stat("Minion.Life"), 100.0);
    Ok(())
}

#[test]
fn a_spectre_can_have_another_life_table() -> TestResult {
    let out = raise(json!({"life_scaling": "AltLife1"}), "", &[])?;
    assert_close(out.stat("Minion.Life"), 140.0);
    Ok(())
}

#[test]
fn the_damage_fixup_trades_damage_for_attack_speed() -> TestResult {
    let out = raise(json!({"damage_fixup": 0.3}), "", &[])?;
    assert_close(out.stat("Minion.TotalDPS"), 40.6 * 0.7 * 1.3);
    Ok(())
}

#[test]
fn a_spectre_gives_its_modifiers_to_its_allies() -> TestResult {
    let gives =
        |list: &str, given: Value| modifier(list, "LIST", &json!({"mod": given}), &json!([]));
    let armour = |value: f64| modifier("Armour", "BASE", &json!(value), &json!([]));
    let damage = modifier("Damage", "INC", &json!(50), &json!([]));
    let fields = json!({"mod_list": [
        gives("AllyModifier", armour(30.0)),
        gives("PlayerModifier", armour(5.0)),
        gives("MinionModifier", damage),
    ]});
    let without = raise(json!({}), SUMMON_GROUP, &[])?;
    let out = raise(fields, SUMMON_GROUP, &[])?;
    assert_close(out.stat("Armour") - without.stat("Armour"), 35.0);
    assert_close(
        out.stat("Minion.Armour") - without.stat("Minion.Armour"),
        30.0,
    );
    assert_close(out.stat("Minion.TotalDPS"), 152.25);
    Ok(())
}

#[test]
fn the_life_of_all_spectres_takes_damage_before_the_player() -> TestResult {
    let out = raise(json!({}), "", &[2])?;
    // Three spectres with 100 life.
    assert_close(out.stat("SpectreAllyDamageMitigation"), 20.0);
    assert_close(out.stat("TotalSpectreLife"), 300.0);
    Ok(())
}

#[test]
fn a_modifier_can_apply_only_to_minions_with_a_monster_tag() -> TestResult {
    let damage = modifier(
        "Damage",
        "INC",
        &json!(50),
        &json!([{"type": "MonsterTag", "monsterTag": "beast"}]),
    );
    let fields = |tags: &[&str]| json!({"monster_tags": tags, "mod_list": [damage.clone()]});
    let beast = raise(fields(&["beast"]), "", &[])?;
    assert_close(beast.stat("Minion.TotalDPS"), 60.9);
    let other = raise(fields(&[]), "", &[])?;
    assert_close(other.stat("Minion.TotalDPS"), 40.6);
    Ok(())
}
