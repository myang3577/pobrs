//! Curses applied to the enemy: effect, same-curse slotting, and the curse limit.

use serde_json::json;

use super::buffs::{SkillSpec, add_skill, eval_groups};
use crate::TestResult;

const SPELL: &str = r#"<Skill enabled="true" mainActiveSkill="1" slot="">
    <Gem nameSpec="PlainSpell" skillId="PlainSpell" level="1" quality="0" enabled="true" count="1"/>
</Skill>"#;

fn hex_group(id: &str, slot: &str) -> String {
    format!(
        r#"<Skill enabled="true" slot="{slot}"><Gem nameSpec="{id}" skillId="{id}" level="1" quality="0" enabled="true" count="1"/></Skill>"#
    )
}

fn bundle_with_hexes(
    ids: &[(&str, f64)],
) -> Result<pob_data_gen::game_data::GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = crate::data()?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell(
            "PlainSpell",
            "spell_minimum_base_fire_damage",
            [100.0, 100.0],
            "FireMin",
        ),
    )?;
    for (id, value) in ids {
        add_skill(
            &mut bundle,
            &SkillSpec {
                id,
                is_support: false,
                types: &["Hex", "AppliesCurse"],
                req: &[],
                add: &[],
                excl: &[],
                stat_key: "hex_damage_taken",
                vals: [*value, *value],
                mod_name: "FireDamageTaken",
                mod_type: "INC",
                mod_val: serde_json::Value::Null,
                kw_flags: 0,
                tags: json!([{"type": "GlobalEffect", "effectType": "Curse"}]),
            },
        )?;
    }
    Ok(bundle)
}

#[test]
fn curse_raises_damage_taken_by_the_enemy() -> TestResult {
    let bundle = bundle_with_hexes(&[("HexA", 25.0)])?;
    let dps = |groups: &str| -> Result<f64, Box<dyn std::error::Error>> {
        Ok(eval_groups(&format!("{SPELL}{groups}"), &bundle, true)?.stat("TotalDPS"))
    };
    let ratio = dps(&hex_group("HexA", ""))? / dps("")?;
    assert!((ratio - 1.25).abs() < 1e-6, "ratio {ratio}");
    Ok(())
}

#[test]
fn the_same_curse_from_two_groups_applies_once() -> TestResult {
    let bundle = bundle_with_hexes(&[("HexA", 25.0)])?;
    let groups = format!(
        "{SPELL}{}{}",
        hex_group("HexA", ""),
        hex_group("HexA", "Helmet")
    );
    let twice = eval_groups(&groups, &bundle, true)?.stat("TotalDPS");
    let once =
        eval_groups(&format!("{SPELL}{}", hex_group("HexA", "")), &bundle, true)?.stat("TotalDPS");
    assert!((twice - once).abs() < 1e-9);
    Ok(())
}

#[test]
fn only_the_curse_limit_of_different_curses_apply() -> TestResult {
    let bundle = bundle_with_hexes(&[("HexA", 25.0), ("HexB", 25.0)])?;
    let base = eval_groups(SPELL, &bundle, true)?.stat("TotalDPS");
    let both = format!("{SPELL}{}{}", hex_group("HexA", ""), hex_group("HexB", ""));
    let out = eval_groups(&both, &bundle, true)?;
    // One curse by default: the second hex does not stack.
    assert!((out.stat("TotalDPS") / base - 1.25).abs() < 1e-6);
    assert_eq!(out.stat("EnemyCurseLimit"), 1.0);
    Ok(())
}

#[test]
fn a_higher_priority_curse_replaces_a_lower_one_beyond_the_limit() -> TestResult {
    let bundle = bundle_with_hexes(&[("Temporal Chains", 10.0), ("Despair", 25.0)])?;
    let base = eval_groups(SPELL, &bundle, true)?.stat("TotalDPS");
    for order in [
        ["Temporal Chains", "Despair"],
        ["Despair", "Temporal Chains"],
    ] {
        let groups = format!(
            "{SPELL}{}{}",
            hex_group(order[0], ""),
            hex_group(order[1], "")
        );
        let dps = eval_groups(&groups, &bundle, true)?.stat("TotalDPS");
        assert!((dps / base - 1.25).abs() < 1e-6, "{order:?}");
    }
    Ok(())
}

fn gem(id: &str, enabled: bool) -> String {
    format!(
        r#"<Gem nameSpec="{id}" skillId="{id}" level="1" quality="0" enabled="{enabled}" count="1"/>"#
    )
}

/// Ratio of the damage of the build with the groups to the damage without curses.
fn hex_ratio(groups: &str, bundle: &pob_data_gen::game_data::GameDataBundle) -> f64 {
    let dps = |text: &str| {
        eval_groups(&format!("{SPELL}{text}"), bundle, true)
            .map_or_default(|out| out.stat("TotalDPS"))
    };
    dps(groups) / dps("")
}

#[test]
fn a_higher_slot_replaces_a_lower_slot_beyond_the_limit() -> TestResult {
    let bundle = bundle_with_hexes(&[("HexA", 25.0), ("HexB", 10.0)])?;
    for (first, second) in [("Weapon 1", "Helmet"), ("Helmet", "Weapon 1")] {
        let groups = format!("{}{}", hex_group("HexA", first), hex_group("HexB", second));
        let ratio = hex_ratio(&groups, &bundle);
        // The helmet has the higher priority, whatever the order of the groups.
        let expected = if first == "Helmet" { 1.25 } else { 1.10 };
        assert!((ratio - expected).abs() < 1e-6, "{first} {ratio}");
    }
    Ok(())
}

#[test]
fn the_first_curse_stays_when_the_priority_is_equal() -> TestResult {
    let bundle = bundle_with_hexes(&[("HexA", 25.0), ("HexB", 10.0)])?;
    // Both gems are in the first socket of their group.
    let groups = format!("{}{}", hex_group("HexA", ""), hex_group("HexB", ""));
    assert!((hex_ratio(&groups, &bundle) - 1.25).abs() < 1e-6);
    Ok(())
}

#[test]
fn a_later_socket_has_the_higher_priority() -> TestResult {
    let bundle = bundle_with_hexes(&[("HexA", 25.0), ("HexB", 10.0)])?;
    // The socket of the gem with the name of the curse counts, also behind a disabled gem.
    let group = |gems: String| format!(r#"<Skill enabled="true" slot="">{gems}</Skill>"#);
    let late = group(format!("{}{}", gem("HexB", true), gem("HexA", true)));
    assert!((hex_ratio(&late, &bundle) - 1.25).abs() < 1e-6);
    let behind_disabled = group(format!("{}{}", gem("HexA", false), gem("HexB", true)));
    assert!((hex_ratio(&behind_disabled, &bundle) - 1.10).abs() < 1e-6);
    Ok(())
}
