//! Triggered skills, blind override, reserved spirit, and status outputs.

use crate::common::builders::num;
use crate::common::client_constants::eval_with_constants;
use crate::common::{eval_build, fire_spell, gem_slot, map_entry, skill_with_stat_map};
use crate::parse_mod;
use pob_core::mod_db::{ModFlags, ModTag};
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

fn mods_input(lines: &[&str]) -> String {
    format!(
        r#"<Input name="customMods" string="{}"/>"#,
        lines.join("&#10;")
    )
}

fn eval_skill(skill: &Value, config: &str) -> Result<CalcOutput, String> {
    eval_build(
        &json!([skill]),
        &json!([]),
        "",
        &gem_slot(skill["id"].as_str().unwrap_or_default(), false),
        config,
    )
}

/// Average hit of a spell with a "cast a Spell Recently" bonus. `extra_type` adds a skill type,
/// `triggered_data` sets the skill data `data_key` through a stat map.
fn recent_cast_hit(extra_type: Option<&str>, triggered_data: bool) -> Result<f64, String> {
    recent_cast_hit_with_key(extra_type, triggered_data, "triggered")
}

fn recent_cast_hit_with_key(
    extra_type: Option<&str>,
    triggered_data: bool,
    data_key: &str,
) -> Result<f64, String> {
    let mut types = vec!["Spell", "Damage", "Fire"];
    types.extend(extra_type);
    let skill = skill_with_stat_map(
        "MainSpell",
        Some(1.0),
        &types,
        &["spell", "hit"],
        &json!([
            { "key": "min_fire", "value": 100.0 },
            { "key": "max_fire", "value": 100.0 },
            { "key": "is_triggered", "value": if triggered_data { 1.0 } else { 0.0 } },
        ]),
        &json!({ "is_triggered": map_entry("SkillData", "LIST", Some(data_key), 0) }),
    );
    let config = mods_input(&["100% increased Spell Damage if you've cast a Spell Recently"]);
    num(&eval_skill(&skill, &config)?, "AverageHit")
}

#[test]
fn triggered_main_skill_does_not_set_cast_recently() -> Result<(), String> {
    let normal = recent_cast_hit(None, false)?;
    let triggered = recent_cast_hit(None, true)?;
    // Only the skill that the player casts counts as a cast (`CalcPerform.lua:378`).
    assert!(
        (normal / triggered - 2.0).abs() < 1e-9,
        "{normal} {triggered}"
    );
    Ok(())
}

#[test]
fn triggered_on_death_main_skill_does_not_set_cast_recently() -> Result<(), String> {
    // `CalcPerform.lua:1417` sets `triggered` for non-minion `triggeredOnDeath` skills.
    let normal = recent_cast_hit(None, false)?;
    let on_death = recent_cast_hit_with_key(None, true, "triggeredOnDeath")?;
    assert!(
        (normal / on_death - 2.0).abs() < 1e-9,
        "{normal} {on_death}"
    );
    Ok(())
}

#[test]
fn triggered_skill_type_still_sets_cast_recently() -> Result<(), String> {
    // Meta supports such as Cast on Critical add the `Triggered` type. Upstream maps it to no
    // `skillData.triggered`, so the spell still counts as a cast.
    assert_eq!(
        recent_cast_hit(Some("Triggered"), false)?,
        recent_cast_hit(None, false)?
    );
    Ok(())
}

fn blind_evade(override_text: &str) -> Result<f64, String> {
    let config = format!(
        r#"<Input name="conditionEnemyBlinded" boolean="true"/>{override_text}{}"#,
        mods_input(&["+300 to Evasion Rating"])
    );
    num(
        &eval_skill(&fire_spell("MainSpell", 100.0, 100.0), &config)?,
        "EvadeChance",
    )
}

