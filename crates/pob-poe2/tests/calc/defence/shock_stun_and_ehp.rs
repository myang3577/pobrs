//! Shock, stun recovery, boss tier, charm, and effective hit pool outputs.

use crate::common::builders::{
    buff_tag, eval_fixture, mod_json, num, stat_buff_skill, tree_and_constants,
};
use crate::common::{eval_build, gem_slot, skill_def, standard_constants};
use pob_core::build_xml::BuildDocument;
use pob_data_gen::{game_data::GameDataBundle, tree::PassiveTreeData};
use pob_poe2::calc::{CalcOutput, calculate_build};
use serde_json::{Value, json};

fn buff_fixture(
    stat_key: &str,
    mods: Value,
    items_xml: &str,
    config_xml: &str,
) -> Result<CalcOutput, String> {
    let empty = json!([]);
    let (tree, constants) = tree_and_constants(&[(stat_key, mods)])?;
    let entry = constants.skill_stat_map[stat_key].clone();
    let buff = stat_buff_skill("TestBuff", stat_key, &entry);
    eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([buff])),
        items_xml,
        &gem_slot("TestBuff", true),
        config_xml,
    )
}

#[test]
fn current_shock_filters_non_shock_and_stacks() -> Result<(), String> {
    // Shocked + Intimidated enemy must not add Intimidate's 10% DamageTaken into CurrentShock.
    let shock_and_intimidate = eval_build(
        &json!([]),
        &json!([]),
        "",
        "",
        r#"<Input name="conditionEnemyShocked" boolean="true"/>
           <Input name="conditionEnemyIntimidated" boolean="true"/>"#,
    )?;
    assert_eq!(num(&shock_and_intimidate, "CurrentShock")?, 20.0);

    // ShockCanStack with 3 stacks of 40% Shock (max single stack = 100%) -> 120% CurrentShock.
    let empty = json!([]);
    let tag = buff_tag("ShockStackBuff");
    let mods = json!([
        mod_json("ShockCanStack", "FLAG", &json!(true), &tag),
        mod_json("ShockStacksMax", "OVERRIDE", &json!(3.0), &tag),
        mod_json("EnemyShockMagnitude", "INC", &json!(100.0), &tag)
    ]);
    let stacked = buff_fixture(
        "shock_stack_mods",
        mods,
        "",
        r#"<Input name="conditionEnemyShocked" boolean="true"/>
           <Input name="ShockStacks" number="3"/>"#,
    )?;
    assert_eq!(num(&stacked, "MaximumShock")?, 100.0);
    assert_eq!(num(&stacked, "CurrentShock")?, 120.0);
    assert_eq!(
        stacked.number("CurrentShock").map(|v| v > 100.0),
        Some(true)
    );
    let _ = empty;

    // The stack count is reported whenever shock can stack, also without the Shocked condition.
    let unshocked = buff_fixture(
        "shock_stack_mods",
        json!([
            mod_json("ShockCanStack", "FLAG", &json!(true), &tag),
            mod_json("ShockStacksMax", "OVERRIDE", &json!(3.0), &tag)
        ]),
        "",
        r#"<Input name="ShockStacks" number="3"/>"#,
    )?;
    assert!(unshocked.number("ShockStackCount").is_some());
    Ok(())
}

fn hit_spell_def() -> Value {
    skill_def(
        "HitSpell",
        Some(1.0),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit"],
        &json!([{ "key": "min_fire", "value": 100.0 }, { "key": "max_fire", "value": 100.0 }]),
    )
}

