//! Shock, stun recovery, boss tier, charm, and effective hit pool outputs.

use crate::calculate_build;
use crate::common::builders::{
    buff_tag, eval_fixture, num, silver_charm, stat_buff_skill, stat_mod, tree_and_constants,
};
use crate::common::real_data::{eval_real_with, shipped};
use crate::common::{eval_build, gem_slot, skill_def, standard_constants};
use pob_core::CalcPurpose;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::{game_data::GameDataBundle, tree::PassiveTreeData};
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

fn buff_fixture(
    stats: &[(f64, Value)],
    items_xml: &str,
    config_xml: &str,
) -> Result<CalcOutput, String> {
    let empty = json!([]);
    let (tree, constants) = tree_and_constants(&[])?;
    let buff = stat_buff_skill("TestBuff", stats);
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
    let stats = [
        (1.0, stat_mod("ShockCanStack", "FLAG", &tag)),
        (3.0, stat_mod("ShockStacksMax", "OVERRIDE", &tag)),
        (100.0, stat_mod("EnemyShockMagnitude", "INC", &tag)),
    ];
    let stacked = buff_fixture(
        &stats,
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
        &[
            (1.0, stat_mod("ShockCanStack", "FLAG", &tag)),
            (3.0, stat_mod("ShockStacksMax", "OVERRIDE", &tag)),
        ],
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
        let out = calculate_build(&doc, &tree, &data, &constants)
            .map_err(|e| e.to_string())?
            .output;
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
    let mut stats = vec![(recovery, stat_mod("StunRecovery", "INC", &debuff_tag))];
    for (name, value) in skill_mods {
        stats.push((*value, stat_mod(name, "INC", &empty)));
    }
    let (tree, constants) = tree_and_constants(&[])?;
    let debuff = stat_buff_skill("StunDebuff", &stats);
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
    let stats = [
        (2.0, stat_mod("CharmLimit", "BASE", &tag)),
        (1.0, stat_mod("CryWolfMinimumPower", "FLAG", &tag)),
        (3.0, stat_mod("WarcryPower", "BASE", &tag)),
    ];
    let items_xml = r#"<Items activeItemSet="1">
        <Item id="1">Rarity: MAGIC
Silver Charm</Item>
        <ItemSet id="1"><Slot name="Charm 1" itemId="1" active="true"/></ItemSet>
    </Items>"#;
    let (tree, constants) = tree_and_constants(&[])?;
    let buff = stat_buff_skill("TestBuff", &stats);
    let out = eval_fixture(
        &tree,
        &constants,
        (&empty, &json!([silver_charm()]), &json!([buff])),
        items_xml,
        &gem_slot("TestBuff", true),
        r#"<Input name="enemyIsBoss" string="None"/>"#,
    )?;
    assert_eq!(num(&out, "CharmLimit")?, 2.0);
    assert_eq!(num(&out, "EmptyCharms")?, 1.0);
    assert_eq!(num(&out, "WarcryPower")?, 10.0);

    let inf_power = stat_mod("WarcriesInfinitePower", "FLAG", &buff_tag("InfWarcry"));
    let inf_out = buff_fixture(&[(1.0, inf_power)], "", "")?;
    assert_eq!(num(&inf_out, "WarcryPower")?, 999_999.0);
    let _ = empty;
    Ok(())
}

#[test]
fn total_ehp_aligns_with_configured_damage_chance() -> Result<(), String> {
    let tag = buff_tag("SuppressAndAvoid");
    let stats = [
        (50.0, stat_mod("SpellSuppressionChance", "BASE", &tag)),
        (20.0, stat_mod("AvoidFireDamageChance", "BASE", &tag)),
        (20.0, stat_mod("AvoidColdDamageChance", "BASE", &tag)),
        (20.0, stat_mod("AvoidLightningDamageChance", "BASE", &tag)),
        (20.0, stat_mod("AvoidPhysicalDamageChance", "BASE", &tag)),
        (20.0, stat_mod("AvoidChaosDamageChance", "BASE", &tag)),
    ];
    let out = buff_fixture(
        &stats,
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
        "runes": [{
            "name": "Precision Rune",
            "base_id": "",
            "slots": [{
                "slot": "armour", "kind": "Rune", "lines": [],
                "bonded": ["+50 to maximum Life", "50% increased Armour"],
                "can_socket_in_unique_items": true, "can_socket_in_jewellery": true,
                "can_socket_in_chakra_slots": true, "req_level": 1
            }]
        }],
        "skills": []
    })))
    .map_err(|e| e.to_string())?;

    // Boots slot comes BEFORE Amulet slot; Amulet allocates Bonded Precision later.
    let xml = "<PathOfBuilding2><Build level=\"90\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>\
        <Items activeItemSet=\"1\">\
            <Item id=\"1\">Rarity: RARE\nTest Boots\nIron Greaves\nSockets: S\nRune: Precision Rune</Item>\
            <Item id=\"2\">Rarity: RARE\nTest Amulet\nGold Amulet\nAllocates Bonded Precision</Item>\
            <ItemSet id=\"1\"><Slot name=\"Boots\" itemId=\"1\"/><Slot name=\"Amulet\" itemId=\"2\"/></ItemSet>\
        </Items>\
        <Skills/><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"/></Config></PathOfBuilding2>";
    let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    let res = calculate_build(&doc, &tree, &data, &constants).map_err(|e| e.to_string())?;
    let out = res.output;

    // Compare against same build without Bonded Precision anoint.
    let xml_no_anoint = xml.replace("Allocates Bonded Precision", "");
    let doc_no = BuildDocument::parse(&xml_no_anoint).map_err(|e| e.to_string())?;
    let res_no = calculate_build(&doc_no, &tree, &data, &constants).map_err(|e| e.to_string())?;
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
    let (mut tree, mut constants) = tree_and_constants(&[])?;
    let _ = &mut tree;
    constants.monster_tables.accuracy = vec![2000.0].try_into()?;
    let buff = stat_buff_skill(
        "TestBuff",
        &[
            (2000.0, stat_mod("Evasion", "BASE", &tag)),
            (200.0, stat_mod("MeleeEvasion", "INC", &tag)),
            (50.0, stat_mod("ProjectileEvasion", "INC", &tag)),
            (20.0, stat_mod("SpellEvasion", "INC", &tag)),
        ],
    );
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

