//! Skill reservation multipliers and recent-hit conditions.

use crate::common::builders::num;
use crate::common::{eval_build, eval_build_with_gems, fire_spell, skill_def};
use pob_poe2::calc::{CalcOutput, GroupSpiritReservation};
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
fn group_spirit_totals_apply_efficiency_and_round_after_summing_percentages() -> Result<(), String>
{
    let skill = reserving_skill(
        &["Meta"],
        &json!({ "spiritReservationFlat": 12.0, "spiritReservationPercent": 1.32 }),
    );
    let group = skill_block(1, None);
    let inactive = group.replacen("enabled=\"true\"", "enabled=\"false\"", 1);
    let swap = group.replacen("<Skill ", "<Skill set1=\"false\" set2=\"true\" ", 1);
    let skills = format!("{group}{inactive}{swap}{group}");
    let out = eval_build(
        &json!([skill]),
        &json!([]),
        "",
        &skills,
        &custom_mods(&[
            SPIRIT,
            "Meta Skills have 20% increased Reservation Efficiency",
        ]),
    )?;
    let entries = out.group_spirit_reservations.as_slice();
    assert_eq!(entries.len(), 4);
    assert_eq!(
        serde_json::to_value(entries[0]).map_err(|e| e.to_string())?,
        json!({
            "group_index": 0, "flat": 10.0, "percent": 1.1, "active": true
        })
    );
    for (group_index, entry) in entries.iter().enumerate() {
        let active = matches!(group_index, 0 | 3);
        assert_eq!(
            *entry,
            GroupSpiritReservation {
                group_index,
                active,
                flat: if active { 10.0 } else { 0.0 },
                percent: if active { 1.1 } else { 0.0 },
            }
        );
    }
    let spirit = num(&out, "Spirit")?;
    let flat: f64 = entries.iter().map(|group| group.flat).sum();
    let percent: f64 = entries.iter().map(|group| group.percent).sum();
    let reserved = flat + (spirit * percent / 100.0).ceil();
    assert_eq!(reserved, 27.0);
    assert_eq!(num(&out, "SpiritReserved")?, reserved);
    assert_eq!(
        num(&out, "SpiritReservedPercent")?,
        reserved / spirit * 100.0
    );
    Ok(())
}

/// The gem of `ReserveSkill`, which items can grant.
fn reserve_gem() -> Value {
    json!({
        "id": "Reserve", "name": "ReserveSkill", "granted_effect_id": "ReserveSkill",
        "is_support": false, "natural_max_level": 20, "req_str": 0, "req_dex": 0, "req_int": 0,
        "additional_granted_effect_ids": [], "secondary_granted_effect_id": null, "tags": []
    })
}

/// Evaluates a plain reserving group followed by `granted` copies of an item-granted group with
/// the same skill in `slot`.
fn merged_group_output(slot: &str, granted: usize) -> Result<CalcOutput, String> {
    granted_groups_output("", slot, granted)
}

/// Like [`merged_group_output`], after the groups `first`.
fn granted_groups_output(first: &str, slot: &str, granted: usize) -> Result<CalcOutput, String> {
    let mut skill = reserving_skill(&[], &json!({ "spiritReservationFlat": 12.0 }));
    skill["origin"] = json!("item");
    let group = skill_block(1, None);
    let generated = group.replacen(
        "<Skill ",
        &format!("<Skill slot=\"{slot}\" source=\"Item:1:Test\" "),
        1,
    );
    let skills = format!("{first}{group}{}", generated.repeat(granted));
    let gem = reserve_gem();
    let lines = "Grants Skill: Level 1 ReserveSkill\n".repeat(granted);
    let items = format!(
        "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nTest\n{lines}</Item>\
         <ItemSet id=\"1\"><Slot name=\"{slot}\" itemId=\"1\"/></ItemSet></Items>"
    );
    eval_build_with_gems(
        &json!([skill]),
        &json!([gem]),
        &json!([]),
        &items,
        &skills,
        &custom_mods(&[SPIRIT]),
    )
}

/// Inactive zero row for `group_index`.
fn inactive_row(group_index: usize) -> GroupSpiritReservation {
    GroupSpiritReservation {
        group_index,
        ..GroupSpiritReservation::default()
    }
}

#[test]
fn merged_granted_group_has_one_row() -> Result<(), String> {
    // The first granted group merges into the plain group, so the build has two groups.
    let out = merged_group_output("Weapon 1", 2)?;
    let entries = out.group_spirit_reservations.as_slice();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].flat, 12.0);
    assert_eq!(entries[1].group_index, 1);
    assert_eq!(entries[1].flat, 12.0);
    assert_eq!(num(&out, "SpiritReserved")?, 24.0);
    Ok(())
}

#[test]
fn merged_group_in_swap_slot_reserves_only_in_its_weapon_set() -> Result<(), String> {
    let as_main = merged_group_output("Weapon 1 Swap", 1)?;
    assert_eq!(as_main.group_spirit_reservations[0].flat, 12.0);
    assert_eq!(num(&as_main, "SpiritReserved")?, 12.0);
    let out = granted_groups_output("<Skill enabled=\"true\"/>", "Weapon 1 Swap", 1)?;
    assert_eq!(
        out.group_spirit_reservations,
        [
            GroupSpiritReservation {
                active: true,
                ..inactive_row(0)
            },
            inactive_row(1)
        ]
    );
    assert_eq!(num(&out, "SpiritReserved")?, 0.0);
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

/// Spirit that a skill of `types` reserves when an amulet grants it. `free` is whether the base
/// of the amulet makes its granted skills reserve nothing (`grantedSkillsHaveNoReservation`).
fn amulet_skill_reserved(types: &[&str], free: bool) -> Result<f64, String> {
    let mut skill = reserving_skill(types, &json!({ "spiritReservationFlat": 30.0 }));
    skill["origin"] = json!("item");
    let gem = reserve_gem();
    let base = json!({
        "implicit_mod_types": [], "name": "Lament Amulet", "item_type": "Amulet", "tags": [],
        "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
        "granted_skills_have_no_reservation": free
    });
    let items = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\nTest\nLament Amulet\n\
         Grants Skill: Level 1 ReserveSkill</Item>\
         <ItemSet id=\"1\"><Slot name=\"Amulet\" itemId=\"1\"/></ItemSet></Items>";
    let group = skill_block(1, None).replacen(
        "<Skill ",
        "<Skill slot=\"Amulet\" source=\"Item:1:Test, Lament Amulet\" ",
        1,
    );
    num(
        &eval_build_with_gems(
            &json!([skill]),
            &json!([gem]),
            &json!([base]),
            items,
            &group,
            &custom_mods(&[SPIRIT]),
        )?,
        "SpiritReserved",
    )
}

/// Upstream: Arctic Armour that a Lament Amulet grants reserves no Spirit, and 30 from another
/// amulet. Herald of Ash, which the equipment disables, reserves 30 from both.
#[test]
fn granted_skills_of_some_amulets_reserve_nothing() -> Result<(), String> {
    assert_eq!(amulet_skill_reserved(&[], false)?, 30.0);
    assert_eq!(amulet_skill_reserved(&[], true)?, 0.0);
    assert_eq!(amulet_skill_reserved(&["RequiresShield"], true)?, 30.0);
    Ok(())
}
