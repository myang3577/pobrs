//! Curse triggers (Imminent Doom, Doedre's Undoing), Plague Bearer, and Sevira's Devotion
//! (`TestTriggers_spec.lua` upstream).

use pob_core::{CalcPurpose, CalcRequest};
use serde_json::{Value, json};

use super::near;
use crate::active_skills::skill_data;
use crate::common::builders::num;
use crate::common::{calculate_request, skill_with_stat_map};
use crate::skills::skill_base_mods::base_mod;

fn support_gem(id: &str, name: &str, effect: &str, granted: &[&str]) -> Value {
    json!({
        "id": id,
        "name": name,
        "granted_effect_id": effect,
        "is_support": true,
        "natural_max_level": 1,
        "req_str": 0, "req_dex": 0, "req_int": 0,
        "additional_granted_effect_ids": granted,
        "secondary_granted_effect_id": null,
        "tags": []
    })
}

fn curse_support_effect(id: &str, mods: Value) -> Value {
    let mut s = skill_with_stat_map(id, None, &[], &[], &json!([]), &json!({}));
    s["is_support"] = json!(true);
    s["require_skill_types"] = json!(["Curse"]);
    s["stat_sets"][0]["base_mods"] = mods;
    s
}

fn triggered_fire_spell(id: &str, name: &str) -> Value {
    let mut s = skill_with_stat_map(
        id,
        Some(0.0),
        &[
            "Spell",
            "Damage",
            "Fire",
            "Triggered",
            "SkillGrantedBySupport",
        ],
        &["spell", "hit"],
        &json!([{ "key": "min_fire", "value": 100.0 }, { "key": "max_fire", "value": 100.0 }]),
        &json!({}),
    );
    s["name"] = json!(name);
    s
}

fn curse_and_doom_data(curse_mods: &[Value]) -> Value {
    let mut curse = skill_with_stat_map(
        "DespairTest",
        Some(0.5),
        &["Spell", "Curse", "AppliesCurse", "Duration", "Triggerable"],
        &["spell", "curse"],
        &json!([]),
        &json!({}),
    );
    curse["name"] = json!("Despair");
    let mut all_curse_mods = vec![
        skill_data("duration", &json!(4.0)),
        skill_data("curseDelay", &json!(1.0)),
    ];
    all_curse_mods.extend(curse_mods.iter().cloned());
    curse["stat_sets"][0]["base_mods"] = json!(all_curse_mods);

    let mut hexblast = skill_with_stat_map(
        "HexblastPlayer",
        Some(0.5),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit"],
        &json!([{ "key": "min_fire", "value": 100.0 }, { "key": "max_fire", "value": 100.0 }]),
        &json!({}),
    );
    hexblast["name"] = json!("Hexblast");

    let support_imminent = curse_support_effect("SupportImminentDoomTest", json!([]));
    let mut doom_blast = triggered_fire_spell("DoomBlastPlayerTwo", "Doom Blast");
    doom_blast["levels"][0]["cooldown"] = json!(0.15);

    let support_frog = curse_support_effect(
        "SupportDoedresUndoingTest",
        json!([
            skill_data("curseZone", &json!(true)),
            skill_data("curseZoneLimit", &json!(2.0)),
            skill_data("spellCascadesPerSide", &json!(1.0)),
        ]),
    );
    let mut frog = triggered_fire_spell("ChaosFrogExplosionPlayer", "Chaos Frog");
    frog["stat_sets"][0]["base_mods"] = json!([base_mod("ToadSpawnInterval", "BASE", 500.0)]);

    json!({
        "gems": [
            support_gem("G/ImminentDoom", "Imminent Doom", "SupportImminentDoomTest", &["DoomBlastPlayerTwo"]),
            support_gem("G/DoedresUndoing", "Doedre's Undoing", "SupportDoedresUndoingTest", &["ChaosFrogExplosionPlayer"]),
        ],
        "skills": [curse, hexblast, support_imminent, doom_blast, support_frog, frog],
    })
}

