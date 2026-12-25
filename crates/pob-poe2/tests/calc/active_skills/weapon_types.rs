//! Skills that only some weapon types can use, and attacks without a weapon.

use super::eval_skill;
use crate::common::builders::{DUAL_MACE_ITEMS, life_flask, num, weapon_base};
use crate::common::{build_inputs, calc_output, eval_build, gem_slot, skill_def};
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

fn attack(weapon_types: &[&str]) -> Value {
    let types = ["Attack", "Melee"];
    let mut skill = skill_def(
        "AttackTest",
        Some(1.0),
        &types,
        &["attack", "melee"],
        &json!([]),
    );
    skill["weapon_types"] = json!(weapon_types);
    skill
}

/// Attacks with a main hand of `kinds[0]` and an off hand of `kinds[1]`.
fn eval_dual(skill: &Value, kinds: [&str; 2]) -> Result<CalcOutput, String> {
    eval_build(
        &json!([skill]),
        &json!([
            weapon_base("Slow Mace", kinds[0], 10.0, 5.0, 1.0, None),
            weapon_base("Fast Mace", kinds[1], 10.0, 5.0, 2.0, None)
        ]),
        DUAL_MACE_ITEMS,
        &gem_slot("AttackTest", false),
        "",
    )
}

fn is_disabled(out: &CalcOutput) -> bool {
    out.number("CombinedDPS") == Some(0.0) && out.number("AverageDamage").is_none()
}

#[test]
fn both_weapons_need_a_type_that_the_skill_accepts() -> Result<(), String> {
    let skill = attack(&["One Hand Mace"]);
    let maces = eval_dual(&skill, ["One Hand Mace", "One Hand Mace"])?;
    assert!(num(&maces, "CombinedDPS")? > 0.0);
    let off_hand = eval_dual(&skill, ["One Hand Mace", "One Hand Sword"])?;
    assert!(is_disabled(&off_hand));
    assert_eq!(num(&off_hand, "GemLevel")?, 1.0);
    assert!(is_disabled(&eval_dual(
        &skill,
        ["One Hand Sword", "One Hand Mace"]
    )?));
    Ok(())
}

#[test]
fn a_disabled_skill_tells_which_weapon_it_cannot_use() -> Result<(), String> {
    let reason = |skill: &Value, kinds: [&str; 2]| -> Result<Option<String>, String> {
        Ok(eval_dual(skill, kinds)?.skill.disable_reason)
    };
    let skill = attack(&["One Hand Mace"]);
    assert_eq!(reason(&skill, ["One Hand Mace", "One Hand Mace"])?, None);
    assert_eq!(
        reason(&skill, ["One Hand Mace", "One Hand Sword"])?.as_deref(),
        Some("Off Hand weapon is not usable with this skill")
    );
    // The reason of the main hand stays (`disableReason or ...`, `CalcActiveSkill.lua:584`).
    assert_eq!(
        reason(&skill, ["One Hand Sword", "One Hand Sword"])?.as_deref(),
        Some("Main Hand weapon is not usable with this skill")
    );
    let mut different = attack(&["One Hand Mace", "One Hand Sword"]);
    different["skill_types"] = json!(["Attack", "Melee", "DualWieldRequiresDifferentTypes"]);
    assert_eq!(
        reason(&different, ["One Hand Mace", "One Hand Mace"])?.as_deref(),
        Some("Weapon Types Need to be Different")
    );
    assert_eq!(
        reason(&different, ["One Hand Mace", "One Hand Sword"])?,
        None
    );
    Ok(())
}

#[test]
fn dual_maces_with_no_fire_damage_have_zero_ignite_chance() -> Result<(), String> {
    let out = eval_dual(
        &attack(&["One Hand Mace"]),
        ["One Hand Mace", "One Hand Mace"],
    )?;
    assert_eq!(out.number("IgniteChance"), Some(0.0));
    assert_eq!(out.number("MainHand.IgniteChanceOnHit"), Some(0.0));
    assert_eq!(out.number("OffHand.IgniteChanceOnCrit"), Some(0.0));
    assert_eq!(out.number("IgniteChanceOnHit"), None);
    assert_eq!(out.number("IgniteChanceOnCrit"), None);
    Ok(())
}

#[test]
fn unarmed_attack_needs_the_unarmed_type() -> Result<(), String> {
    assert!(is_disabled(&eval_skill(&attack(&["One Hand Mace"]))?));
    assert!(!is_disabled(&eval_skill(&attack(&[
        "None",
        "Quarterstaff"
    ]))?));
    assert!(!is_disabled(&eval_skill(&attack(&[]))?));
    Ok(())
}

