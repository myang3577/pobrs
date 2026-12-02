//! Regression tests for wave 7 `PoE` 2 EHP, cost, and finite-output fixes (`rev-phase4-wave7`).

use pob_poe2::calc::CalcOutput;
use serde_json::json;

use super::wave7_helpers::{
    buff_tag, eval_fixture, mod_json, num, stat_buff_skill, tree_and_constants, weapon_base,
};
use crate::common::{eval_build, gem_slot, map_entry, skill_def};

fn eval_with_mods(mods: &[&str], cfg: &str) -> Result<CalcOutput, String> {
    let custom = if mods.is_empty() {
        String::new()
    } else {
        format!(
            r#"<CustomModifierBlock title="T" enabled="true">{}</CustomModifierBlock>"#,
            mods.join("\n")
        )
    };
    eval_build(&json!([]), &json!([]), "", "", &format!("{custom}{cfg}"))
}

#[test]
fn w7_p0_calc_output_filters_non_finite_and_ci_omits_chaos_dot_ehp() -> Result<(), String> {
    let mut out = CalcOutput::default();
    out.set("Finite", 42.0);
    out.set("NanVal", f64::NAN);
    out.set("InfVal", f64::INFINITY);
    out.set("NegInfVal", f64::NEG_INFINITY);
    assert_eq!(out.number("Finite"), Some(42.0));
    assert_eq!(out.number("NanVal"), None);
    assert_eq!(out.number("InfVal"), None);
    assert_eq!(out.number("NegInfVal"), None);

    // CI sets ChaosTakenDotMult = 0 -> ChaosDotEHP must be omitted, all outputs finite.
    let ci = eval_with_mods(&["Maximum Life becomes 1, Immune to Chaos Damage"], "")?;
    assert_eq!(num(&ci, "ChaosTakenDotMult")?, 0.0);
    assert_eq!(ci.number("ChaosDotEHP"), None);
    assert!(ci.numbers.values().all(|v| v.is_finite()));
    Ok(())
}

#[test]
fn w7_p0_unguarded_divisors_and_cull_stay_finite() -> Result<(), String> {
    let empty = json!([]);
    let mods = json!([
        mod_json("WeaponSwapSpeed", "INC", &json!(-100.0), &empty),
        mod_json("SelfDebuffExpirationRate", "BASE", &json!(-100.0), &empty),
        mod_json("StunRecovery", "INC", &json!(-100.0), &empty),
        mod_json("EnergyShieldRechargeFaster", "INC", &json!(-100.0), &empty),
        mod_json("LifeLossPrevented", "BASE", &json!(100.0), &empty),
        mod_json("LifeLossBelowHalfPrevented", "BASE", &json!(100.0), &empty),
        mod_json("EternalLife", "FLAG", &json!(true), &empty),
        mod_json("UnblockedDamageDoesBypassES", "FLAG", &json!(true), &empty),
        mod_json("CostEfficiency", "INC", &json!(-100.0), &empty),
        mod_json("RepeatCount", "BASE", &json!(-1.0), &empty),
        mod_json("CritChance", "OVERRIDE", &json!(150.0), &empty),
        mod_json("CritCanCull", "FLAG", &json!(true), &empty)
    ]);
    let (tree, constants) = tree_and_constants(&[("zero_div_mods", mods)])?;
    let mut skill = skill_def(
        "EdgeSkill",
        Some(0.7),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit"],
        &json!([
            { "key": "min_fire", "value": 100.0 },
            { "key": "max_fire", "value": 100.0 },
            { "key": "zero_div_mods", "value": 1.0 }
        ]),
    );
    skill["levels"][0]["cost"] = json!({ "Mana": 20.0 });
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([skill])),
        "",
        &gem_slot("EdgeSkill", false),
        "",
    )?;
    assert!(out.numbers.values().all(|v| v.is_finite()));
    assert_eq!(num(&out, "WeaponSwapSpeed")?, 0.0);
    assert_eq!(num(&out, "ManaCost")?, 0.0);
    assert_eq!(num(&out, "ManaPerSecondCost")?, 0.0);
    assert!(num(&out, "LifeHitPool")?.is_finite());
    assert!(num(&out, "PhysicalTotalHitPool")?.is_finite());
    Ok(())
}

