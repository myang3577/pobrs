//! Instant leech, dual-wield speed, crit, and parser wordings of the offence outputs.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag};
use pob_poe2::mod_parser::parse_mod;
use serde_json::json;

use crate::common::builders::{
    DUAL_MACE_ITEMS, eval_fixture, mapped_skill, mod_json, num, tree_and_constants, weapon_base,
};
use crate::common::{eval_build, gem_slot};

#[test]
fn instant_es_leech_clamp_and_pre_crit_mult() -> Result<(), String> {
    let empty = json!([]);
    let mods = json!([
        mod_json(
            "ManaLeechRecoversEnergyShield",
            "FLAG",
            &json!(true),
            &empty
        ),
        mod_json("InstantEnergyShieldLeech", "BASE", &json!(100.0), &empty),
        mod_json("InstantManaLeech", "BASE", &json!(100.0), &empty),
        mod_json(
            "EnergyShieldLeechBasedOnPhysicalDamage",
            "FLAG",
            &json!(true),
            &empty
        ),
        mod_json(
            "PhysicalDamageEnergyShieldLeech",
            "BASE",
            &json!(10.0),
            &empty
        ),
        mod_json("BifurcateCrit", "FLAG", &json!(true), &empty)
    ]);
    let (tree, constants) = tree_and_constants(&[("leech_and_crit", mods)])?;
    let spell = json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": "LeechSpell", "name": "LeechSpell", "is_support": false, "cast_time": 1.0,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": ["Spell", "Damage", "Physical"], "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{ "stat_interpolation": [], "level": 1, "level_requirement": 1, "crit_chance": 50.0, "cost": {}, "reservation": {} }],
        "stat_sets": [{
            "label": null, "base_flags": ["spell", "hit"], "stat_keys": [],
            "constant_stats": [
                { "key": "min_phys", "value": 100.0 },
                { "key": "max_phys", "value": 100.0 },
                { "key": "leech_and_crit", "value": 1.0 }
            ],
            "stat_map": { "leech_and_crit": constants.skill_stat_map["leech_and_crit"] },
            "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
        }]
    });
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([spell])),
        "",
        &gem_slot("LeechSpell", false),
        r#"<CustomModifierBlock title="T" enabled="true">+100 to maximum Energy Shield</CustomModifierBlock>
           <Input name="enemyCritMultiplier" number="50"/>"#,
    )?;
    // Instant ES proportion is clamped to 1.0 (not 2.0), so duration and instances stay >= 0.
    assert_eq!(num(&out, "EnergyShieldLeechInstantProportion")?, 1.0);
    assert_eq!(num(&out, "EnergyShieldLeechDuration")?, 0.0);
    assert_eq!(num(&out, "EnergyShieldLeechInstances")?, 0.0);
    assert!(num(&out, "EnergyShieldLeechRateTotal")? > 0.0);
    // PreEffectiveCritMultiplier is captured before BifurcateCrit (2.0);
    // CritMultiplier includes the bifurcation bonus (> 2.0).
    assert!((num(&out, "PreEffectiveCritMultiplier")? - 2.0).abs() < 1e-6);
    assert!(num(&out, "CritMultiplier")? > 2.0);
    Ok(())
}

#[test]
fn dual_wield_speed_crit_condition_and_never_crit_omits_pre_mult() -> Result<(), String> {
    let empty = json!([]);
    let cond = json!([{ "type": "Condition", "var": "CriticalStrike", "neg": false }]);
    let mods = json!([mod_json(
        "PhysicalDamageLifeLeech",
        "BASE",
        &json!(10.0),
        &cond
    )]);
    let (tree, constants) = tree_and_constants(&[("crit_leech_cond", mods)])?;
    // Conditional CriticalStrike leech must apply on the crit pass (non-zero leech rate).
    let atk = mapped_skill(
        "DualAtk",
        None,
        &["Attack", "Melee"],
        &["attack", "hit", "melee"],
        &json!([{ "key": "crit_leech_cond", "value": 1.0 }]),
        &json!({ "crit_leech_cond": constants.skill_stat_map["crit_leech_cond"] }),
    );
    let bases = json!([
        weapon_base("Slow Mace", "One Hand Mace", 50.0, 50.0, 1.0, None),
        weapon_base("Fast Mace", "One Hand Mace", 50.0, 50.0, 3.0, None)
    ]);
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &bases, &json!([atk])),
        DUAL_MACE_ITEMS,
        &gem_slot("DualAtk", false),
        "",
    )?;
    // Conditional CriticalStrike leech must apply on the crit pass.
    assert!(num(&out, "LifeLeechRateTotal")? > 0.0);
    assert!((num(&out, "Speed")? - 1.5).abs() < 1e-6);

    let nc = eval_build(
        &json!([]),
        &json!([]),
        "",
        "",
        r#"<CustomModifierBlock title="T" enabled="true">Your hits can't be Evaded
Never deal Critical Strikes</CustomModifierBlock>"#,
    )?;
    assert_eq!(nc.number("PreEffectiveCritMultiplier"), None);
    Ok(())
}

