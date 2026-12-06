//! Skill reservation multipliers and recent-hit conditions.

use crate::common::builders::num;
use crate::common::{eval_build, fire_spell, skill_def};
use serde_json::{Value, json};

const SPIRIT: &str = "+200 to Spirit";

fn with_reservation(mut skill: Value, reservation: &Value) -> Value {
    skill["levels"][0]["reservation"] = reservation.clone();
    skill
}

fn reserving_skill(types: &[&str], reservation: &Value) -> Value {
    let mut all = vec!["HasReservation"];
    all.extend_from_slice(types);
    with_reservation(
        skill_def("ReserveSkill", None, &all, &[], &json!([])),
        reservation,
    )
}

fn custom_mods(lines: &[&str]) -> String {
    format!(
        r#"<Input name="customMods" string="{}"/>"#,
        lines.join("&#10;")
    )
}

fn skill_block(count: u32, group_count: Option<u32>) -> String {
    let group_count = group_count.map_or_else(String::new, |n| format!(r#" groupCount="{n}""#));
    format!(
        r#"<Skill mainActiveSkill="1" enabled="true"{group_count}><Gem nameSpec="ReserveSkill" skillId="ReserveSkill" level="1" count="{count}" enabled="true"/></Skill>"#
    )
}

fn spirit_reserved_in_group(
    skill: &Value,
    count: u32,
    group_count: Option<u32>,
    lines: &[&str],
) -> Result<f64, String> {
    let config = custom_mods(lines);
    num(
        &eval_build(
            &json!([skill]),
            &json!([]),
            "",
            &skill_block(count, group_count),
            &config,
        )?,
        "SpiritReserved",
    )
}

fn spirit_reserved(skill: &Value, count: u32, lines: &[&str]) -> Result<f64, String> {
    spirit_reserved_in_group(skill, count, None, lines)
}

#[test]
fn active_skill_reservation_multiplier_applies() -> Result<(), String> {
    let reservation = json!({ "spiritReservationFlat": 100.0, "reservationMultiplier": -50.0 });
    let skill = reserving_skill(&[], &reservation);
    assert_eq!(spirit_reserved(&skill, 1, &[SPIRIT])?, 50.0);
    Ok(())
}

#[test]
fn ancestral_bond_makes_totems_reserve_spirit_per_totem() -> Result<(), String> {
    let totem = skill_def("ReserveSkill", None, &["SummonsTotem"], &[], &json!([]));
    let bond = "Totems reserve 75 Spirit each";
    assert_eq!(spirit_reserved(&totem, 3, &[SPIRIT, bond])?, 225.0);
    assert_eq!(spirit_reserved(&totem, 3, &[SPIRIT])?, 0.0);
    Ok(())
}

#[test]
fn group_count_overrides_gem_count_for_multiple_reservation() -> Result<(), String> {
    let totem = skill_def("ReserveSkill", None, &["SummonsTotem"], &[], &json!([]));
    let lines = [SPIRIT, "Totems reserve 75 Spirit each"];
    // `groupCount` wins over the gem count, including zero.
    assert_eq!(spirit_reserved_in_group(&totem, 1, Some(3), &lines)?, 225.0);
    assert_eq!(spirit_reserved_in_group(&totem, 2, Some(0), &lines)?, 0.0);
    assert_eq!(spirit_reserved_in_group(&totem, 2, None, &lines)?, 150.0);

    let minions = reserving_skill(
        &["MultipleReservation"],
        &json!({ "spiritReservationFlat": 30.0 }),
    );
    assert_eq!(
        spirit_reserved_in_group(&minions, 1, Some(3), &[SPIRIT])?,
        90.0
    );
    assert_eq!(
        spirit_reserved_in_group(&minions, 2, Some(0), &[SPIRIT])?,
        0.0
    );
    assert_eq!(
        spirit_reserved_in_group(&minions, 2, None, &[SPIRIT])?,
        60.0
    );
    Ok(())
}

#[test]
fn meta_skill_reservation_efficiency_applies_to_meta_skills_only() -> Result<(), String> {
    let reservation = json!({ "spiritReservationFlat": 60.0 });
    let line = "Meta Skills have 20% increased Reservation Efficiency";
    let meta = reserving_skill(&["Meta"], &reservation);
    assert_eq!(spirit_reserved(&meta, 1, &[SPIRIT, line])?, 50.0);
    let plain = reserving_skill(&[], &reservation);
    assert_eq!(spirit_reserved(&plain, 1, &[SPIRIT, line])?, 60.0);
    Ok(())
}

#[test]
fn persistent_buffs_less_reservation_needs_both_types() -> Result<(), String> {
    let reservation = json!({ "spiritReservationFlat": 60.0 });
    let line = "Persistent Buffs have 50% less Reservation";
    let both = reserving_skill(&["Persistent", "Buff"], &reservation);
    assert_eq!(spirit_reserved(&both, 1, &[SPIRIT, line])?, 30.0);
    let persistent = reserving_skill(&["Persistent"], &reservation);
    assert_eq!(spirit_reserved(&persistent, 1, &[SPIRIT, line])?, 60.0);
    Ok(())
}

#[test]
fn hitting_main_skill_enables_hit_recently_conditions() -> Result<(), String> {
    let line = "50% increased Evasion Rating if you have Hit an Enemy Recently";
    let evasion = |skill: Value, lines: &[&str]| -> Result<f64, String> {
        let block = skill_block(1, None).replace("ReserveSkill", "HitSkill");
        let config = custom_mods(lines);
        num(
            &eval_build(&json!([skill]), &json!([]), "", &block, &config)?,
            "Evasion",
        )
    };
    let spell = fire_spell("HitSkill", 10.0, 10.0);
    let base = evasion(spell.clone(), &["+1000 to Evasion Rating"])?;
    let boosted = evasion(spell, &["+1000 to Evasion Rating", line])?;
    assert!(boosted > base * 1.2, "{base} -> {boosted}");
    let utility = skill_def("HitSkill", None, &["OngoingSkill"], &[], &json!([]));
    assert_eq!(evasion(utility, &["+1000 to Evasion Rating", line])?, base);
    Ok(())
}