#[test]
fn w7_p1_9_unifies_total_hit_pool_taken_hits_and_stun_avoid() -> Result<(), String> {
    // 50% LifeLossPrevented doubles LifeHitPool; UnblockedDamageDoesBypassES excludes ES.
    let empty = json!([]);
    let tag = buff_tag("PoolBuff");
    let mods = json!([
        mod_json("LifeLossPrevented", "BASE", &json!(50.0), &tag),
        mod_json("UnblockedDamageDoesBypassES", "FLAG", &json!(true), &tag),
        mod_json("PhysicalDamageTakenWhenHit", "BASE", &json!(-50.0), &tag)
    ]);
    let (tree, constants) = tree_and_constants(&[("pool_and_taken", mods)])?;
    let buff = stat_buff_skill(
        "PoolBuff",
        "pool_and_taken",
        &constants.skill_stat_map["pool_and_taken"],
    );
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([buff])),
        "",
        &gem_slot("PoolBuff", true),
        r#"<CustomModifierBlock title="T" enabled="true">+100 to maximum Energy Shield
100% increased Maximum Life</CustomModifierBlock>
           <Input name="enemyPhysicalDamage" number="100"/>
           <Input name="enemyFireDamage" number="0"/>
           <Input name="enemyColdDamage" number="0"/>
           <Input name="enemyLightningDamage" number="0"/>
           <Input name="enemyChaosDamage" number="0"/>"#,
    )?;
    let life_hit_pool = num(&out, "LifeHitPool")?;
    assert!((life_hit_pool - 2.0 * num(&out, "LifeRecoverable")?).abs() < 1e-6);
    assert!((num(&out, "PhysicalTotalHitPool")? - life_hit_pool).abs() < 1e-6);
    assert!((num(&out, "PhysicalMaximumHitTaken")? - life_hit_pool.floor()).abs() < 1e-6);
    // Flat -50 reduces PhysicalTakenHit (~51.5) below ES (100) -> 50% stun avoid.
    assert!(num(&out, "totalTakenHit")? < 60.0);
    assert_eq!(num(&out, "StunAvoidChance")?, 50.0);
    assert!(num(&out, "NumberOfDamagingHits")? > 2.0);
    Ok(())
}

#[test]
fn w7_p1_10_and_p2_17_hybrid_percent_cost_crossbow_reload_and_eb_upfront() -> Result<(), String> {
    let empty = json!([]);
    let mods = json!([
        mod_json("HybridManaAndLifeCost_Life", "BASE", &json!(50.0), &empty),
        mod_json("EnergyShieldProtectsMana", "FLAG", &json!(true), &empty)
    ]);
    let (tree, constants) = tree_and_constants(&[("hybrid_and_eb", mods)])?;
    let spell = json!({
        "id": "CostSpell", "name": "CostSpell", "is_support": false, "cast_time": 0.5,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": ["Spell", "Damage"], "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{
            "level": 1, "level_requirement": 1,
            "cost": { "Mana": 40.0, "ManaPercent": 10.0, "ES": 10.0 },
            "reservation": {}
        }],
        "stat_sets": [{
            "label": null, "base_flags": ["spell", "hit"], "stat_keys": [],
            "constant_stats": [{ "key": "hybrid_and_eb", "value": 1.0 }],
            "stat_map": { "hybrid_and_eb": constants.skill_stat_map["hybrid_and_eb"] },
            "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
        }]
    });
    let crossbow_skill = json!({
        "id": "BoltShot", "name": "BoltShot", "is_support": false, "cast_time": 0.5,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": ["Attack", "CrossbowSkill", "Projectile"], "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{ "level": 1, "level_requirement": 1, "cost": { "Mana": 20.0 }, "reservation": {} }],
        "stat_sets": [{
            "label": null, "base_flags": ["attack", "hit", "projectile"], "stat_keys": [],
            "constant_stats": [{ "key": "bolts", "value": 4.0 }],
            "stat_map": { "bolts": map_entry("CrossbowBoltCount", "BASE", None, 0) },
            "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
        }]
    });
    let skills = json!([spell, crossbow_skill]);
    let bases = json!([weapon_base(
        "Test Crossbow",
        "Crossbow",
        10.0,
        5.0,
        2.0,
        Some(1.0)
    )]);

    // 1. Hybrid percent mana cost halves ManaPercentCost; EB allows upfront ESCost.
    let out1 = eval_fixture(
        &tree,
        &constants,
        (&empty, &bases, &skills),
        "",
        &gem_slot("CostSpell", false),
        "",
    )?;
    assert_eq!(num(&out1, "ManaCost")?, 20.0);
    assert_eq!(num(&out1, "ManaPercentCost")?, 5.0);
    assert_eq!(num(&out1, "LifePercentCost")?, 5.0);
    assert!((num(&out1, "ESPerSecondCost")? - 60.0).abs() < 1e-6);

    // 2. Crossbow pays cost once per reload: 1 / (TotalFiringTime + EffectiveReloadTime).
    let out2 = eval_fixture(
        &tree,
        &constants,
        (&empty, &bases, &skills),
        r#"<Items activeItemSet="1"><Item id="1">Rarity: NORMAL
Test Crossbow
</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet></Items>"#,
        &gem_slot("BoltShot", false),
        "",
    )?;
    let cycle = num(&out2, "TotalFiringTime")? + num(&out2, "EffectiveReloadTime")?;
    assert!(cycle > 0.0);
    assert!((num(&out2, "ManaPerSecondCost")? - num(&out2, "ManaCost")? / cycle).abs() < 1e-6);
    Ok(())
}

