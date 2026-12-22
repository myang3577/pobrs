//! Fixtures for support-gem trigger tests (`Mana Flare`, `Fan the Flames`, `Lundara's Gale`, and
//! `Bone Shrapnel`).

use crate::calculate_build;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

use super::{skill_data, with_level};
use crate::common::builders::{mod_json, tree_and_constants, weapon_base};
use crate::common::skill_def;

fn skill_named(
    id: &str,
    name: &str,
    cast_time: Option<f64>,
    types: &[&str],
    flags: &[&str],
    constants: &Value,
) -> Value {
    let mut def = skill_def(id, cast_time, types, flags, constants);
    def["name"] = json!(name);
    def
}

fn support_gem(id: &str, name: &str, granted: &str, additional: &[&str]) -> Value {
    json!({
        "id": format!("G/{id}"),
        "name": name,
        "granted_effect_id": granted,
        "secondary_granted_effect_id": null,
        "additional_granted_effect_ids": additional,
        "tags": ["support"],
        "gem_family": null,
        "req_str": 0, "req_dex": 0, "req_int": 0,
        "natural_max_level": 1,
        "is_support": true
    })
}

fn triggered_skill_mod(inner: &Value) -> Value {
    json!([mod_json(
        "TriggeredSkillMod",
        "LIST",
        &json!({ "mod": inner }),
        &json!([])
    )])
}

pub(super) fn trigger_constants()
-> Result<(pob_data_gen::tree::PassiveTreeData, Poe2Constants), String> {
    let (tree, mut constants) = tree_and_constants(&[
        (
            "mana_flare_on_crit",
            triggered_skill_mod(&mod_json(
                "TriggerOnCrit",
                "FLAG",
                &json!(true),
                &json!([{ "type": "SkillName", "skillName": "Mana Flare" }]),
            )),
        ),
        (
            "fan_the_flames_on_hit_ignited",
            triggered_skill_mod(&mod_json(
                "TriggerChance",
                "BASE",
                &Value::Null,
                &json!([
                    { "type": "SkillName", "skillName": "Fan the Flames" },
                    { "type": "ActorCondition", "actor": "enemy", "var": "Ignited" }
                ]),
            )),
        ),
        (
            "bone_shrapnel_on_armour_broken",
            json!([mod_json(
                "TriggerChance",
                "BASE",
                &Value::Null,
                &json!([{ "type": "ActorCondition", "actor": "enemy", "var": "ArmourBroken" }]),
            )]),
        ),
        ("twister_hit_interval_ms", skill_data("hitTimeOverride")),
    ])?;
    if let Some(entry) = constants
        .skill_stat_map
        .get_mut("fan_the_flames_on_hit_ignited")
    {
        entry.value = Some(100.0);
    }
    if let Some(entry) = constants.skill_stat_map.get_mut("twister_hit_interval_ms") {
        entry.div = Some(1000.0);
    }
    let mana_consumed = serde_json::from_value(json!({
        "mods": [
            mod_json(
                "FireMin",
                "BASE",
                &Value::Null,
                &json!([{ "type": "PercentStat", "stat": "Mana", "percentVar": "CurrentManaPercentage" }]),
            ),
            mod_json(
                "FireMax",
                "BASE",
                &Value::Null,
                &json!([{ "type": "PercentStat", "stat": "Mana", "percentVar": "CurrentManaPercentage" }]),
            ),
        ],
        "groups": [],
        "div": 100.0, "mult": null, "value": null, "base": null, "skill_flag": null
    }))
    .map_err(|e| e.to_string())?;
    constants
        .skill_stat_map
        .insert("mana_flare_pct_mana".to_owned(), mana_consumed);
    Ok((tree, constants))
}

fn source_skills() -> Vec<Value> {
    let spark = with_level(
        skill_named(
            "SparkPlayer",
            "Spark",
            Some(0.7),
            &["Spell", "Damage", "Projectile", "Lightning"],
            &["spell", "hit", "projectile"],
            &json!([{ "key": "min_fire", "value": 20.0 }, { "key": "max_fire", "value": 20.0 }]),
        ),
        "crit_chance",
        10.0,
    );
    let wind_blast = skill_named(
        "WindBlastPlayer",
        "Wind Blast",
        None,
        &["Attack", "Damage", "Area", "Wind"],
        &["attack", "hit", "area"],
        &json!([]),
    );
    let tornado = skill_named(
        "TornadoPlayer",
        "Tornado",
        Some(1.0),
        &["Spell", "Damage", "Duration"],
        &["spell", "hit", "duration"],
        &json!([{ "key": "min_fire", "value": 20.0 }, { "key": "max_fire", "value": 20.0 }]),
    );
    vec![spark, wind_blast, tornado]
}

