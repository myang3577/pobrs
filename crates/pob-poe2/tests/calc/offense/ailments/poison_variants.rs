//! Gas cloud poison, necrotic poison infinite stacking, and `fakeHitAilment` filtering
//! (`TestDebuffs_spec.lua` upstream).

use pob_core::{CalcPurpose, CalcRequest};
use serde_json::{Value, json};

use crate::common::builders::num;
use crate::common::{
    calculate_request, eval_simple, fire_spell_with_extra, gem_slot, skill_with_stat_map,
};

fn phys_fire_spell(id: &str, stat_key: Option<(&str, Value)>) -> Value {
    let mut constants = vec![
        json!({ "key": "min_phys", "value": 100.0 }),
        json!({ "key": "max_phys", "value": 100.0 }),
        json!({ "key": "min_fire", "value": 100.0 }),
        json!({ "key": "max_fire", "value": 100.0 }),
    ];
    let mut stat_map = serde_json::Map::new();
    if let Some((key, mapping)) = stat_key {
        constants.push(json!({ "key": key, "value": 1.0 }));
        stat_map.insert(key.to_owned(), mapping);
    }
    skill_with_stat_map(
        id,
        Some(1.0),
        &["Spell", "Damage", "Physical", "Fire"],
        &["spell", "hit"],
        &Value::Array(constants),
        &Value::Object(stat_map),
    )
}

/// The mapping of a stat that gives the skill Necrotic Poison.
fn necrotic_poison() -> Value {
    json!({
        "mods": [], "groups": [], "div": null, "mult": null, "value": null, "base": null,
        "skill_flag": "necroticPoison", "fake_hit_ailment": null
    })
}

fn gas_cloud_skill(id: &str) -> Value {
    phys_fire_spell(
        id,
        Some((
            "fake_gas_poison",
            json!({
                "mods": [{ "name": "PoisonChance", "mod_type": "BASE", "value": 100.0,
                           "flags": 0, "keyword_flags": 0, "tags": [] }],
                "groups": [],
                "div": null, "mult": null, "value": 100.0, "base": null,
                "skill_flag": "gasCloudPoison",
                "fake_hit_ailment": "Poison"
            }),
        )),
    )
}

#[test]
fn fake_hit_ailment_restricts_which_ailment_the_simulated_hit_inflicts() -> Result<(), String> {
    let poison_fake = gas_cloud_skill("GasCloudTest");
    let mods = r#"<Input name="enemyIsBoss" string="None"/>
        <Input name="enemyFireResist" number="0"/>
        <Input name="enemyChaosResist" number="0"/>
        <Input name="customMods" string="100% chance to Bleed on Hit&#10;100% chance to Poison on Hit"/>"#;
    let request = CalcRequest {
        purpose: CalcPurpose::Calcs,
        ..CalcRequest::default()
    };
    let out = calculate_request(
        &json!({ "skills": [poison_fake.clone()] }),
        &gem_slot("GasCloudTest", false),
        mods,
        &request,
    )?
    .output;
    assert_eq!(num(&out, "PoisonStacksMax")?, 1.0);
    assert!(num(&out, "PoisonDPS")? > 0.0);
    assert_eq!(out.number("IgniteDPS"), None);
    assert_eq!(out.number("BleedDPS"), None);
    assert_eq!(num(&out, "TotalDPS")?, 0.0);
    // Gas cloud poison omits the StackPotential breakdown (`CalcOffence.lua:5774`).
    assert!(
        out.breakdowns
            .as_ref()
            .and_then(|b| b.get("PoisonStackPotential"))
            .is_none()
    );

    // Faster cast speed does not increase gas cloud poison DPS (always 1 stack in the cloud).
    let faster = eval_simple(
        &json!([poison_fake]),
        &gem_slot("GasCloudTest", false),
        r#"<Input name="enemyIsBoss" string="None"/>
            <Input name="enemyChaosResist" number="0"/>
            <Input name="customMods" string="100% increased Cast Speed"/>"#,
    )?;
    assert!(num(&faster, "Speed")? > num(&out, "Speed")?);
    assert!((num(&faster, "PoisonDPS")? - num(&out, "PoisonDPS")?).abs() < 1e-6);

    // Default `fakeHit` without `fake_hit_ailment` allows only Ignite.
    let mut ignite_fake = phys_fire_spell("BurnFakeTest", None);
    ignite_fake["stat_sets"][0]["base_flags"] = json!(["spell", "hit", "fakeHit"]);
    let ignite_out = eval_simple(
        &json!([ignite_fake]),
        &gem_slot("BurnFakeTest", false),
        mods,
    )?;
    assert!(num(&ignite_out, "IgniteDPS")? > 0.0);
    assert_eq!(ignite_out.number("PoisonDPS"), None);
    assert_eq!(ignite_out.number("BleedDPS"), None);

    // `skill_flag: "fakeHit"` without `fake_hit_ailment` (e.g. `display_statset_no_hit_damage`)
    // blocks every ailment, including Ignite.
    let no_hit_fake = phys_fire_spell(
        "NoHitFakeTest",
        Some((
            "no_hit_damage",
            json!({
                "mods": [], "groups": [],
                "div": null, "mult": null, "value": null, "base": null,
                "skill_flag": "fakeHit",
                "fake_hit_ailment": null
            }),
        )),
    );
    let no_hit_out = eval_simple(
        &json!([no_hit_fake]),
        &gem_slot("NoHitFakeTest", false),
        mods,
    )?;
    assert_eq!(no_hit_out.number("IgniteDPS"), None);
    assert_eq!(no_hit_out.number("PoisonDPS"), None);
    assert_eq!(no_hit_out.number("BleedDPS"), None);
    Ok(())
}