#[test]
fn w7_p1_12_and_p2_20_radii_ele_taken_as_pen_dot_zealot_and_recoup() -> Result<(), String> {
    let empty = json!([]);
    let tag = buff_tag("EhpBuff");
    let mods = json!([
        mod_json("PresenceArea", "INC", &json!(44.0), &tag),
        mod_json("SurroundedRadius", "INC", &json!(20.0), &tag),
        mod_json("ElementalDamageTakenAsChaos", "BASE", &json!(50.0), &tag),
        mod_json("LifeRegen", "BASE", &json!(25.0), &tag),
        mod_json("ZealotsOath", "FLAG", &json!(true), &tag),
        mod_json("LifeRecoup", "BASE", &json!(20.0), &tag),
        mod_json("EnergyShieldRecoveryRate", "INC", &json!(50.0), &tag),
        mod_json(
            "AddLifeRecoupToEnergyShieldRecoup",
            "FLAG",
            &json!(true),
            &tag
        )
    ]);
    let (tree, constants) = tree_and_constants(&[("w7_ehp_mods", mods)])?;
    let buff = stat_buff_skill(
        "EhpBuff",
        "w7_ehp_mods",
        &constants.skill_stat_map["w7_ehp_mods"],
    );
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([buff])),
        "",
        &gem_slot("EhpBuff", true),
        r#"<Input name="enemyPhysicalDamage" number="0"/>
           <Input name="enemyFireDamage" number="100"/>
           <Input name="enemyColdDamage" number="0"/>
           <Input name="enemyLightningDamage" number="0"/>
           <Input name="enemyChaosDamage" number="0"/>
           <Input name="enemyChaosPen" number="15"/>
           <Input name="enemyCritChance" number="0"/>"#,
    )?;
    // sqrt(40^2 * 1.44) = 48 -> 4.8m; SurroundedRadius = 30 * 1.2 = 36 with SurroundedMod = 1.2.
    assert_eq!(num(&out, "PresenceRadius")?, 48.0);
    assert!((num(&out, "PresenceRadiusMetres")? - 4.8).abs() < 1e-6);
    assert_eq!(out.number("PresenceMod"), None);
    assert_eq!(num(&out, "SurroundedRadius")?, 36.0);
    assert!((num(&out, "SurroundedMod")? - 1.2).abs() < 1e-6);
    // 50% Fire taken as Chaos shifts 50 FireDamage -> ChaosTakenDamage = 50, enemyChaosPen = 15.
    assert!((num(&out, "FireTakenDamage")? - 50.0).abs() < 1e-6);
    assert!((num(&out, "ChaosTakenDamage")? - 50.0).abs() < 1e-6);
    assert_eq!(num(&out, "ChaosEnemyPen")?, 15.0);
    // Zealot's Oath moves 25 LifeRegen to ES; Sacrosanctum adds 20 * 1.5 = 30 ESRecoup.
    assert_eq!(num(&out, "LifeRegenRecovery")?, 0.0);
    assert_eq!(num(&out, "LifeRegenPercent")?, 0.0);
    assert!((num(&out, "EnergyShieldRegenRecovery")? - 25.0).abs() < 1e-6);
    assert!((num(&out, "EnergyShieldRecoup")? - 30.0).abs() < 1e-6);

    let dot_out = eval_with_mods(
        &[],
        r#"<Input name="enemyDamageType" string="DamageOverTime"/>"#,
    )?;
    for name in ["Physical", "Lightning", "Cold", "Fire", "Chaos"] {
        assert_eq!(num(&dot_out, &format!("{name}EnemyDamage"))?, 0.0);
    }
    Ok(())
}