fn mana_flare_skills() -> Vec<Value> {
    let mut support = skill_named(
        "SupportManaFlarePlayer",
        "Mana Flare",
        None,
        &[],
        &[],
        &json!([{ "key": "mana_flare_on_crit", "value": 1.0 }]),
    );
    support["is_support"] = json!(true);
    support["require_skill_types"] = json!(["Damage"]);
    support["exclude_skill_types"] = json!(["Triggered", "SkillGrantedBySupport"]);
    let current_mana_mod = mod_json(
        "SkillData",
        "LIST",
        &json!({ "key": "currentManaPercentage", "value": true }),
        &json!([]),
    );
    let mut spell = with_level(
        skill_named(
            "TriggeredManaFlarePlayer",
            "Mana Flare (<<support_context_spell>>)",
            Some(0.0),
            &[
                "Spell",
                "Damage",
                "Area",
                "Cooldown",
                "InbuiltTrigger",
                "Triggered",
            ],
            &["spell", "area"],
            &json!([{ "key": "mana_flare_pct_mana", "value": 25.0 }]),
        ),
        "cooldown",
        1.0,
    );
    spell["stat_sets"][0]["base_mods"] = json!([current_mana_mod]);
    let mut attack = with_level(
        skill_named(
            "TriggeredManaFlareAttackPlayer",
            "Mana Flare(<<support_context_attack>>)",
            Some(0.0),
            &[
                "Attack",
                "NonWeaponAttack",
                "Damage",
                "Area",
                "Cooldown",
                "InbuiltTrigger",
                "Triggered",
            ],
            &["nonWeaponAttack", "area"],
            &json!([{ "key": "mana_flare_pct_mana", "value": 25.0 }]),
        ),
        "cooldown",
        1.0,
    );
    attack["stat_sets"][0]["base_mods"] = json!([current_mana_mod]);
    vec![support, spell, attack]
}

fn fan_the_flames_skills() -> Vec<Value> {
    let mut fan_support = skill_named(
        "SupportFanTheFlamesPlayer",
        "Fan The Flames I",
        None,
        &[],
        &[],
        &json!([{ "key": "fan_the_flames_on_hit_ignited", "value": 1.0 }]),
    );
    fan_support["is_support"] = json!(true);
    fan_support["require_skill_types"] = json!(["Attack", "Damage", "OR", "Wind", "AND"]);
    let fan_attack = skill_named(
        "TriggeredFanTheFlamesPlayer",
        "Fan the Flames (<<support_context_attack>>)",
        Some(0.0),
        &[
            "Attack",
            "NonWeaponAttack",
            "Damage",
            "Area",
            "Fire",
            "InbuiltTrigger",
            "Triggered",
        ],
        &["nonWeaponAttack", "area"],
        &json!([{ "key": "min_fire", "value": 40.0 }, { "key": "max_fire", "value": 40.0 }]),
    );
    let fan_spell = skill_named(
        "TriggeredFanTheFlamesSpellPlayerTwo",
        "Fan the Flames (<<support_context_spell>>)",
        Some(0.0),
        &[
            "Spell",
            "Damage",
            "Area",
            "Fire",
            "InbuiltTrigger",
            "Triggered",
        ],
        &["spell", "area"],
        &json!([{ "key": "min_fire", "value": 40.0 }, { "key": "max_fire", "value": 40.0 }]),
    );
    vec![fan_support, fan_attack, fan_spell]
}

fn gale_and_bone_skills() -> Vec<Value> {
    let mut gale_support = skill_named(
        "SupportLundarasGalePlayer",
        "Lundara's Gale",
        None,
        &[],
        &[],
        &json!([]),
    );
    gale_support["is_support"] = json!(true);
    gale_support["require_skill_types"] = json!(["Spell"]);
    let gale = skill_named(
        "TriggeredLundarasGalePlayer",
        "Gale",
        Some(0.0),
        &[
            "Spell",
            "Damage",
            "Area",
            "Duration",
            "Projectile",
            "Wind",
            "InbuiltTrigger",
            "Triggered",
            "SkillGrantedBySupport",
        ],
        &["spell", "area", "duration", "projectile"],
        &json!([
            { "key": "twister_hit_interval_ms", "value": 250.0 },
            { "key": "min_fire", "value": 15.0 },
            { "key": "max_fire", "value": 15.0 }
        ]),
    );
    let mut bone_support = skill_named(
        "SupportBoneShrapnelPlayer",
        "Bone Shrapnel",
        None,
        &[],
        &[],
        &json!([]),
    );
    bone_support["is_support"] = json!(true);
    bone_support["require_skill_types"] = json!(["Damage"]);
    bone_support["exclude_skill_types"] = json!(["SkillGrantedBySupport"]);
    let bone_shrapnel = skill_named(
        "TriggeredBoneShrapnelPlayer",
        "Bone Shrapnel Explosion",
        Some(0.0),
        &[
            "Spell",
            "Damage",
            "Area",
            "InbuiltTrigger",
            "Triggered",
            "SkillGrantedBySupport",
        ],
        &["hit", "area"],
        &json!([
            { "key": "bone_shrapnel_on_armour_broken", "value": 100.0 },
            { "key": "min_fire", "value": 30.0 },
            { "key": "max_fire", "value": 30.0 }
        ]),
    );
    vec![gale_support, gale, bone_support, bone_shrapnel]
}

