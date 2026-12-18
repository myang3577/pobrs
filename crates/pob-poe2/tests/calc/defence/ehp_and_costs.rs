//! Effective hit pool, max hit, recoup, and skill cost outputs.

use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

use crate::common::builders::{
    buff_tag, eval_fixture, mod_json, num, stat_buff_skill, tree_and_constants, weapon_base,
};
use crate::common::{eval_build, gem_slot, map_entry, skill_def, skill_with_stat_map};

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
fn runic_ward_increases_the_number_of_damaging_hits_survived() -> Result<(), String> {
    let base = eval_with_mods(&["+100 to maximum Life"], "")?;
    let warded = eval_with_mods(
        &[
            "+100 to maximum Life",
            "Gain 50% of maximum Life as extra maximum Runic Ward",
        ],
        "",
    )?;
    assert!(num(&warded, "Ward")? > 0.0);
    assert!(num(&warded, "NumberOfDamagingHits")? > num(&base, "NumberOfDamagingHits")?);
    Ok(())
}

#[test]
fn calc_output_filters_non_finite_and_ci_has_infinite_chaos_dot_ehp() -> Result<(), String> {
    let mut out = CalcOutput::default();
    out.set("Finite", 42.0);
    out.set("NanVal", f64::NAN);
    out.set("InfVal", f64::INFINITY);
    out.set("NegInfVal", f64::NEG_INFINITY);
    assert_eq!(out.number("Finite"), Some(42.0));
    assert_eq!(out.number("NanVal"), None);
    assert_eq!(out.number("InfVal"), None);
    assert_eq!(out.number("NegInfVal"), None);

    // Overwriting a previously finite stat with non-finite removes the stale entry.
    out.set("Finite", f64::INFINITY);
    assert_eq!(out.number("Finite"), None);
    out.set("Finite", 12.0);
    out.set("Finite", f64::NAN);
    assert_eq!(out.number("Finite"), None);

    // CI sets ChaosTakenDotMult = 0 -> ChaosDotEHP is infinite, as upstream shows it.
    let ci = eval_with_mods(&["Maximum Life becomes 1, Immune to Chaos Damage"], "")?;
    assert_eq!(num(&ci, "ChaosTakenDotMult")?, 0.0);
    assert_eq!(ci.number("ChaosDotEHP"), Some(f64::INFINITY));
    assert!(!ci.numbers.values().any(|v| v.is_nan()));
    Ok(())
}