/// Real-data check: shipped `MinStunChanceNeeded` comes from `LightStunMinimumChancePlayer` (15%)
/// and a hit whose base stun chance equals 15% stuns while one below 15% does not.
#[test]
fn shipped_min_stun_chance_comes_from_light_stun_minimum_chance_player() -> Result<(), String> {
    let raw_path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/constants-poe2.json");
    let raw: Value =
        serde_json::from_str(&std::fs::read_to_string(&raw_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let expected = raw["game_constants"]["LightStunMinimumChancePlayer"]
        .as_f64()
        .ok_or("missing LightStunMinimumChancePlayer")?;
    assert_eq!(expected, 15.0);
    assert_eq!(shipped()?.constants.misc.min_stun_chance_needed, expected);

    // Override StunThreshold = 1000 via customMods (+0% FireResist on a level-90 build with
    // +50% Fire Resistance to cancel the -50% endgame penalty -> 0% FireResist, so a 75 fire hit
    // gives 200% * 75 / 1000 = 15.0% base stun chance, while 74 gives 14.8%).
    let run = |damage: u32| {
        let cfg = format!(
            r#"<Input name="enemyDamageType" string="Average"/>
               <Input name="enemyFireDamage" number="{damage}"/>
               <Input name="enemyPhysicalDamage" number="0"/>
               <Input name="enemyColdDamage" number="0"/>
               <Input name="enemyLightningDamage" number="0"/>
               <Input name="enemyChaosDamage" number="0"/>"#
        );
        eval_real_with(
            ("Sorceress", 7, 0, ""),
            ("", "", "", &cfg),
            CalcPurpose::Calcs,
        )
    };
    let probe = run(100)?;
    let threshold = num(&probe, "StunThreshold")?;
    let taken_per_100 = num(&probe, "totalTakenHit")?;
    // Exact damage whose taken hit reaches 15% of threshold / 200%:
    let exact_hit = (threshold * 0.15 / 2.0 * (100.0 / taken_per_100)).ceil();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Positive damage value."
    )]
    let exact_hit_u32 = exact_hit as u32;
    let at_min = run(exact_hit_u32)?;
    let below_min = run(exact_hit_u32.saturating_sub(1))?;
    assert!(
        num(&at_min, "SelfStunChance")? >= 15.0,
        "expected >= 15 at {exact_hit_u32} (threshold {threshold}), got {:?}",
        at_min.number("SelfStunChance")
    );
    assert_eq!(num(&below_min, "SelfStunChance")?, 0.0);
    let last_line = below_min
        .breakdowns
        .as_ref()
        .and_then(|b| b.lines_of("SelfStunChance").last())
        .map(String::as_str);
    assert_eq!(
        last_line,
        Some("Stun Chance has to be at least 15% to stun.")
    );
    Ok(())
}
