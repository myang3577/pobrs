//! Socketed effects, flask recovery, recoup, and on-kill wordings.

use crate::common::builders::life_flask;
use crate::common::builders::tree_and_constants;
use crate::common::builders::{buff_tag, eval_fixture, mod_json, num, stat_buff_skill};
use crate::common::{eval_build, gem_slot};
use crate::items::augments::charms_and_runes::{eval_wand_with, fire};
use pob_poe2::mod_parser::parse_mod;
use serde_json::{Value, json};

fn soul_core() -> Value {
    json!({
        "name": "Test Soul Core",
        "slots": [{ "can_socket_in_unique_items": true, "can_socket_in_jewellery": true, "can_socket_in_chakra_slots": true, "req_level": 1, "slot": "wand", "kind": "SoulCore", "lines": ["+10% to Cold Resistance"],
                    "bonded": [] }]
    })
}

fn wand(runes: &[&str], rune_lines: &str, effect_line: &str) -> String {
    let fields = runes
        .iter()
        .map(|r| {
            format!(
                "Rune: {r}
"
            )
        })
        .collect::<Vec<_>>()
        .concat();
    format!(
        "Rarity: UNIQUE\nRune Wand\nWithered Wand\nSockets: S S S\n{fields}LevelReq: 1\nImplicits: 1\n{rune_lines}{effect_line}"
    )
}

#[test]
fn socketed_effect_is_scoped_by_augment_kind() -> Result<(), String> {
    let runes = ["Perfect Mind Rune", "Test Soul Core"];
    let eval = |effect: &str| {
        eval_wand_with(&wand(&runes, "", effect), &[soul_core()])
            .and_then(|out| Ok((fire(&out)?, num(&out, "ColdResistTotal")?)))
    };
    let (fire_base, cold_base) = eval("")?;
    // The soul core effect leaves the rune line alone.
    let (fire_soul, cold_soul) = eval("100% increased effect of Socketed Soul Cores")?;
    assert_eq!(fire_soul, fire_base);
    assert_eq!(cold_soul, cold_base + 10.0);
    // The rune effect leaves the soul core line alone.
    let (fire_rune, cold_rune) = eval("100% increased effect of Socketed Runes")?;
    assert_eq!(fire_rune, fire_base + 10.0);
    assert_eq!(cold_rune, cold_base);
    // The general effect scales both.
    let (fire_all, cold_all) = eval("100% increased effect of Socketed Augment Items")?;
    assert_eq!((fire_all, cold_all), (fire_base + 10.0, cold_base + 10.0));
    // Upstream does not parse the in-game wording `effect of Socketed Items`, so it scales nothing.
    let (fire_game, cold_game) = eval("100% increased effect of Socketed Items")?;
    assert_eq!((fire_game, cold_game), (fire_base, cold_base));
    Ok(())
}

#[test]
fn disabled_rune_line_stays_disabled_after_rebuild() -> Result<(), String> {
    let runes = ["Perfect Mind Rune"; 2];
    let line = |flags: &str| format!("{flags}+20% to Fire Resistance\n");
    let enabled = eval_wand_with(&wand(&runes, &line("{rune}"), ""), &[])?;
    let disabled = eval_wand_with(&wand(&runes, &line("{rune}{disabled}"), ""), &[])?;
    assert_eq!(fire(&enabled)?, fire(&disabled)? + 20.0);
    Ok(())
}

fn life_flask_items() -> String {
    "<Items activeItemSet=\"1\">\
     <Item id=\"1\">Rarity: UNIQUE\nTest Flask\nUltimate Life Flask\nQuality: 0\nLife Flask Effects are not removed when Unreserved Life is Filled</Item>\
     <ItemSet id=\"1\"><Slot name=\"Flask 1\" itemId=\"1\" active=\"true\"/></ItemSet></Items>"
        .to_owned()
}

fn life_flask_base() -> Value {
    json!([life_flask()])
}