#[test]
fn leech_gain_and_gem_level_wordings_parse() {
    let hit_gain = parse_mod("Gain 12 Life per Enemy Hit");
    assert_eq!(hit_gain.mods.len(), 1);
    assert_eq!(hit_gain.mods[0].name, "LifeOnHit");
    assert!(hit_gain.mods[0].flags.contains(ModFlags::HIT));

    let kill_gain = parse_mod("Gain 12 Life per Enemy Killed");
    assert_eq!(kill_gain.mods[0].name, "LifeOnKill");
    assert!(!kill_gain.mods[0].flags.contains(ModFlags::HIT));

    let ele = parse_mod("Leech 5% of Elemental Damage as Life");
    assert_eq!(ele.mods[0].name, "ElementalDamageLifeLeech");
    assert_eq!(ele.mods[0].value.as_number(), Some(5.0));

    let atk = parse_mod("Leech 5% of Attack Damage as Mana");
    assert_eq!(atk.mods[0].name, "AttackDamageManaLeech");

    let physical = parse_mod("Leeches 3.5% of Physical Damage as Life");
    assert_eq!(physical.mods[0].name, "PhysicalDamageLifeLeech");
    assert_eq!(physical.mods[0].value.as_number(), Some(3.5));
    assert!(physical.mods[0].flags.contains(ModFlags::ATTACK));

    let inst_life = parse_mod("Life Leech is Instant");
    assert_eq!(inst_life.mods.len(), 1);
    assert_eq!(inst_life.mods[0].name, "InstantLifeLeech");

    let all = parse_mod("+2 to Level of all Skills");
    assert_eq!(all.mods[0].name, "GemLevel");
    assert_eq!(all.mods[0].value.as_number(), Some(2.0));
    assert_eq!(all.mods[0].tags, [] as [ModTag; 0]);

    let neg = parse_mod("-1 to Level of all Skills");
    assert_eq!(neg.mods[0].value.as_number(), Some(-1.0));

    let proj_only = parse_mod("+1 to Level of all Projectile Skills");
    let phys_proj = parse_mod("+3 to Level of all Physical Projectile Skills");
    assert_eq!(phys_proj.mods[0].keyword_flags, KeywordFlags::PHYSICAL);
    assert_eq!(phys_proj.mods[0].tags, proj_only.mods[0].tags);
    assert!(matches!(
        phys_proj.mods[0].tags.as_slice(),
        [ModTag::SkillType { neg: false, .. }]
    ));
}

#[test]
fn buff_gem_level_hit_gating_enemy_resv_and_level_clamp() -> Result<(), String> {
    let empty = json!([]);
    let debuff_tag = json!([{ "type": "GlobalEffect", "effectType": "Debuff", "effectName": "R" }]);
    let mut spell_mod = mod_json("LifeReservationPercent", "BASE", &json!(20.0), &debuff_tag);
    spell_mod["flags"] = json!(2);
    let (tree, constants) = tree_and_constants(&[("enemy_resv_spell", json!([spell_mod]))])?;

    // Active Buff skill (Warcry) with level 15 between [1, 20] clamps via level_def.
    let warcry = json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": "TestCry", "name": "TestCry", "is_support": false, "cast_time": 0.5,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": ["Buff", "Warcry", "Area"], "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [],
        "levels": [
            { "stat_interpolation": [], "level": 1, "level_requirement": 1, "cost": { "Mana": 15.0 }, "reservation": {} },
            { "stat_interpolation": [], "level": 20, "level_requirement": 70, "cost": { "Mana": 30.0 }, "reservation": {} }
        ],
        "stat_sets": [{
            "label": null, "base_flags": ["spell"], "stat_keys": [],
            "constant_stats": [], "stat_map": {},
            "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
        }]
    });
    // Pure DoT skill without `hit` flag deals 0 hit damage and 0 hit leech/on-hit.
    // Its spell-flagged enemy LifeReservationPercent debuff is ignored by EvalConfig::default().
    let pure_dot = mapped_skill(
        "PureDot",
        Some(1.0),
        &["Spell", "Duration", "Fire"],
        &["spell"],
        &json!([
            { "key": "min_fire", "value": 100.0 },
            { "key": "max_fire", "value": 100.0 },
            { "key": "fire_dot", "value": 50.0 },
            { "key": "enemy_resv_spell", "value": 1.0 }
        ]),
        &json!({ "enemy_resv_spell": constants.skill_stat_map["enemy_resv_spell"] }),
    );
    let gems = json!([{
        "additional_granted_effect_ids": [],
        "id": "G_Cry", "name": "TestCry", "granted_effect_id": "TestCry",
        "secondary_granted_effect_id": null, "tags": [],
        "req_str": 0, "req_dex": 0, "req_int": 0,
        "natural_max_level": 20, "is_support": false
    }]);
    let skills = json!([warcry, pure_dot]);

    let out1 = eval_fixture(
        &tree,
        &constants,
        (&gems, &empty, &skills),
        "",
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem gemId="G_Cry" nameSpec="TestCry" skillId="TestCry" level="15" quality="12" enabled="true"/></Skill>"#,
        "",
    )?;
    assert_eq!(out1.flag("GemHasLevel"), Some(true));
    assert_eq!(num(&out1, "GemLevel")?, 15.0);
    assert_eq!(num(&out1, "GemQuality")?, 12.0);
    assert_eq!(num(&out1, "ManaCost")?, 15.0);

    let out2 = eval_fixture(
        &tree,
        &constants,
        (&gems, &empty, &skills),
        "",
        &gem_slot("PureDot", false),
        r#"<CustomModifierBlock title="T" enabled="true">Leech 10% of Fire Damage as Life
Gain 20 Life per Enemy Hit</CustomModifierBlock>"#,
    )?;
    assert_eq!(num(&out2, "AverageHit")?, 0.0);
    assert_eq!(num(&out2, "LifeLeechRateTotal")?, 0.0);
    assert_eq!(num(&out2, "LifeOnHit")?, 0.0);
    assert!(num(&out2, "TotalDot")? > 0.0);
    assert!((num(&out2, "CombinedDPS")? - num(&out2, "TotalDot")?).abs() < 1e-6);
    Ok(())
}