#[test]
fn unguarded_divisors_and_cull_give_numbers() -> Result<(), String> {
    let empty = json!([]);
    let tag = buff_tag("ZeroDivBuff");
    let def_mods = json!([
        mod_json("WeaponSwapSpeed", "INC", &json!(-100.0), &tag),
        mod_json("SelfDebuffExpirationRate", "BASE", &json!(-100.0), &tag),
        mod_json("StunRecovery", "INC", &json!(-100.0), &tag),
        mod_json("EnergyShieldRechargeFaster", "INC", &json!(-100.0), &tag),
        mod_json("LifeLossPrevented", "BASE", &json!(100.0), &tag),
        mod_json("LifeLossBelowHalfPrevented", "BASE", &json!(100.0), &tag),
        mod_json("EternalLife", "FLAG", &json!(true), &tag),
        mod_json("UnblockedDamageDoesBypassES", "FLAG", &json!(true), &tag)
    ]);
    let skill_mods = json!([
        mod_json("CostEfficiency", "INC", &json!(-100.0), &empty),
        mod_json("RepeatCount", "BASE", &json!(-1.0), &empty),
        mod_json("CritChance", "OVERRIDE", &json!(150.0), &empty),
        mod_json("CritCanCull", "FLAG", &json!(true), &empty)
    ]);
    let (tree, constants) =
        tree_and_constants(&[("zero_div_def", def_mods), ("zero_div_mods", skill_mods)])?;
    let buff = stat_buff_skill(
        "ZeroDivBuff",
        "zero_div_def",
        &constants.skill_stat_map["zero_div_def"],
    );
    let mut skill = skill_with_stat_map(
        "EdgeSkill",
        Some(0.7),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit"],
        &json!([
            { "key": "min_fire", "value": 100.0 },
            { "key": "max_fire", "value": 100.0 },
            { "key": "zero_div_mods", "value": 1.0 }
        ]),
        &json!({ "zero_div_mods": constants.skill_stat_map["zero_div_mods"] }),
    );
    skill["levels"][0]["cost"] = json!({ "Mana": 20.0 });
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([skill, buff])),
        "",
        &format!(
            "{}{}",
            gem_slot("EdgeSkill", false),
            gem_slot("ZeroDivBuff", true)
        ),
        "",
    )?;
    assert!(!out.numbers.values().any(|v| v.is_nan()));
    assert_eq!(out.number("WeaponSwapSpeed"), None);
    assert_eq!(out.number("DebuffExpirationModifier"), None);
    assert_eq!(out.number("SelfBlindDuration"), None);
    assert_eq!(out.number("SelfBleedDuration"), None);
    assert_eq!(out.number("SelfIgniteDuration"), None);
    assert_eq!(out.number("StunDuration"), None);
    assert_eq!(out.number("BlockDuration"), None);
    assert_eq!(out.number("EnergyShieldRechargeDelay"), None);
    assert_eq!(out.number("ManaCost"), None);
    assert_eq!(out.number("ManaCostRaw"), None);
    // RepeatCount = -1 sets Speed = 0 so upfront cost does not add per-second cost.
    assert_eq!(num(&out, "ManaPerSecondCost")?, 0.0);
    assert_eq!(out.flag("ManaHasCost"), Some(true));
    assert_eq!(num(&out, "LifeCost")?, 0.0);
    assert_eq!(out.number("LifeHitPool"), None);
    assert_eq!(out.number("sharedMoMHitPool"), None);
    assert_eq!(out.number("PhysicalTotalHitPool"), None);
    assert_eq!(out.number("PhysicalMaximumHitTaken"), Some(f64::INFINITY));

    // With positive cast speed and -100% CostEfficiency, both ManaCost and ManaPerSecondCost omit.
    let zero_eff_mods = json!([mod_json("CostEfficiency", "INC", &Value::Null, &empty)]);
    let (t2, c2) = tree_and_constants(&[("zero_eff", zero_eff_mods)])?;
    let mut s2 = skill_def(
        "FastCostSkill",
        Some(0.5),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit"],
        &json!([
            { "key": "min_fire", "value": 100.0 },
            { "key": "max_fire", "value": 100.0 },
            { "key": "zero_eff", "value": -100.0 }
        ]),
    );
    s2["levels"][0]["cost"] = json!({ "Mana": 20.0 });
    let out2 = eval_fixture(
        &t2,
        &c2,
        (&empty, &empty, &json!([s2])),
        "",
        &gem_slot("FastCostSkill", false),
        "",
    )?;
    assert_eq!(out2.number("ManaCost"), None);
    assert_eq!(out2.number("ManaPerSecondCost"), None);
    assert_eq!(out2.flag("ManaPerSecondHasCost"), Some(true));
    assert_eq!(num(&out2, "LifeCost")?, 0.0);
    Ok(())
}

#[test]
fn unifies_total_hit_pool_taken_hits_and_stun_avoid() -> Result<(), String> {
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
    // The flat reduction of 50 adds to the maximum hit.
    let max_hit = num(&out, "PhysicalMaximumHitTaken")?;
    assert!((max_hit - (life_hit_pool.floor() + 50.0)).abs() < 1e-6);
    // Flat -50 reduces PhysicalTakenHit (~51.5) below ES (100) -> 50% stun avoid.
    assert!(num(&out, "totalTakenHit")? < 60.0);
    assert_eq!(num(&out, "StunAvoidChance")?, 50.0);
    assert!(num(&out, "NumberOfDamagingHits")? > 2.0);
    Ok(())
}