fn custom(line: &str) -> String {
    format!(r#"<CustomModifierBlock title="T" enabled="true">{line}</CustomModifierBlock>"#)
}

#[test]
fn flask_recovery_respects_cannot_recover_life_outside_leech() -> Result<(), String> {
    let eval = |config: &str| {
        eval_build(
            &json!([]),
            &life_flask_base(),
            &life_flask_items(),
            "",
            config,
        )
        .and_then(|out| num(&out, "LifeRecovery"))
    };
    assert!(eval("")? > 0.0);
    let blocked = eval(&custom("Cannot recover Life other than from Leech"))?;
    assert_eq!(blocked, 0.0);
    Ok(())
}

#[test]
fn flask_recovery_rate_ignores_skill_buffs() -> Result<(), String> {
    let mods = json!([mod_json(
        "FlaskRecoveryRate",
        "INC",
        &json!(100.0),
        &buff_tag("RateBuff")
    )]);
    let (tree, constants) = tree_and_constants(&[("flask_rate", mods)])?;
    let buff = stat_buff_skill(
        "RateBuff",
        "flask_rate",
        &constants.skill_stat_map["flask_rate"],
    );
    let eval = |skills: &str| {
        eval_fixture(
            &tree,
            &constants,
            (&json!([]), &life_flask_base(), &json!([buff])),
            &life_flask_items(),
            skills,
            "",
        )
        .and_then(|out| num(&out, "LifeRecovery"))
    };
    // Upstream reads the recovery rate before skill buffs, so the buff changes nothing.
    assert_eq!(eval(&gem_slot("RateBuff", true))?, eval("")?);
    Ok(())
}

#[test]
fn recoup_outputs_exist_without_finite_hits() -> Result<(), String> {
    let config = format!(
        "{}{}",
        custom("20% of Damage taken Recouped as Life"),
        r#"<Input name="enemyPhysicalDamage" number="0"/>
           <Input name="enemyFireDamage" number="0"/>
           <Input name="enemyColdDamage" number="0"/>
           <Input name="enemyLightningDamage" number="0"/>
           <Input name="enemyChaosDamage" number="0"/>"#
    );
    let out = eval_build(&json!([]), &json!([]), "", "", &config)?;
    // Enemies that deal no damage never kill the player, so the hits to die are infinite.
    assert_eq!(out.number("TotalNumberOfHits"), Some(f64::INFINITY));
    assert_eq!(num(&out, "TotalLifeRecoupRecovery")?, 0.0);
    Ok(())
}

#[test]
fn ailment_names_do_not_always_beat_main_names() {
    // The main table matches earlier in the line, so it wins over the later ailment phrase.
    let result = parse_mod("10% increased Ailment Threshold with chill effect");
    assert_eq!(
        result.mods.first().map(|m| m.name.as_str()),
        Some("AilmentThreshold")
    );
}

#[test]
fn percent_of_resource_on_kill_lines_parse() -> Result<(), String> {
    use pob_core::mod_db::ModTag;
    for (line, name, value) in [
        ("Recover 3% of maximum Mana on Kill", "ManaOnKill", 3.0),
        ("Recover 2% of Life on Kill", "LifeOnKill", 2.0),
        (
            "Recover 4% of Energy Shield on Kill",
            "EnergyShieldOnKill",
            4.0,
        ),
        ("Lose 5% of Mana on Kill", "ManaOnKill", 5.0),
    ] {
        let result = parse_mod(line);
        assert_eq!(result.unparsed_remainder, None, "line: {line}");
        let m = result
            .mods
            .first()
            .ok_or_else(|| format!("no mod for {line}"))?;
        assert_eq!(m.name, name, "line: {line}");
        let sign = if line.starts_with("Lose") { -1.0 } else { 1.0 };
        assert_eq!(m.value.as_number(), Some(sign));
        assert!(
            m.tags
                .iter()
                .any(|t| matches!(t, ModTag::PercentStat(p) if p.percent == Some(value))),
            "line: {line}"
        );
    }
    Ok(())
}

#[test]
fn on_kill_maximum_prefix_follows_upstream_forms() -> Result<(), String> {
    // Arvil's Wheel: upstream falls through to `Mana BASE -1 {Condition KilledRecently}`.
    let wheel = parse_mod("Lose 1% of maximum Mana on Kill");
    assert!(wheel.mods.iter().all(|m| m.name != "ManaOnKill"));
    let first = wheel.mods.first().ok_or("no mod for Arvil's Wheel line")?;
    assert_eq!(first.name, "Mana");
    assert_eq!(first.value.as_number(), Some(-1.0));
    for line in [
        "Recover 4% of maximum Energy Shield on Kill",
        "Lose 4% of maximum Energy Shield on Kill",
        "Recover 1.5% of Life on Kill",
    ] {
        assert!(
            parse_mod(line)
                .mods
                .iter()
                .all(|m| !m.name.ends_with("OnKill")),
            "line: {line}"
        );
    }
    for (line, name) in [
        ("Lose 2% of maximum Life on Kill", "LifeOnKill"),
        ("Recover 3% of maximum Life on Kill", "LifeOnKill"),
        ("Recover 3% of maximum Mana on Kill", "ManaOnKill"),
    ] {
        let result = parse_mod(line);
        assert_eq!(result.mods.first().map(|m| m.name.as_str()), Some(name));
    }
    Ok(())
}

#[test]
fn cannot_recover_life_outside_leech_line_parses() {
    let result = parse_mod("Cannot recover Life other than from Leech");
    assert_eq!(result.unparsed_remainder, None);
    for flag in ["CannotRecoverLifeOutsideLeech", "NoLifeRegen"] {
        assert!(result.mods.iter().any(|m| m.name == flag), "missing {flag}");
    }
}
