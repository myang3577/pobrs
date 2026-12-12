//! Herald weapon needs and counts, support mana multipliers, and quiver bonuses.

use serde_json::{Value, json};

use crate::common::builders::num;
use crate::common::{eval_build, fire_spell, gem_slot, map_entry, skill_def, skill_with_stat_map};

const WEAPON: &str = r#""weapon": { "phys_min": 10, "phys_max": 20, "fire_min": 0, "fire_max": 0, "cold_min": 0, "cold_max": 0, "lightning_min": 0, "lightning_max": 0, "chaos_min": 0, "chaos_max": 0, "crit_chance_base": 5.0, "attack_rate_base": 1.2, "range": 120.0 }"#;

fn base(name: &str, item_type: &str) -> Value {
    let text = format!(
        r#"{{ "implicit_mod_types": [], "name": "{name}", "item_type": "{item_type}", "tags": [], "req_level": 1,
            "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false, {WEAPON} }}"#
    );
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

fn herald() -> Value {
    let mut herald = skill_with_stat_map(
        "HeraldOfThunderPlayer",
        None,
        &["Buff", "Attack", "Herald", "Area", "Lightning"],
        &["attack", "area"],
        &json!([{ "key": "radius_stat", "value": 20.0 }]),
        &json!({ "radius_stat": map_entry("SkillData", "LIST", Some("radius"), 0) }),
    );
    herald["weapon_types"] = json!(["Bow", "Spear"]);
    herald
}

fn herald_radius(weapon_base: &str, item_type: &str) -> Result<Option<f64>, String> {
    let items = format!(
        r#"<Items activeItemSet="1"><Item id="1">Rarity: NORMAL
{weapon_base}
{weapon_base}</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet></Items>"#
    );
    let block = r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="HeraldOfThunderPlayer" skillId="HeraldOfThunderPlayer" level="1" enabled="true"/></Skill>"#;
    let out = eval_build(
        &json!([herald()]),
        &json!([base(weapon_base, item_type)]),
        &items,
        block,
        "",
    )?;
    Ok(out.number("AreaOfEffectRadius"))
}

#[test]
fn herald_of_thunder_needs_a_compatible_weapon() -> Result<(), String> {
    assert!(herald_radius("Test Bow", "Bow")?.is_some());
    assert_eq!(herald_radius("Test Sceptre", "Sceptre")?, None);
    Ok(())
}

#[test]
fn a_herald_that_the_weapon_disables_still_counts() -> Result<(), String> {
    // Without a bow or a spear, the herald is disabled. Upstream counts every herald skill
    // (`CalcPerform.lua:2049`), so the player is affected by a herald.
    let block = format!(
        r#"{}<Skill enabled="true"><Gem nameSpec="HeraldOfThunderPlayer" skillId="HeraldOfThunderPlayer" level="1" enabled="true"/></Skill>"#,
        gem_slot("Bolt", false)
    );
    let config =
        r#"<Input name="customMods" string="12% increased Damage while affected by a Herald"/>"#;
    let skills = json!([fire_spell("Bolt", 100.0, 100.0), herald()]);
    let out = eval_build(&skills, &json!([]), "", &block, config)?;
    // The hit of 50 with 12% increased damage.
    assert_eq!(num(&out, "AverageHit")?, 56.0);
    Ok(())
}

#[test]
fn support_mana_multiplier_floors_with_the_upstream_epsilon() -> Result<(), String> {
    let stat_map = json!({
        "mult_a": map_entry("SupportManaMultiplier", "MORE", None, 0),
        "mult_b": map_entry("SupportManaMultiplier", "MORE", None, 0),
    });
    let mut skill = skill_with_stat_map(
        "Costly",
        None,
        &["Spell"],
        &["spell"],
        &json!([{ "key": "mult_a", "value": 15.0 }, { "key": "mult_b", "value": 20.0 }]),
        &stat_map,
    );
    skill["levels"][0]["cost"] = json!({ "Mana": 10_007.0 });
    let block = r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Costly" skillId="Costly" level="1" enabled="true"/></Skill>"#;
    let out = eval_build(&json!([skill]), &json!([]), "", block, "")?;
    // 1.15 * 1.20 is 1.3799999999999999 in floating point, which the high precision of the modifier
    // floors to 1.3799. 1.3799 * 10000 is 13798.999999999998; upstream adds 0.0001 before the
    // second floor. 10007 * 1.3799 is 13808.6593.
    assert_eq!(num(&out, "ManaCost")?, 13_808.0);
    Ok(())
}

#[test]
fn herald_forced_mana_reservation_replaces_the_gem_value() -> Result<(), String> {
    let mut skill = skill_def(
        "HeraldReserve",
        None,
        &["HasReservation", "Herald"],
        &[],
        &json!([]),
    );
    skill["levels"][0]["reservation"] = json!({ "manaReservationPercent": 50.0 });
    let block = r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="HeraldReserve" skillId="HeraldReserve" level="1" enabled="true"/></Skill>"#;
    let reserved = |config: &str| -> Result<f64, String> {
        let cfg = format!(r#"<Input name="customMods" string="{config}"/>"#);
        num(
            &eval_build(&json!([skill]), &json!([]), "", block, &cfg)?,
            "ManaReservedPercent",
        )
    };
    let forced = reserved("Mana Reservation of Herald Skills is always 20%")?;
    assert!((reserved("+0 to Strength")? - 50.0).abs() < 1.0);
    assert!((forced - 20.0).abs() < 1.0, "{forced}");
    Ok(())
}

/// Cold resistance bonus of a quiver in `slot` when "50% increased bonuses gained from Equipped
/// Quiver" applies, with a weapon of `main_type` in the slot `main_slot`.
fn quiver_bonus(
    (main_slot, main_type): (&str, &str),
    slot: &str,
    item_set_attrs: &str,
) -> Result<f64, String> {
    let mut quiver = base("Test Quiver", "Quiver");
    quiver["weapon"] = Value::Null;
    let items = format!(
        r#"<Items activeItemSet="1"><Item id="1">Rarity: RARE
Dart
Test Quiver
+20% to Cold Resistance</Item><Item id="2">Rarity: NORMAL
Test Weapon</Item><ItemSet id="1" {item_set_attrs}><Slot name="{slot}" itemId="1"/><Slot name="{main_slot}" itemId="2"/></ItemSet></Items>"#
    );
    let skill = skill_def("Idle", None, &["OngoingSkill"], &[], &json!([]));
    let block = r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Idle" skillId="Idle" level="1" enabled="true"/></Skill>"#;
    let cold = |config: &str| -> Result<f64, String> {
        let cfg = format!(r#"<Input name="customMods" string="{config}"/>"#);
        num(
            &eval_build(
                &json!([skill]),
                &json!([quiver, base("Test Weapon", main_type)]),
                &items,
                block,
                &cfg,
            )?,
            "ColdResist",
        )
    };
    let plain = cold("+0 to Strength")?;
    let boosted = cold("50% increased bonuses gained from Equipped Quiver")?;
    Ok(boosted - plain)
}

#[test]
fn quiver_bonus_effect_scales_quiver_modifiers() -> Result<(), String> {
    assert_eq!(quiver_bonus(("Weapon 1", "Bow"), "Weapon 2", "")?, 10.0);
    Ok(())
}

#[test]
fn quiver_without_a_bow_adds_nothing() -> Result<(), String> {
    for main in [("Weapon 1", "One Hand Mace"), ("Weapon 1 Swap", "Bow")] {
        assert_eq!(quiver_bonus(main, "Weapon 2", "")?, 0.0, "{main:?}");
    }
    Ok(())
}

#[test]
fn quiver_bonus_effect_scales_weapon_set_two_quiver() -> Result<(), String> {
    assert_eq!(
        quiver_bonus(
            ("Weapon 1 Swap", "Bow"),
            "Weapon 2 Swap",
            r#"useSecondWeaponSet="true""#
        )?,
        10.0
    );
    Ok(())
}

#[test]
fn curse_effect_and_stun_recovery_lines_parse() {
    for (line, name, value) in [
        (
            "30% reduced effect of Curses on you",
            "CurseEffectOnSelf",
            -30.0,
        ),
        ("20% increased Stun Recovery", "StunRecovery", 20.0),
    ] {
        let result = pob_poe2::mod_parser::parse_mod(line);
        assert!(result.is_complete(), "{line}");
        assert_eq!(result.mods[0].name, name, "{line}");
        assert_eq!(result.mods[0].value.as_number(), Some(value), "{line}");
    }
}

#[test]
fn shapeshifted_and_close_range_lines_carry_conditions() {
    for (line, name, condition) in [
        (
            "Gain 8% of Damage as Extra Fire Damage while Shapeshifted",
            "DamageGainAsFire",
            "Shapeshifted",
        ),
        (
            "Damage Penetrates 15% of Enemy Elemental Resistances while Shapeshifted",
            "ElementalPenetration",
            "Shapeshifted",
        ),
        (
            "40% increased Melee Damage with Hits at Close Range",
            "Damage",
            "AtCloseRange",
        ),
    ] {
        let result = pob_poe2::mod_parser::parse_mod(line);
        assert!(result.is_complete(), "{line}");
        assert_eq!(result.mods[0].name, name, "{line}");
        assert!(
            format!("{:?}", result.mods[0].tags).contains(condition),
            "{line}"
        );
    }
}

#[test]
fn sealed_skills_lines_stay_unparsed_like_upstream() {
    for line in [
        "Sealed Skills have 10% increased Seal gain frequency",
        "Sealed Skills have +1 to maximum Seals",
    ] {
        assert!(
            !pob_poe2::mod_parser::parse_mod(line).is_complete(),
            "{line}"
        );
    }
}