/// A 100-damage physical hit spell with default stat mapping.
fn phys_spell(id: &str) -> serde_json::Value {
    mapped_skill(
        id,
        Some(1.0),
        &["Spell", "Damage", "Physical"],
        &["spell", "hit"],
        &json!([
            { "key": "min_phys", "value": 100.0 },
            { "key": "max_phys", "value": 100.0 }
        ]),
        &json!({}),
    )
}

/// Evaluates a spell whose skill level row has `row_key` set to `skill_value` and whose stat set
/// level row has `stat_set_value`. Returns the output `output_key`.
fn spell_with_row_override(
    (row_key, output_key): (&str, &str),
    skill_value: f64,
    stat_set_value: Option<f64>,
) -> Result<f64, String> {
    let empty = json!([]);
    let (tree, constants) = tree_and_constants(&[])?;
    let mut spell = phys_spell("StatSetRow");
    spell["levels"][0][row_key] = json!(skill_value);
    if let Some(value) = stat_set_value {
        spell["stat_sets"][0]["levels"][0][row_key] = json!(value);
    }
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([spell])),
        "",
        &gem_slot("StatSetRow", false),
        "",
    )?;
    num(&out, output_key)
}

#[test]
fn stat_set_level_crit_chance_replaces_skill_level_crit_chance() -> Result<(), String> {
    let spell = |stat_set| spell_with_row_override(("crit_chance", "CritChance"), 5.0, stat_set);
    assert!((spell(Some(11.0))? - 11.0).abs() < 1e-6);
    assert!((spell(None)? - 5.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn stat_set_level_base_multiplier_replaces_skill_level_base_multiplier() -> Result<(), String> {
    let spell =
        |stat_set| spell_with_row_override(("base_multiplier", "PhysicalMinBase"), 2.0, stat_set);
    assert!((spell(Some(3.0))? - 300.0).abs() < 1e-6);
    assert!((spell(None)? - 200.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn inevitable_critical_hits_applies_50_percent_reroll_penalty() -> Result<(), String> {
    let empty = json!([]);
    let (tree, constants) = tree_and_constants(&[])?;
    let mut spell = phys_spell("InevitableSpell");
    spell["levels"][0]["crit_chance"] = json!(21.0);
    let config = r#"<Input name="customMods" string="Inevitable Critical Hits"/>"#;
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([spell])),
        "",
        &gem_slot("InevitableSpell", false),
        config,
    )?;
    // p = 0.21, q = 0.79, penalty = -50% per reroll:
    // bonus = 1.0 * 0.21 + 0.5 * 0.79 * 0.21 = 0.29295 -> round((1 - 0.29295) * -100) = -71%.
    // Base extra crit damage bonus is 100% -> 1.0 + 1.0 * 0.29 = 1.29.
    assert!((num(&out, "CritChance")? - 100.0).abs() < 1e-6);
    assert!((num(&out, "CritMultiplier")? - 1.29).abs() < 1e-6);

    // Changing the exported constant changes the reroll penalty (-30% -> 1.39).
    let mut legacy = constants;
    legacy.inevitable_crit_damage_bonus_per_reroll = -30.0;
    let out = eval_fixture(
        &tree,
        &legacy,
        (&empty, &empty, &json!([spell])),
        "",
        &gem_slot("InevitableSpell", false),
        config,
    )?;
    assert!((num(&out, "CritMultiplier")? - 1.39).abs() < 1e-6);
    Ok(())
}