#[test]
fn a_disabled_skill_has_no_trap_mine_or_flask_outputs() -> Result<(), String> {
    let items = r#"<Items activeItemSet="1">
        <Item id="1">Rarity: NORMAL
Ultimate Life Flask</Item>
        <ItemSet id="1"><Slot name="Flask 1" itemId="1"/></ItemSet>
        </Items>"#;
    let eval = |weapons: &[&str]| {
        eval_build(
            &json!([attack(weapons)]),
            &json!([life_flask()]),
            items,
            &gem_slot("AttackTest", false),
            "",
        )
    };
    let usable = eval(&[])?;
    let disabled = eval(&["One Hand Mace"])?;
    for (stat, value) in [
        ("ActiveTrapLimit", 5.0),
        ("ActiveMineLimit", 0.0),
        ("LifeFlaskRecovery", 920.0),
        ("LifeFlask1MaxCharges", 75.0),
    ] {
        assert_eq!(usable.number(stat), Some(value), "{stat}");
        assert_eq!(disabled.number(stat), None, "{stat}");
    }
    Ok(())
}

#[test]
fn base_trap_limit_reads_exported_game_constant() -> Result<(), String> {
    let data = json!({ "gems": [], "bases": [], "skills": [attack(&[])] });
    let (doc, tree, bundle) = build_inputs(
        &data,
        "",
        "",
        &gem_slot("AttackTest", false),
        r#"<Input name="customMods" string="+2 to Trap Limit"/>"#,
    )?;
    let default_constants =
        pob_fixtures::poe2_constants_with(json!({})).map_err(|err| err.to_string())?;
    let changed_constants =
        pob_fixtures::poe2_constants_with(json!({ "game_constants": { "TrapBaseLimit": 8.0 } }))
            .map_err(|err| err.to_string())?;
    assert_eq!(
        calc_output(&doc, &tree, &bundle, &default_constants)?.number("ActiveTrapLimit"),
        Some(7.0)
    );
    assert_eq!(
        calc_output(&doc, &tree, &bundle, &changed_constants)?.number("ActiveTrapLimit"),
        Some(10.0)
    );
    Ok(())
}

#[test]
fn non_weapon_attack_deals_its_own_damage() -> Result<(), String> {
    let stats = json!([{ "key": "min_phys", "value": 50.0 }, { "key": "max_phys", "value": 70.0 }]);
    let flags = ["nonWeaponAttack", "hit"];
    let mut skill = skill_def(
        "BlastTest",
        Some(1.0),
        &["Attack", "Damage"],
        &flags,
        &stats,
    );
    skill["stat_sets"][0]["base_mods"] = json!([{
        "name": "Damage", "mod_type": "INC", "value": 100.0, "flags": 1, "keyword_flags": 0,
        "tags": []
    }]);
    let out = eval_skill(&skill)?;
    assert_eq!(num(&out, "PhysicalMinBase")?, 50.0);
    assert_eq!(num(&out, "PhysicalMaxBase")?, 70.0);
    // Attack modifiers apply, and it cannot miss.
    assert_eq!(num(&out, "PhysicalStoredHitMin")?, 100.0);
    assert_eq!(num(&out, "AccuracyHitChance")?, 100.0);
    Ok(())
}

/// Calculates an unarmed build whose main skill is `skill`, with custom modifier `lines` and a
/// chilled enemy.
fn eval_chilled(skill: &Value, lines: &[&str]) -> Result<CalcOutput, String> {
    let config = format!(
        r#"<Input name="customMods" string="{}"/><Input name="conditionEnemyChilled" boolean="true"/>"#,
        lines.join("&#10;")
    );
    eval_build(
        &json!([skill]),
        &json!([]),
        "",
        &gem_slot("AttackTest", false),
        &config,
    )
}