#[test]
fn hybrid_percent_cost_crossbow_reload_and_eb_upfront() -> Result<(), String> {
    let empty = json!([]);
    let mods = json!([
        mod_json("HybridManaAndLifeCost_Life", "BASE", &json!(50.0), &empty),
        mod_json("EnergyShieldProtectsMana", "FLAG", &json!(true), &empty)
    ]);
    let (tree, constants) = tree_and_constants(&[("hybrid_and_eb", mods)])?;
    let spell = json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": "CostSpell", "name": "CostSpell", "is_support": false, "cast_time": 0.5,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": ["Spell", "Damage"], "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{
            "stat_interpolation": [],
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
        "quality_stats": [], "alt_quality_stats": [],
        "id": "BoltShot", "name": "BoltShot", "is_support": false, "cast_time": 0.5,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": ["Attack", "CrossbowSkill", "Projectile"], "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{ "stat_interpolation": [], "level": 1, "level_requirement": 1, "cost": { "Mana": 20.0 }, "reservation": {} }],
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
fn radii_ele_taken_as_pen_dot_zealot_and_recoup() -> Result<(), String> {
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
    for name in [
        "EnemyCritChance",
        "EnemyCritEffect",
        "ConfiguredDamageChance",
    ] {
        assert!(out.number(name).is_some() && dot_out.number(name).is_none());
    }
    Ok(())
}

#[test]
fn life_and_mana_recoup_both_accumulate_into_es_recoup() -> Result<(), String> {
    let empty = json!([]);
    let tag = buff_tag("RecoupBothBuff");
    let mods = json!([
        mod_json("LifeRecoup", "BASE", &json!(20.0), &tag),
        mod_json("ManaRecoup", "BASE", &json!(10.0), &tag),
        mod_json("FireLifeRecoup", "BASE", &json!(8.0), &tag),
        mod_json("FireManaRecoup", "BASE", &json!(4.0), &tag),
        mod_json("EnergyShieldRecoup", "BASE", &json!(5.0), &tag),
        mod_json("EnergyShieldRecoveryRate", "INC", &json!(50.0), &tag),
        mod_json(
            "AddLifeRecoupToEnergyShieldRecoup",
            "FLAG",
            &json!(true),
            &tag
        ),
        mod_json(
            "AddManaRecoupToEnergyShieldRecoup",
            "FLAG",
            &json!(true),
            &tag
        )
    ]);
    let (tree, constants) = tree_and_constants(&[("recoup_both", mods)])?;
    let buff = stat_buff_skill(
        "RecoupBothBuff",
        "recoup_both",
        &constants.skill_stat_map["recoup_both"],
    );
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([buff])),
        "",
        &gem_slot("RecoupBothBuff", true),
        "",
    )?;
    // (5 + 20 + 10) * 1.5 = 52.5; Fire: (8 + 4) * 1.5 = 18.0
    assert!((num(&out, "EnergyShieldRecoup")? - 52.5).abs() < 1e-6);
    assert!((num(&out, "FireEnergyShieldRecoup")? - 18.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn max_hit_honors_non_ele_pen_and_dot_zero_pen() -> Result<(), String> {
    let base_mods = "+100 to maximum Life\n+50% to Chaos Resistance";
    let with_pen = eval_with_mods(
        &[base_mods],
        r#"<Input name="enemyChaosPen" number="20"/>
           <Input name="enemyDamageType" string="Average"/>"#,
    )?;
    let no_pen = eval_with_mods(
        &[base_mods],
        r#"<Input name="enemyChaosPen" number="0"/>
           <Input name="enemyDamageType" string="Average"/>"#,
    )?;
    let dot_with_pen = eval_with_mods(
        &[base_mods],
        r#"<Input name="enemyChaosPen" number="20"/>
           <Input name="enemyDamageType" string="DamageOverTime"/>"#,
    )?;
    assert_eq!(num(&with_pen, "ChaosEnemyPen")?, 20.0);
    assert_eq!(num(&dot_with_pen, "ChaosEnemyPen")?, 0.0);
    // 50% resist with 20% pen -> 30% effective resist (0.70 mult) < no-pen (0.50 mult).
    assert!(
        num(&with_pen, "ChaosMaximumHitTaken")? < num(&no_pen, "ChaosMaximumHitTaken")?,
        "ChaosMaximumHitTaken must decrease when enemyChaosPen is configured"
    );
    // DamageOverTime zeroes enemyChaosPen so ChaosMaximumHitTaken matches no-pen.
    assert_eq!(
        num(&dot_with_pen, "ChaosMaximumHitTaken")?,
        num(&no_pen, "ChaosMaximumHitTaken")?
    );
    Ok(())
}