#[test]
fn record_stun_guards_negative_100_recovery() -> Result<(), String> {
    let empty = json!([]);
    let (tree, constants) = tree_and_constants(&[])?;
    let skill = hit_spell_def();
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "t",
        "gems": empty, "bases": empty, "skills": [skill]
    })))
    .map_err(|e| e.to_string())?;
    for recov in [-100.0_f64, -150.0_f64] {
        let xml = format!(
            "<PathOfBuilding2><Build level=\"90\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
             <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>\
             <Skills>{}</Skills>\
             <Config activeConfigSet=\"1\"><ConfigSet id=\"1\">\
             <CustomModifierBlock title=\"E\" enabled=\"true\">{recov}% increased Stun Recovery</CustomModifierBlock>\
             </ConfigSet></Config></PathOfBuilding2>",
            gem_slot("HitSpell", false)
        );
        // Also verify enemy-side -100% StunRecovery directly via enemy config / skill_stat_map.
        let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
        let out = calculate_build(&doc, &tree, &data, &constants).output;
        assert!(out.numbers.values().all(|v| v.is_finite()));
    }

    assert_eq!(enemy_stun_duration("Debuff")?, 0.0);
    Ok(())
}

/// Applies enemy `StunRecovery` through a `GlobalEffect` skill mod of `effect_type`. The skill
/// also carries the extra `skill_mods` (not tagged), such as `Magnitude`.
fn enemy_stun_duration_with(
    effect_type: &str,
    recovery: f64,
    skill_mods: &[(&str, f64)],
) -> Result<f64, String> {
    let empty = json!([]);
    let debuff_tag = json!([{ "type": "GlobalEffect", "effectType": effect_type, "effectName": "StunRecovDebuff" }]);
    let mut debuff_mods = vec![mod_json(
        "StunRecovery",
        "INC",
        &json!(recovery),
        &debuff_tag,
    )];
    for (name, value) in skill_mods {
        debuff_mods.push(mod_json(name, "INC", &json!(value), &empty));
    }
    let (tree, constants) = tree_and_constants(&[("enemy_stun_recov", json!(debuff_mods))])?;
    let debuff = stat_buff_skill(
        "StunDebuff",
        "enemy_stun_recov",
        &constants.skill_stat_map["enemy_stun_recov"],
    );
    let slots = format!(
        "{}{}",
        gem_slot("HitSpell", false),
        gem_slot("StunDebuff", true)
    );
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([hit_spell_def(), debuff])),
        "",
        &slots,
        r#"<Input name="enemyIsBoss" string="None"/>"#,
    )?;
    assert!(out.numbers.values().all(|v| v.is_finite()));
    num(&out, "EnemyStunDuration")
}

/// Applies enemy `StunRecovery` = -100% through a `GlobalEffect` skill mod of `effect_type`.
fn enemy_stun_duration(effect_type: &str) -> Result<f64, String> {
    enemy_stun_duration_with(effect_type, -100.0, &[])
}

#[test]
fn enemy_debuff_scales_with_magnitude_and_its_named_magnitude() -> Result<(), String> {
    let plain = enemy_stun_duration_with("Debuff", -50.0, &[])?;
    assert!(plain > 0.0, "{plain}");
    for name in ["Magnitude", "StunRecovDebuffMagnitude"] {
        assert_eq!(
            enemy_stun_duration_with("Debuff", -50.0, &[(name, 100.0)])?,
            0.0
        );
    }
    // Another debuff's magnitude does not apply.
    let other = enemy_stun_duration_with("Debuff", -50.0, &[("OtherDebuffMagnitude", 100.0)])?;
    assert_eq!(other, plain);
    Ok(())
}

#[test]
fn aura_debuff_applies_to_the_enemy() -> Result<(), String> {
    assert_eq!(enemy_stun_duration("AuraDebuff")?, 0.0);
    Ok(())
}

#[test]
fn boss_tier_trims_whitespace() -> Result<(), String> {
    let clean = eval_build(
        &json!([]),
        &json!([]),
        "",
        "",
        r#"<Input name="enemyIsBoss" string="Pinnacle"/>"#,
    )?;
    let spaced = eval_build(
        &json!([]),
        &json!([]),
        "",
        "",
        r#"<Input name="enemyIsBoss" string=" Shaper "/>"#,
    )?;
    let none = eval_build(
        &json!([]),
        &json!([]),
        "",
        "",
        r#"<Input name="enemyIsBoss" string="None"/>"#,
    )?;
    assert_eq!(num(&spaced, "FireTakenHit")?, num(&clean, "FireTakenHit")?);
    assert!(num(&spaced, "FireTakenHit")? > num(&none, "FireTakenHit")?);
    Ok(())
}