#[test]
fn imminent_doom_triggers_on_expiration_replacement_cursed_ground_and_hexblast()
-> Result<(), String> {
    let data = curse_and_doom_data(&[]);
    let slots = r#"<Skill mainActiveSkill="2" enabled="true">
            <Gem nameSpec="Despair" skillId="DespairTest" level="1" enabled="true"/>
            <Gem nameSpec="Imminent Doom" gemId="G/ImminentDoom" skillId="SupportImminentDoomTest" level="1" enabled="true"/>
        </Skill>
        <Skill mainActiveSkill="1" enabled="true">
            <Gem nameSpec="Hexblast" skillId="HexblastPlayer" level="1" enabled="true"/>
        </Skill>"#;
    let request = CalcRequest {
        purpose: CalcPurpose::Calcs,
        ..CalcRequest::default()
    };

    // Default mode: expiration -> 1 / tick-rounded 4s duration (< 2/s cast rate).
    let curse_slots = r#"<Skill mainActiveSkill="1" enabled="true">
            <Gem nameSpec="Despair" skillId="DespairTest" level="1" enabled="true"/>
        </Skill>"#;
    let curse_dur = num(
        &calculate_request(&data, curse_slots, "", &CalcRequest::default())?.output,
        "Duration",
    )?;
    let exp = calculate_request(&data, slots, "", &request)?.output;
    assert_eq!(
        exp.skill.info_message.as_deref(),
        Some("Doom Blast's Trigger: Despair")
    );
    near(num(&exp, "EffectiveSourceRate")?, 1.0 / curse_dur)?;
    assert!(exp.skill.has_flag("ChoosesDoomBlastSource"));

    // Replacement mode with 2 curse overlaps -> cast rate (2/s) * 2 = 4/s.
    let rep_cfg = r#"<Input name="doomBlastSource" string="replacement"/>
        <Input name="customMods" string="200% increased Skill Effect Duration"/>"#;
    let rep = calculate_request(&data, slots, rep_cfg, &request)?.output;
    near(num(&rep, "EffectiveSourceRate")?, 2.0)?;
    assert!(rep.skill.has_flag("UsesCurseOverlaps"));

    // Hexblast detonation: 1 / (cast_time 0.5 + max(hexblast 0.5, curseDelay)).
    let curse_delay = num(
        &calculate_request(&data, curse_slots, "", &CalcRequest::default())?.output,
        "CurseDelay",
    )?;
    let hex_cfg = r#"<Input name="doomBlastSource" string="hexblast"/>"#;
    let hex = calculate_request(&data, slots, hex_cfg, &request)?.output;
    near(
        num(&hex, "EffectiveSourceRate")?,
        1.0 / (0.5 + curse_delay.max(0.5)),
    )?;

    // Cursed Ground (`curseZone`): always triggers once per cast, ignoring expiration/overlaps.
    let zone_data = curse_and_doom_data(&[skill_data("curseZone", &json!(true))]);
    let zone = calculate_request(&zone_data, slots, "", &request)?.output;
    near(num(&zone, "EffectiveSourceRate")?, 2.0)?;
    assert!(!zone.skill.has_flag("ChoosesDoomBlastSource"));
    Ok(())
}

#[test]
fn doedres_undoing_frog_rate_uses_active_cursed_ground_areas_and_limit() -> Result<(), String> {
    let data = curse_and_doom_data(&[base_mod("SkillLimit", "BASE", 1.0)]);
    let slots = r#"<Skill mainActiveSkill="2" enabled="true">
            <Gem nameSpec="Despair" skillId="DespairTest" level="1" enabled="true"/>
            <Gem nameSpec="Doedre's Undoing" gemId="G/DoedresUndoing" skillId="SupportDoedresUndoingTest" level="1" enabled="true"/>
        </Skill>"#;
    let out = calculate_request(&data, slots, "", &CalcRequest::default())?.output;
    // Limit is 2 (curseZoneLimit) + 1 (SkillLimit) = 3; cast_rate(2) * areas(3) * duration(4) = 24
    // capped at 3; divided by 0.5s interval = 6 frogs/s.
    near(num(&out, "EffectiveSourceRate")?, 6.0)?;
    assert!(num(&out, "SkillTriggerRate")? > 0.0);
    assert!(num(&out, "TotalDPS")? > 0.0);
    Ok(())
}

