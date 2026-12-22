//! Charge outputs, charge supports, and boss config normalization.

use crate::calculate_build;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

use crate::common::{
    eval_build, fire_spell, gem_slot, global_mod_skill, skill_with_stat_map, standard_constants,
};

fn num(out: &CalcOutput, name: &str) -> Result<f64, String> {
    out.number(name)
        .ok_or_else(|| format!("missing numeric output {name}"))
}

fn eval_empty_with_config(cfg: &str) -> Result<CalcOutput, String> {
    eval_build(&json!([]), &json!([]), "", "", cfg)
}

fn eval_with_skills_and_cfg(skills: &Value, slots: &str, cfg: &str) -> Result<CalcOutput, String> {
    eval_build(skills, &json!([]), "", slots, cfg)
}

fn flag_buff(id: &str, stat: &str, flag_name: &str) -> Value {
    global_mod_skill(
        id,
        &["Spell", "Buff"],
        (stat, 1.0),
        (flag_name, "FLAG"),
        ("Buff", id),
    )
}

fn base_buff(id: &str, stat: &str, mod_name: &str, val: f64) -> Value {
    global_mod_skill(
        id,
        &["Spell", "Buff"],
        (stat, val),
        (mod_name, "BASE"),
        ("Buff", id),
    )
}

#[test]
fn charges_gate_overrides_on_use_flags_and_allow_zero_for_inspiration() -> Result<(), String> {
    // Override without use*Charges must stay 0.
    let no_use = eval_empty_with_config(
        r#"<Input name="overridePowerCharges" number="2"/>
           <Input name="overrideFrenzyCharges" number="2"/>
           <Input name="overrideEnduranceCharges" number="2"/>
           <Input name="overrideSiphoningCharges" number="2"/>
           <Input name="overrideGhostShrouds" number="2"/>"#,
    )?;
    for key in [
        "PowerCharges",
        "FrenzyCharges",
        "EnduranceCharges",
        "SiphoningCharges",
        "GhostShrouds",
    ] {
        assert_eq!(num(&no_use, key)?, 0.0, "{key} without use* flag");
    }

    // `count` input of 0 falls back to max when use* is true; `countAllowZero` accepts 0.
    let zero_overrides = eval_empty_with_config(
        r#"<Input name="usePowerCharges" boolean="true"/>
           <Input name="overridePowerCharges" number="0"/>
           <Input name="overrideInspirationCharges" number="0"/>
           <Input name="overrideBloodCharges" number="0"/>"#,
    )?;
    assert_eq!(num(&zero_overrides, "PowerCharges")?, 3.0);
    assert_eq!(num(&zero_overrides, "InspirationCharges")?, 0.0);
    assert_eq!(num(&zero_overrides, "BloodCharges")?, 0.0);

    // Secondary charges with use* enabled and overrides.
    let skills = json!([
        base_buff("SiphMax", "s_max", "SiphoningChargesMax", 4.0),
        base_buff("SpiritMax", "sp_max", "SpiritChargesMax", 6.0),
        base_buff("CrabMax", "c_max", "CrabBarriersMax", 10.0),
    ]);
    let slots = format!(
        "{}{}{}",
        gem_slot("SiphMax", true),
        gem_slot("SpiritMax", true),
        gem_slot("CrabMax", true),
    );
    let secondary = eval_with_skills_and_cfg(
        &skills,
        &slots,
        r#"<Input name="useSiphoningCharges" boolean="true"/>
           <Input name="overrideSiphoningCharges" number="2"/>
           <Input name="useGhostShrouds" boolean="true"/>
           <Input name="overrideSpiritCharges" number="4"/>
           <Input name="overrideCrabBarriers" number="7"/>"#,
    )?;
    assert_eq!(num(&secondary, "SiphoningCharges")?, 2.0);
    assert_eq!(num(&secondary, "GhostShrouds")?, 3.0);
    assert_eq!(num(&secondary, "SpiritCharges")?, 4.0);
    assert_eq!(num(&secondary, "CrabBarriers")?, 7.0);
    Ok(())
}