#[test]
fn charms_and_warcry_power_shared() -> Result<(), String> {
    let empty = json!([]);
    let tag = buff_tag("CharmWarcryBuff");
    let mods = json!([
        mod_json("CharmLimit", "BASE", &json!(2.0), &tag),
        mod_json("CryWolfMinimumPower", "FLAG", &json!(true), &tag),
        mod_json("WarcryPower", "BASE", &json!(3.0), &tag)
    ]);
    let items_xml = r#"<Items activeItemSet="1">
        <Item id="1">Rarity: MAGIC
Test Charm
Charm</Item>
        <ItemSet id="1"><Slot name="Charm 1" itemId="1" active="true"/></ItemSet>
    </Items>"#;
    let out = buff_fixture(
        "charm_warcry",
        mods,
        items_xml,
        r#"<Input name="enemyIsBoss" string="None"/>"#,
    )?;
    assert_eq!(num(&out, "CharmLimit")?, 2.0);
    assert_eq!(num(&out, "EmptyCharms")?, 1.0);
    assert_eq!(num(&out, "WarcryPower")?, 10.0);

    let inf_mods = json!([mod_json(
        "WarcriesInfinitePower",
        "FLAG",
        &json!(true),
        &buff_tag("InfWarcry")
    )]);
    let inf_out = buff_fixture("inf_warcry", inf_mods, "", "")?;
    assert_eq!(num(&inf_out, "WarcryPower")?, 999_999.0);
    let _ = empty;
    Ok(())
}

#[test]
fn total_ehp_aligns_with_configured_damage_chance() -> Result<(), String> {
    let tag = buff_tag("SuppressAndAvoid");
    let mods = json!([
        mod_json("SpellSuppressionChance", "BASE", &json!(50.0), &tag),
        mod_json("AvoidFireDamageChance", "BASE", &json!(20.0), &tag),
        mod_json("AvoidColdDamageChance", "BASE", &json!(20.0), &tag),
        mod_json("AvoidLightningDamageChance", "BASE", &json!(20.0), &tag),
        mod_json("AvoidPhysicalDamageChance", "BASE", &json!(20.0), &tag),
        mod_json("AvoidChaosDamageChance", "BASE", &json!(20.0), &tag)
    ]);
    let out = buff_fixture(
        "suppress_avoid",
        mods,
        "",
        r#"<Input name="enemyDamageType" string="Spell"/>"#,
    )?;
    // 50% suppress at 50% effect => 0.75 multiplier; 20% avoid => 0.80 multiplier => 0.60 total.
    let dmg_chance = num(&out, "ConfiguredDamageChance")?;
    assert!(
        (dmg_chance - 60.0).abs() < 1e-6,
        "ConfiguredDamageChance={dmg_chance}"
    );
    let unmit = num(&out, "NumberOfDamagingHits")?;
    let mit = num(&out, "NumberOfMitigatedDamagingHits")?;
    let total_hits = num(&out, "TotalNumberOfHits")?;
    let not_hit = num(&out, "ConfiguredNotHitChance")?;
    assert!((total_hits * (1.0 - not_hit / 100.0) - mit).abs() < 1e-6);
    assert!(mit > unmit, "mit={mit} should exceed unmit={unmit}");
    Ok(())
}