fn plague_bearer_data() -> Value {
    let mut buff = skill_with_stat_map(
        "PlagueBearerPlayer",
        Some(0.0),
        &["Buff"],
        &[],
        &json!([]),
        &json!({}),
    );
    buff["name"] = json!("Plague Bearer");
    let global_buff = |name: &str, value: f64| {
        let mut m = base_mod(name, "BASE", value);
        m["tags"] = json!([{ "type": "GlobalEffect", "effectType": "Buff", "effectName": "Plague Bearer" }]);
        m
    };
    buff["stat_sets"][0]["base_mods"] = json!([
        global_buff("PlagueBearerMaxDamage", 1000.0),
        global_buff("PlagueBearerStorageRate", 10.0),
    ]);

    let mut nova = skill_with_stat_map(
        "PlagueBearerNovaPlayer",
        Some(0.5),
        &["Spell", "Damage", "Physical", "Area"],
        &["spell", "hit"],
        &json!([]),
        &json!({}),
    );
    nova["name"] = json!("Plague Nova");
    nova["stat_sets"][0]["base_mods"] = json!([skill_data("areaPerStoredPercent", &json!(0.5))]);

    let poison_skill = |id: &str, phys: f64| {
        let mut s = skill_with_stat_map(
            id,
            Some(1.0),
            &["Spell", "Damage", "Physical"],
            &["spell", "hit"],
            &json!([{ "key": "min_phys", "value": phys }, { "key": "max_phys", "value": phys }]),
            &json!({}),
        );
        s["stat_sets"][0]["base_mods"] = json!([base_mod("PoisonChance", "BASE", 100.0)]);
        s
    };
    json!({ "skills": [buff, nova, poison_skill("WeakPoison", 100.0), poison_skill("StrongPoison", 500.0)] })
}

fn skill_group(name: &str, id: &str) -> String {
    format!(
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="{name}" skillId="{id}" level="1" enabled="true"/></Skill>"#
    )
}

#[test]
fn plague_bearer_charges_from_strongest_unmitigated_poison_and_deals_unscalable_hit()
-> Result<(), String> {
    let data = plague_bearer_data();
    let request = CalcRequest {
        purpose: CalcPurpose::Calcs,
        ..CalcRequest::default()
    };
    let plague_groups = format!(
        "{}{}",
        skill_group("Plague Nova", "PlagueBearerNovaPlayer"),
        skill_group("Plague Bearer", "PlagueBearerPlayer")
    );
    let alone = calculate_request(&data, &plague_groups, "", &request)?.output;
    assert_eq!(num(&alone, "PlagueBearerStored")?, 0.0);
    assert_eq!(num(&alone, "Speed")?, 0.0);
    assert_eq!(num(&alone, "TotalDPS")?, 0.0);
    assert_eq!(
        alone.skill.info_message.as_deref(),
        Some("No active poison source for Plague Bearer")
    );

    let strong_out = calculate_request(
        &data,
        &skill_group("StrongPoison", "StrongPoison"),
        r#"<Input name="enemyChaosResist" number="50"/>"#,
        &request,
    )?
    .output;
    let unmitigated = num(&strong_out, "PoisonDPSUnmitigated")?;
    assert!(unmitigated > num(&strong_out, "PoisonDPS")?);

    let both_slots = format!(
        "{plague_groups}{}{}",
        skill_group("WeakPoison", "WeakPoison"),
        skill_group("StrongPoison", "StrongPoison")
    );
    let charged = calculate_request(
        &data,
        &both_slots,
        r#"<Input name="enemyChaosResist" number="50"/>
        <Input name="enemyArmour" number="0"/>
        <Input name="customMods" string="100% more Damage"/>"#,
        &request,
    )?
    .output;
    assert_eq!(
        charged.skill.info_message.as_deref(),
        Some("Plague Bearer source: StrongPoison")
    );
    near(num(&charged, "PlagueBearerStored")?, 1000.0)?;
    near(num(&charged, "PhysicalStoredHitMin")?, 1000.0)?;
    near(num(&charged, "PhysicalStoredCritMax")?, 1000.0)?;
    let storage = num(&charged, "PlagueBearerStorage")?;
    assert!(storage > unmitigated * 0.1);
    near(num(&charged, "Speed")?, (storage / 1000.0).min(2.0))?;
    let bd = charged.breakdowns.as_ref().ok_or("missing breakdowns")?;
    assert!(bd.get("PlagueBearerStorage").is_some());
    assert!(bd.get("PlagueBearerChargeTime").is_some());
    assert!(bd.get("Speed").is_some());
    assert_eq!(
        bd.get("Physical").map(|b| b.lines[0].clone()),
        Some("1,000 to 1,000 ^8(unscalable hit damage)".to_owned())
    );
    Ok(())
}