#[test]
fn blind_override_of_zero_is_ignored() -> Result<(), String> {
    let full = blind_evade("")?;
    let zero = blind_evade(r#"<Input name="overrideBuffBlinded" number="0"/>"#)?;
    let half = blind_evade(r#"<Input name="overrideBuffBlinded" number="50"/>"#)?;
    // `ConfigTab.lua:1184` applies the override only when it is not 0.
    assert_eq!(zero, full);
    assert!(half < full, "{half} {full}");
    Ok(())
}

fn reserved_mod(lines: &[&str]) -> Result<Option<f64>, String> {
    let mut skill = fire_spell("ReserveSkill", 1.0, 1.0);
    skill["skill_types"] = json!(["Spell", "HasReservation"]);
    skill["levels"][0]["reservation"] = json!({ "spiritReservationFlat": 100.0 });
    Ok(eval_skill(&skill, &mods_input(lines))?.number("SpiritReservedMod"))
}

#[test]
fn spirit_reserved_mod_divides_by_the_reservation_efficiency() -> Result<(), String> {
    assert_eq!(reserved_mod(&["+10 to Spirit"])?, Some(1.0));
    assert_eq!(
        reserved_mod(&["100% increased Spirit Reservation Efficiency of Skills"])?,
        Some(0.5)
    );
    // An efficiency of 0 gives infinity upstream (`CalcOffence.lua:1554`). `CalcOutput` leaves out
    // non-finite numbers, where it used to hold 0.
    assert_eq!(
        reserved_mod(&["100% reduced Spirit Reservation Efficiency of Skills"])?,
        None
    );
    Ok(())
}

#[test]
fn secondary_area_outputs_use_the_secondary_radius() -> Result<(), String> {
    let stat = |key: &str| map_entry("SkillData", "LIST", Some(key), 0);
    let skill = skill_with_stat_map(
        "AreaSpell",
        Some(1.0),
        &["Spell", "Area"],
        &["spell", "area"],
        &json!([{ "key": "radius_a", "value": 20.0 }, { "key": "radius_b", "value": 40.0 }]),
        &json!({ "radius_a": stat("radius"), "radius_b": stat("radiusSecondary") }),
    );
    let out = eval_skill(&skill, &mods_input(&["100% increased Area of Effect"]))?;
    // The radius scales with the square root of the area modifier: floor(base * sqrt(2)).
    assert_eq!(num(&out, "AreaOfEffectMod")?, 2.0);
    assert_eq!(num(&out, "AreaOfEffectModSecondary")?, 2.0);
    assert_eq!(num(&out, "AreaOfEffectRadius")?, 28.0);
    assert_eq!(num(&out, "AreaOfEffectRadiusSecondary")?, 56.0);
    assert_eq!(num(&out, "AreaOfEffectRadiusSecondaryMetres")?, 5.6);
    Ok(())
}

#[test]
fn status_immunity_outputs_follow_the_immunity_flags() -> Result<(), String> {
    let outputs = [
        "CorruptedBloodImmunity",
        "MaimImmunity",
        "HinderImmunity",
        "KnockbackImmunity",
    ];
    let none = eval_skill(&fire_spell("MainSpell", 1.0, 1.0), "")?;
    assert!(outputs.iter().all(|name| none.flag(name).is_none()));
    let config = mods_input(&[
        "Corrupted Blood cannot be inflicted on you",
        "You cannot be Maimed",
        "Immune to Hinder",
        "Cannot be Knocked Back",
    ]);
    let all = eval_skill(&fire_spell("MainSpell", 1.0, 1.0), &config)?;
    for name in outputs {
        assert_eq!(all.flag(name), Some(true), "{name}");
    }
    Ok(())
}

#[test]
fn inherent_rage_loss_outputs_follow_the_modifiers() -> Result<(), String> {
    let rage = |lines: &[&str]| -> Result<(f64, f64), String> {
        let lines = [&["Gain 1 Rage on Melee Hit"], lines].concat();
        let out = eval_skill(&fire_spell("MainSpell", 1.0, 1.0), &mods_input(&lines))?;
        Ok((
            num(&out, "InherentRageLoss")?,
            num(&out, "InherentRageLossDelay")?,
        ))
    };
    // The client loses 300 rage per minute after 4 seconds (upstream: 10 per second after 2).
    assert_eq!(rage(&[])?, (5.0, 4.0));
    assert_eq!(
        rage(&[
            "Inherent loss of Rage is 20% slower",
            "Inherent Rage loss starts 1 second later",
        ])?,
        (4.0, 5.0)
    );
    assert_eq!(rage(&["No inherent loss of rage"])?.0, 0.0);
    Ok(())
}

/// The client `BaseRageLossDelayMs` and `BaseRageLossPerMinute` give the inherent rage loss.
#[test]
fn inherent_rage_loss_follows_the_client_constants() -> Result<(), String> {
    let skill = fire_spell("MainSpell", 1.0, 1.0);
    let out = eval_with_constants(
        &json!([skill]),
        (
            &gem_slot("MainSpell", false),
            &mods_input(&["Gain 1 Rage on Melee Hit"]),
        ),
        |constants| {
            constants.game_constants.base_rage_loss_delay_ms = 6000.0;
            constants.game_constants.base_rage_loss_per_minute = 600.0;
        },
    )?;
    assert_eq!(num(&out, "InherentRageLoss")?, 10.0);
    assert_eq!(num(&out, "InherentRageLossDelay")?, 6.0);
    Ok(())
}

#[test]
fn lose_wordings_parse_as_negative_base_values() {
    let lose = |line: &str| {
        let result = parse_mod(line);
        assert!(result.is_complete(), "{line}");
        (
            result.mods[0].name.clone(),
            result.mods[0].value.as_number(),
        )
    };
    assert_eq!(lose("Lose 30 Armour"), ("Armour".to_owned(), Some(-30.0)));
    assert_eq!(lose("Lose 5% of Armour"), ("Armour".to_owned(), Some(-5.0)));
    assert_eq!(
        lose("Lose 10% of maximum Mana"),
        ("Mana".to_owned(), Some(-10.0))
    );
    // Per-second loss is degeneration, not a plain base value.
    assert_eq!(
        lose("Lose 5% of Life per second"),
        ("LifeDegenPercent".to_owned(), Some(5.0))
    );
}

#[test]
fn attack_elemental_damage_is_not_a_damage_name() {
    // Upstream has no `attack elemental damage` name, so the line does not parse as a whole.
    let result = parse_mod("20% increased Attack Elemental Damage");
    assert!(!result.is_complete());
}

#[test]
fn wordings_keep_their_tags_and_flags() {
    let channel = parse_mod("Channelling Skills deal 12% increased Damage");
    assert!(matches!(
        channel.mods[0].tags.as_slice(),
        [ModTag::SkillType { neg: false, .. }]
    ));
    let recently = parse_mod("10% increased Cast Speed if you've Attacked Recently");
    assert!(matches!(
        recently.mods[0].tags.as_slice(),
        [ModTag::Condition { var, neg: false }] if var == "AttackedRecently"
    ));
    let two_handed = parse_mod("40% increased Damage with Two Handed Weapons");
    assert_eq!(
        two_handed.mods[0].flags,
        ModFlags::from_bits(ModFlags::POE2_WEAPON_2H.bits() | ModFlags::HIT.bits())
    );
}