#[test]
fn full_dps_tracks_best_gas_cloud_and_regular_poison_and_sums_necrotic_poison() -> Result<(), String>
{
    let gas = gas_cloud_skill("GasTest");
    let regular = phys_fire_spell("RegularPoisonTest", None);
    let necrotic = phys_fire_spell(
        "NecroticPoisonTest",
        Some(("inf_poison", necrotic_poison())),
    );
    let skills = json!([gas, regular, necrotic]);
    let config = r#"<Input name="enemyIsBoss" string="None"/>
        <Input name="enemyChaosResist" number="0"/>
        <Input name="enemyFireResist" number="0"/>
        <Input name="customMods" string="100% chance to Poison on Hit&#10;Targets can be affected by +3 of your Poisons at the same time"/>"#;

    let gas_out = eval_simple(&skills, &gem_slot("GasTest", false), config)?;
    let reg_out = eval_simple(&skills, &gem_slot("RegularPoisonTest", false), config)?;
    let nec_out = eval_simple(&skills, &gem_slot("NecroticPoisonTest", false), config)?;
    assert_eq!(num(&gas_out, "PoisonStacksMax")?, 1.0);
    assert_eq!(num(&reg_out, "PoisonStacksMax")?, 4.0);
    assert!(num(&nec_out, "PoisonStacksMax")?.is_infinite());
    assert!(num(&nec_out, "PoisonDPS")? > 0.0);

    // Full DPS with Gas Cloud (count 1) + Regular Poison (count 1) + Necrotic Poison (count 2).
    let slots = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true">
            <Gem nameSpec="GasTest" skillId="GasTest" level="1" enabled="true"/>
        </Skill>
        <Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true">
            <Gem nameSpec="RegularPoisonTest" skillId="RegularPoisonTest" level="1" enabled="true"/>
        </Skill>
        <Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true">
            <Gem nameSpec="NecroticPoisonTest" skillId="NecroticPoisonTest" level="1" count="2" enabled="true"/>
        </Skill>"#;
    let combined = eval_simple(&skills, slots, config)?;
    let expected_dot = num(&gas_out, "PoisonDPS")?
        + num(&reg_out, "PoisonDPS")?
        + 2.0 * num(&nec_out, "PoisonDPS")?
        + num(&reg_out, "IgniteDPS")?.max(num(&nec_out, "IgniteDPS")?);
    assert!(
        (num(&combined, "FullDotDPS")? - expected_dot).abs() < 1e-4,
        "got {}, expected {expected_dot}",
        num(&combined, "FullDotDPS")?
    );
    Ok(())
}

/// A skill with Necrotic Poison shows it also when its hits deal no damage that poison scales with
/// (`CalcOffence.lua:5714-5721`).
#[test]
fn necrotic_poison_without_poison_damage_still_shows_the_kind() -> Result<(), String> {
    let spell = fire_spell_with_extra(
        "FireNecroticTest",
        ("inf_poison", 1.0),
        &json!({ "inf_poison": necrotic_poison() }),
    );
    let config = r#"<Input name="customMods" string="100% chance to Poison on Hit"/>"#;
    let out = eval_simple(
        &json!([spell]),
        &gem_slot("FireNecroticTest", false),
        config,
    )?;
    assert_eq!(num(&out, "PoisonChance")?, 100.0);
    assert_eq!(out.flag("NecroticPoison"), Some(true));
    assert_eq!(out.number("PoisonDPSUnmitigated"), None);
    Ok(())
}

/// A skill that shows its average hit has no total DPS with a poison that stacks
/// (`CalcOffence.lua:6802-6818`).
#[test]
fn average_hit_with_necrotic_poison_has_no_total_dps_with_poison() -> Result<(), String> {
    let mut necrotic = phys_fire_spell(
        "AverageNecroticTest",
        Some(("inf_poison", necrotic_poison())),
    );
    let config = r#"<Input name="customMods" string="100% chance to Poison on Hit"/>"#;
    let eval = |skill: &Value| {
        eval_simple(
            &json!([skill]),
            &gem_slot("AverageNecroticTest", false),
            config,
        )
    };
    let rate = eval(&necrotic)?;
    assert!(num(&rate, "WithPoisonDPS")? > num(&rate, "TotalDPS")?);
    necrotic["stat_sets"][0]["base_mods"] = json!([crate::active_skills::skill_data(
        "showAverage",
        &json!(true)
    )]);
    let average = eval(&necrotic)?;
    assert!(num(&average, "PoisonDPS")? > 0.0);
    assert_eq!(average.number("WithPoisonDPS"), None);
    assert!(num(&average, "WithIgniteDPS")? > 0.0);
    Ok(())
}