#[test]
fn bonded_item_order_and_anoint() -> Result<(), String> {
    let tree_json = json!({
        "mastery_effects": {},
        "game": "poe2", "tree_version": "0_5", "upstream_commit": "t", "groups": [],
        "nodes": [
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 1, "name": "R", "kind": "normal", "stats": [], "in_edges": [], "out_edges": [], "grant_passive_points": 0},
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 2, "name": "Bonded Precision", "kind": "notable", "stats": ["Gain the benefits of Bonded modifiers on Runes and Idols"], "in_edges": [], "out_edges": [], "grant_passive_points": 0}
        ],
        "classes": [{"id": 7, "name": "Sorceress", "start_node": 1, "ascendancies": [], "base_str": 7, "base_dex": 7, "base_int": 15}]
    });
    let tree: PassiveTreeData = serde_json::from_value(tree_json).map_err(|e| e.to_string())?;
    let constants = standard_constants()?;
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "t",
        "bases": [{
            "name": "Iron Greaves", "implicit_mod_types": [], "item_type": "Boots", "tags": [],
            "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
            "armour": { "armour_min": 100, "armour_max": 100, "evasion_min": 0, "evasion_max": 0, "energy_shield_min": 0, "energy_shield_max": 0, "ward_min": 0, "ward_max": 0, "movement_penalty": 0.0, "block_chance": 0.0 }
        }],
        "skills": []
    })))
    .map_err(|e| e.to_string())?;

    // Boots slot comes BEFORE Amulet slot; Amulet allocates Bonded Precision later.
    let xml = "<PathOfBuilding2><Build level=\"90\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>\
        <Items activeItemSet=\"1\">\
            <Item id=\"1\">Rarity: RARE\nTest Boots\nIron Greaves\nBonded: +50 to maximum Life\nBonded: 50% increased Armour</Item>\
            <Item id=\"2\">Rarity: RARE\nTest Amulet\nGold Amulet\nAllocates Bonded Precision</Item>\
            <ItemSet id=\"1\"><Slot name=\"Boots\" itemId=\"1\"/><Slot name=\"Amulet\" itemId=\"2\"/></ItemSet>\
        </Items>\
        <Skills/><Config activeConfigSet=\"1\"><ConfigSet id=\"1\">\
        <Input name=\"questInterlude 2Khari CrossingMolten Shrine\" boolean=\"false\"/>\
        </ConfigSet></Config></PathOfBuilding2>";
    let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    let res = calculate_build(&doc, &tree, &data, &constants);
    let out = res.output;

    // Compare against same build without Bonded Precision anoint.
    let xml_no_anoint = xml.replace("Allocates Bonded Precision", "");
    let doc_no = BuildDocument::parse(&xml_no_anoint).map_err(|e| e.to_string())?;
    let res_no = calculate_build(&doc_no, &tree, &data, &constants);
    let out_no = res_no.output;

    let l1 = num(&out, "Life")?;
    let l0 = num(&out_no, "Life")?;
    assert!(
        (l1 - l0 - 50.0).abs() < 1e-6,
        "Life diff: l1={l1}, l0={l0}, warnings={:?}, no_warnings={:?}",
        res.warnings,
        res_no.warnings
    );
    let a1 = num(&out, "Armour")?;
    let a0 = num(&out_no, "Armour")?;
    assert!(
        (a1 - a0 - 50.0).abs() < 1e-6,
        "Armour diff: a1={a1}, a0={a0}"
    );
    Ok(())
}

#[test]
fn split_evade_emits_base_evade_chance() -> Result<(), String> {
    let empty = json!([]);
    let tag = buff_tag("SplitEvadeBuff");
    let mods = json!([
        mod_json("Evasion", "BASE", &json!(2000.0), &tag),
        mod_json("MeleeEvasion", "INC", &json!(200.0), &tag),
        mod_json("ProjectileEvasion", "INC", &json!(50.0), &tag),
        mod_json("SpellEvasion", "INC", &json!(20.0), &tag)
    ]);
    let (mut tree, mut constants) = tree_and_constants(&[("split_evade", mods)])?;
    let _ = &mut tree;
    constants.monster_tables.accuracy = vec![2000.0].try_into()?;
    let entry = constants.skill_stat_map["split_evade"].clone();
    let buff = stat_buff_skill("TestBuff", "split_evade", &entry);
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &empty, &json!([buff])),
        "",
        &gem_slot("TestBuff", true),
        "",
    )?;
    assert_eq!(out.flag("splitEvade"), Some(true));
    let base_evade = num(&out, "EvadeChance")?;
    let melee_evade = num(&out, "MeleeEvadeChance")?;
    assert!(
        melee_evade > base_evade + 5.0,
        "EvadeChance ({base_evade}) should reflect base Evasion, not MeleeEvadeChance ({melee_evade})"
    );
    Ok(())
}