/// A buff skill that grants 10% increased damage per `mult_var`.
fn mult_damage_buff(id: &str, mult_var: &str) -> Value {
    let stat = format!("s_{id}");
    let mapped = json!({
        "mods": [{
            "name": "Damage",
            "mod_type": "INC",
            "value": 10.0,
            "flags": 0,
            "keyword_flags": 0,
            "tags": [
                { "type": "Multiplier", "var": mult_var },
                { "type": "GlobalEffect", "effectType": "Buff", "effectName": id }
            ]
        }],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    });
    skill_with_stat_map(
        id,
        Some(0.5),
        &["Spell", "Buff"],
        &["spell"],
        &json!([{ "key": stat, "value": 10.0 }]),
        &json!({ stat: mapped }),
    )
}

#[test]
fn charges_support_conversions_cross_limits_and_multipliers() -> Result<(), String> {
    let skills = json!([
        fire_spell("FireBolt", 100.0, 100.0),
        base_buff("MaxPower", "p_max", "PowerChargesMax", 2.0),
        flag_buff(
            "FrenzyIsPower",
            "f_p",
            "MaximumFrenzyChargesIsMaximumPowerCharges"
        ),
        flag_buff(
            "EndIsFrenzy",
            "e_f",
            "MaximumEnduranceChargesIsMaximumFrenzyCharges"
        ),
        flag_buff(
            "MinIsMaxEnd",
            "m_e",
            "MinimumEnduranceChargesIsMaximumEnduranceCharges"
        ),
        flag_buff("ConvPower", "cp", "PowerChargesConvertToAbsorptionCharges"),
        flag_buff(
            "MaxAbs",
            "ma",
            "MaximumPowerChargesEqualsMaximumAbsorptionCharges"
        ),
        flag_buff("ConvEnd", "ce", "EnduranceChargesConvertToBrutalCharges"),
        flag_buff(
            "MaxBrut",
            "mb",
            "MaximumEnduranceChargesEqualsMaximumBrutalCharges"
        ),
        flag_buff(
            "MinBrut",
            "mnb",
            "MinimumEnduranceChargesEqualsMinimumBrutalCharges"
        ),
        mult_damage_buff("AbsDmg", "AbsorptionCharge"),
        mult_damage_buff("InspDmg", "InspirationCharge"),
    ]);
    let slots = [
        gem_slot("FireBolt", false),
        gem_slot("MaxPower", true),
        gem_slot("FrenzyIsPower", true),
        gem_slot("EndIsFrenzy", true),
        gem_slot("MinIsMaxEnd", true),
        gem_slot("ConvPower", true),
        gem_slot("MaxAbs", true),
        gem_slot("ConvEnd", true),
        gem_slot("MaxBrut", true),
        gem_slot("MinBrut", true),
        gem_slot("AbsDmg", true),
        gem_slot("InspDmg", true),
    ]
    .concat();
    let out = eval_with_skills_and_cfg(
        &skills,
        &slots,
        r#"<Input name="enemyIsBoss" string="None"/>
           <Input name="enemyFireResist" number="0"/>
           <Input name="usePowerCharges" boolean="true"/>
           <Input name="overridePowerCharges" number="4"/>
           <Input name="overrideInspirationCharges" number="0"/>"#,
    )?;
    // Base PowerChargesMax = 3 + 2 = 5 -> Frenzy = 5 -> Endurance = 5.
    assert_eq!(num(&out, "PowerChargesMax")?, 5.0);
    assert_eq!(num(&out, "FrenzyChargesMax")?, 5.0);
    assert_eq!(num(&out, "EnduranceChargesMax")?, 5.0);
    assert_eq!(num(&out, "EnduranceChargesMin")?, 5.0);
    // Power converted to Absorption (4), Power becomes 0.
    assert_eq!(num(&out, "PowerCharges")?, 0.0);
    assert_eq!(num(&out, "AbsorptionChargesMax")?, 5.0);
    assert_eq!(num(&out, "AbsorptionCharges")?, 4.0);
    // Endurance converted to Brutal (min = max = 5 even with useEnduranceCharges=false).
    assert_eq!(num(&out, "EnduranceCharges")?, 0.0);
    assert_eq!(num(&out, "BrutalChargesMin")?, 5.0);
    assert_eq!(num(&out, "BrutalChargesMax")?, 5.0);
    assert_eq!(num(&out, "BrutalCharges")?, 5.0);
    assert_eq!(num(&out, "TotalCharges")?, 0.0);
    // Multiplier publishing: 4 AbsorptionCharge * 10% = 40% inc damage; 0 InspirationCharge = 0%.
    assert!((num(&out, "AverageDamage")? - 140.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn special_extra_rejects_non_finite_and_zero_divisor() -> Result<(), String> {
    let tree: PassiveTreeData = serde_json::from_str(
        r#"{"mastery_effects": {}, "game":"poe2","tree_version":"0_5","upstream_commit":"t","groups":[],"nodes":[{"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":1,"name":"R","kind":"normal","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0}],"classes":[{"id":7,"name":"Sorceress","start_node":1,"ascendancies":[],"base_str":7,"base_dex":7,"base_int":15}]}"#,
    )
    .map_err(|e| e.to_string())?;
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "t", "gems": [], "bases": [], "skills": []
    })))
    .map_err(|e| e.to_string())?;
    let constants = standard_constants()?;
    let xml = r#"<PathOfBuilding2><Build level="1" className="Sorceress"/>
        <Tree activeSpec="1"><Spec classId="7" nodes=""/></Tree><Skills/>
        <Config activeConfigSet="1"><ConfigSet id="1">
            <Input name="customMods" string="Gain nan% of Physical Damage as extra Fire Damage&#10;Gain inf% of Physical Damage as extra Cold Damage&#10;+1 to Spirit for every 0 Energy Shield on Equipped Body Armour&#10;+1 to Spirit for every nan Energy Shield on Equipped Body Armour&#10;Leeches nan% of Physical Damage as Life"/>
        </ConfigSet></Config></PathOfBuilding2>"#;
    let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    let res = calculate_build(&doc, &tree, &data, &constants).map_err(|e| e.to_string())?;
    assert_eq!(res.warnings.len(), 5, "all 5 bad lines must be rejected");
    assert!(num(&res.output, "Spirit")?.is_finite());
    assert!(num(&res.output, "Life")?.is_finite());
    Ok(())
}

#[test]
fn legacy_enemy_is_boss_normalizes() -> Result<(), String> {
    let pinnacle = eval_empty_with_config(r#"<Input name="enemyIsBoss" string="Pinnacle"/>"#)?;
    let shaper = eval_empty_with_config(r#"<Input name="enemyIsBoss" string="Shaper"/>"#)?;
    let sirus = eval_empty_with_config(r#"<Input name="enemyIsBoss" string="Sirus"/>"#)?;
    let boss = eval_empty_with_config(r#"<Input name="enemyIsBoss" string="Boss"/>"#)?;
    let uber_atziri =
        eval_empty_with_config(r#"<Input name="enemyIsBoss" string="Uber Atziri"/>"#)?;

    for key in ["FireEnemyDamage", "PhysicalMaximumHitTaken", "TotalEHP"] {
        assert_eq!(num(&shaper, key)?, num(&pinnacle, key)?, "Shaper {key}");
        assert_eq!(num(&sirus, key)?, num(&pinnacle, key)?, "Sirus {key}");
        assert_eq!(
            num(&uber_atziri, key)?,
            num(&boss, key)?,
            "Uber Atziri {key}"
        );
    }
    Ok(())
}