#[test]
fn a_disabled_skill_gives_no_modifier_and_no_condition() -> Result<(), String> {
    let lines = [
        "+100 to Evasion Rating",
        "100% increased Evasion Rating if you've Hit an Enemy Recently",
    ];
    let chill = |weapon_types: &[&str]| -> Result<(f64, f64), String> {
        let mut skill = attack(weapon_types);
        skill["stat_sets"][0]["base_flags"] = json!(["attack", "melee", "hit"]);
        skill["stat_sets"][0]["base_mods"] = json!([{
            "name": "EnemyChillMagnitude", "mod_type": "INC", "value": 50.0, "flags": 0,
            "keyword_flags": 0, "tags": []
        }]);
        let out = eval_chilled(&skill, &lines)?;
        Ok((num(&out, "CurrentChill")?, num(&out, "Evasion")?))
    };
    let (usable_chill, usable_evasion) = chill(&[])?;
    assert_eq!(usable_chill, 45.0);
    // Without a mace the skill is disabled: the chill of the enemy is the base 30%, and the player
    // has not hit recently (`CalcActiveSkill.lua:731`).
    let (disabled_chill, disabled_evasion) = chill(&["One Hand Mace"])?;
    assert_eq!(disabled_chill, 30.0);
    assert!(disabled_evasion < usable_evasion);
    let without_hit = eval_chilled(&attack(&["One Hand Mace"]), &lines[..1])?;
    assert_eq!(disabled_evasion, num(&without_hit, "Evasion")?);
    Ok(())
}

#[test]
fn a_disabled_channeling_skill_still_channels() -> Result<(), String> {
    // Upstream keeps the types of a disabled skill, so `Channelling` applies
    // (`CalcPerform.lua:460`).
    let threshold = |weapon_types: &[&str]| -> Result<f64, String> {
        let mut skill = attack(weapon_types);
        skill["skill_types"] = json!(["Attack", "Melee", "Channel"]);
        let line = "50% increased Stun Threshold while Channelling";
        num(&eval_chilled(&skill, &[line])?, "StunThreshold")
    };
    let usable = threshold(&[])?;
    assert_eq!(threshold(&["One Hand Mace"])?, usable);
    let mut plain = attack(&[]);
    plain["skill_types"] = json!(["Attack", "Melee"]);
    let line = "50% increased Stun Threshold while Channelling";
    let without = num(&eval_chilled(&plain, &[line])?, "StunThreshold")?;
    assert!((usable / without - 1.5).abs() < 1e-9);
    Ok(())
}

#[test]
fn a_disabled_skill_keeps_the_average_flag_of_its_data() -> Result<(), String> {
    // Upstream sets `notAverage` before it stops at a disabled skill (`CalcOffence.lua:687`), so
    // the sidebar and the saved file show `CombinedDPS` 0.
    let out = eval_skill(&attack(&["One Hand Mace"]))?;
    assert!(out.skill.has_flag("disable"));
    assert!(out.skill.has_flag("notAverage"));
    assert!(!out.skill.has_flag("showAverage"));
    assert_eq!(out.number("CombinedDPS"), Some(0.0));
    Ok(())
}

const MARTIAL_GRENADES: &str = "You can use Grenade Skills with any Main Hand Martial Weapon";

/// A crossbow grenade attack with the custom modifier lines `lines`, with two maces or no items.
fn eval_grenade(maces: bool, lines: &str) -> Result<CalcOutput, String> {
    let mut grenade = skill_def(
        "AttackTest",
        Some(1.0),
        &["Attack", "Grenade", "Projectile"],
        &["attack", "projectile"],
        &json!([]),
    );
    grenade["weapon_types"] = json!(["Crossbow"]);
    let bases = json!([
        weapon_base("Slow Mace", "One Hand Mace", 10.0, 5.0, 1.0, None),
        weapon_base("Fast Mace", "One Hand Mace", 10.0, 5.0, 2.0, None)
    ]);
    let config = format!(r#"<Input name="customMods" string="{lines}"/>"#);
    let items = if maces { DUAL_MACE_ITEMS } else { "" };
    eval_build(
        &json!([grenade]),
        &bases,
        items,
        &gem_slot("AttackTest", false),
        &config,
    )
}

#[test]
fn grenades_can_use_any_main_hand_martial_weapon() -> Result<(), String> {
    assert!(is_disabled(&eval_grenade(true, "")?));
    // Trarthan Ingenuity: the grenade uses the main hand mace, and not the off hand.
    let maces = eval_grenade(true, MARTIAL_GRENADES)?;
    assert!(num(&maces, "CombinedDPS")? > 0.0);
    assert_eq!(num(&maces, "Speed")?, 1.0);
    assert_eq!(maces.number("OffHand.Speed"), None);
    // A grenade still needs a weapon in the main hand.
    assert!(is_disabled(&eval_grenade(false, MARTIAL_GRENADES)?));
    Ok(())
}