fn current_mana_config_option() -> Value {
    json!({
        "name": "Skill Options",
        "headings": [],
        "options": [{
            "id": "4",
            "name": "multiplierCurrentManaPercentage",
            "label": "Current Mana %:",
            "kind": "count",
            "default": 100,
            "choices": [],
            "visibility": [{ "kind": "ifSkillData", "values": ["currentManaPercentage"] }],
            "implies": [],
            "effects": [{
                "enemy": false,
                "source": "Config",
                "requires": null,
                "replaces": false,
                "amount": {
                    "input": "multiplierCurrentManaPercentage",
                    "max": 100, "offset": 0, "scale": 1
                },
                "modifier": {
                    "name": "Multiplier:CurrentManaPercentage",
                    "mod_type": "BASE",
                    "value": null,
                    "flags": 0,
                    "keyword_flags": 0,
                    "tags": []
                }
            }],
            "has_apply": true,
            "hide_if_invalid": false,
            "show_all": "everywhere",
            "zero_applies": false
        }]
    })
}

pub(super) fn support_game_data() -> Result<GameDataBundle, String> {
    let mut skills = source_skills();
    skills.extend(mana_flare_skills());
    skills.extend(fan_the_flames_skills());
    skills.extend(gale_and_bone_skills());
    let gems = json!([
        support_gem(
            "ManaFlare",
            "Mana Flare",
            "SupportManaFlarePlayer",
            &["TriggeredManaFlarePlayer", "TriggeredManaFlareAttackPlayer"],
        ),
        support_gem(
            "FanTheFlames",
            "Fan The Flames I",
            "SupportFanTheFlamesPlayer",
            &[
                "TriggeredFanTheFlamesPlayer",
                "TriggeredFanTheFlamesSpellPlayerTwo",
            ],
        ),
        support_gem(
            "LundarasGale",
            "Lundara's Gale",
            "SupportLundarasGalePlayer",
            &["TriggeredLundarasGalePlayer"],
        ),
        support_gem(
            "BoneShrapnel",
            "Bone Shrapnel",
            "SupportBoneShrapnelPlayer",
            &["TriggeredBoneShrapnelPlayer"],
        ),
    ]);
    let bases = json!([weapon_base(
        "Wrapped Quarterstaff",
        "Staff",
        20.0,
        10.0,
        1.4,
        None
    )]);
    let mut bundle_json = pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "t", "gems": gems, "bases": bases, "skills": skills
    }));
    if let Some(sections) = bundle_json["config_options"].as_array_mut() {
        sections.push(current_mana_config_option());
    }
    serde_json::from_value(bundle_json).map_err(|e| e.to_string())
}

pub(super) fn eval_support_group(
    group_xml: &str,
    with_staff: bool,
    config: &str,
) -> Result<(CalcOutput, GameDataBundle, BuildDocument), String> {
    let (tree, constants) = trigger_constants()?;
    let data = support_game_data()?;
    let items = if with_staff {
        "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nWrapped Quarterstaff</Item>\
         <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/></ItemSet></Items>"
    } else {
        ""
    };
    let xml = format!(
        r#"<PathOfBuilding2><Build level="1" className="Sorceress" mainSocketGroup="1"/>
        <Tree activeSpec="1"><Spec classId="7" nodes=""/></Tree>
        {items}<Skills activeSkillSet="1"><SkillSet id="1">{group_xml}</SkillSet></Skills>
        <Config activeConfigSet="1"><ConfigSet id="1">{config}</ConfigSet></Config></PathOfBuilding2>"#
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    let out = calculate_build(&doc, &tree, &data, &constants).output;
    Ok((out, data, doc))
}
