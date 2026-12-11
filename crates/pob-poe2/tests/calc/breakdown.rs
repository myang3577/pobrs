//! Breakdown sources and calculated values for a build with an equipped weapon.

use pob_core::breakdown::StatBreakdown;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::ModType;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe2::calc::{
    CalcError, Poe2GameData, SUPPORTED_BREAKDOWN_STATS, calculate_build_with_constants,
    stat_breakdown,
};
use serde_json::{Value, json};

use crate::common::builders::{mapped_skill, weapon_base};
use crate::common::{gem_slot, global_mod_skill, map_entry, standard_constants};
use crate::{NO_QUESTS, build, data, tree};

fn composite_stats() -> &'static [&'static str] {
    &[
        "SpellBlockChance",
        "SpellSuppressionChance",
        "PhysicalDamageReduction",
        "MeleeEvadeChance",
        "EffectiveMovementSpeedMod",
        "TotalEHP",
        "PhysicalMaximumHitTaken",
        "FireMaximumHitTaken",
        "ColdMaximumHitTaken",
        "LightningMaximumHitTaken",
        "ChaosMaximumHitTaken",
        "LifeRegen",
        "ManaRegen",
        "EnergyShieldRegen",
        "EnergyShieldRecharge",
        "HitChance",
        "AccuracyHitChance",
        "AverageHit",
        "CombinedDPS",
        "FullDPS",
        "TotalDotDPS",
        "LifeLeechGainRate",
        "ManaLeechGainRate",
        "EnergyShieldLeechGainRate",
    ]
}

#[test]
fn breakdown_uses_player_and_main_skill_modifiers() -> TestResult {
    let mut tree = tree()?;
    let node = tree
        .nodes
        .iter_mut()
        .find(|node| node.id == 8)
        .ok_or("missing Spirit node")?;
    node.stats.extend([
        "12% increased Melee Damage".to_owned(),
        "95% increased Spell Damage".to_owned(),
    ]);
    let mut data = data()?;
    data.bases.push(
        serde_json::from_value(weapon_base(
            "Practice Mace",
            "One Hand Mace",
            10.0,
            5.0,
            1.2,
            None,
        ))
        .map_err(|e| e.to_string())?,
    );
    data.skills.push(
        serde_json::from_value(mapped_skill(
            "Melee1HMacePlayer",
            Some(1.0),
            &["Attack", "Melee"],
            &["attack", "melee"],
            &json!([]),
            &json!({}),
        ))
        .map_err(|e| e.to_string())?,
    );
    let data = serde_json::from_value(serde_json::to_value(data).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let items = r#"<Item id="1">Rarity: RARE
Test Mace
Practice Mace
Implicits: 0
7% increased Attack Damage</Item><Item id="2">Rarity: RARE
Test Robe
Test Robe
Implicits: 0
+9 to maximum Life
+17% to Fire Resistance
+10 to Spirit</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1"/><Slot name="Body Armour" itemId="2"/></ItemSet>"#;
    let config = format!(
        r#"{NO_QUESTS}<Input name="customMods" string="+7 to maximum Life&#10;+40% to Fire Resistance&#10;+5 to Spirit&#10;15% increased Damage&#10;Gain Deflection Rating equal to 50% of Evasion Rating"/>"#
    );
    let doc = build(1, "1,2,5,8", "", items, &config)?;
    let constants = standard_constants()?;
    let input = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: Some(&constants),
    };
    let result = calculate_build_with_constants(&doc, &tree, &data, &constants);
    for &key in SUPPORTED_BREAKDOWN_STATS {
        if matches!(key, "IgniteDPS" | "BleedDPS" | "PoisonDPS" | "LifeRecharge") {
            let detail = stat_breakdown(&doc, &input, key)?;
            assert_eq!(
                result.output.number(key),
                detail.map(|b| b.final_value),
                "{key}"
            );
            continue;
        }
        let detail = required_breakdown(&doc, &input, key)?;
        assert_eq!(result.output.number(key), Some(detail.final_value), "{key}");
        if composite_stats().contains(&key) {
            assert!(
                detail
                    .components
                    .first()
                    .is_some_and(|first| !first.label.is_empty()),
                "{key}"
            );
        }
    }
    assert_sources(&doc, &input)?;
    let deflect = required_breakdown(&doc, &input, "DeflectChance")?;
    assert!(
        deflect
            .entries
            .iter()
            .any(|entry| entry.source == "Config:Custom"
                && entry.mod_name == "EvasionGainAsDeflection"
                && Some(entry.value) == Some(50.0))
    );
    Ok(())
}

fn assert_sources(doc: &BuildDocument, data: &Poe2GameData<'_>) -> TestResult {
    for (key, expected) in [
        ("Spirit", [30.0, 10.0, 5.0]),
        ("Life", [10.0, 9.0, 7.0]),
        ("FireResist", [30.0, 17.0, 40.0]),
        ("AverageDamage", [12.0, 7.0, 15.0]),
    ] {
        let detail = required_breakdown(doc, data, key)?;
        for (prefix, value) in ["Tree:", "Item:", "Config:Custom"]
            .into_iter()
            .zip(expected)
        {
            assert!(
                detail
                    .entries
                    .iter()
                    .any(|entry| entry.source.starts_with(prefix)
                        && Some(entry.value) == Some(value)),
                "{key}: {prefix} {detail:?}"
            );
        }
        assert!(
            detail
                .entries
                .iter()
                .all(|entry| Some(entry.value) != Some(95.0))
        );
    }
    Ok(())
}

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn required_breakdown(
    doc: &BuildDocument,
    data: &Poe2GameData<'_>,
    key: &str,
) -> Result<StatBreakdown, Box<dyn std::error::Error>> {
    stat_breakdown(doc, data, key)?.ok_or_else(|| format!("missing {key}").into())
}

fn data_with_skill(skill: Value) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = serde_json::to_value(data()?)?;
    bundle["skills"] = Value::Array(vec![skill]);
    Ok(serde_json::from_value(bundle)?)
}

fn set_skill(doc: &mut BuildDocument, id: &str, global: bool) -> TestResult {
    let group = gem_slot(id, global);
    let skill_xml = format!("<PathOfBuilding2><Build/><Skills>{group}</Skills></PathOfBuilding2>");
    doc.skill_sets = BuildDocument::parse(&skill_xml)?.skill_sets;
    Ok(())
}

#[test]
fn life_total_is_added_after_pool_scaling() -> TestResult {
    let tree = tree()?;
    let data = data_with_skill(global_mod_skill(
        "LifeBuff",
        &["Spell"],
        ("flat_life", 1.0),
        ("LifeTotal", "BASE", Some(40.0)),
        ("Buff", "Life Buff"),
    ))?;
    let config = r#"<Input name="customMods" string="100% increased maximum Life"/>"#;
    let mut doc = build(1, "1", "", "", config)?;
    let input = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: None,
    };
    let base = required_breakdown(&doc, &input, "Life")?;
    set_skill(&mut doc, "LifeBuff", true)?;
    let life = required_breakdown(&doc, &input, "Life")?;
    assert_eq!(life.base_total, base.base_total);
    assert_eq!(life.inc_total, base.inc_total);
    assert!(life.inc_total >= 100.0);
    assert_eq!(life.post_scaling_total, 40.0);
    assert_eq!(life.final_value, base.final_value + 40.0);
    assert!(life.entries.iter().any(|row| row.mod_name == "LifeTotal"
        && row.mod_type == ModType::Base
        && Some(row.value) == Some(40.0)
        && !row.primary));
    Ok(())
}

#[test]
fn chaos_inoculation_overrides_life_breakdown() -> TestResult {
    let tree = tree()?;
    let data = data()?;
    let config = r#"<Input name="customMods" string="100% increased maximum Life&#10;Maximum Life becomes 1, Immune to Chaos Damage"/>"#;
    let doc = build(1, "1", "", "", config)?;
    let input = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: None,
    };
    let life = required_breakdown(&doc, &input, "Life")?;
    assert_eq!(life.final_value, 1.0);
    assert_eq!(life.override_value, Some(1.0));
    assert_eq!(life.base_total, 0.0);
    assert_eq!(life.inc_total, 0.0);
    assert_eq!(life.more_mult, 1.0);
    assert_eq!(life.post_scaling_total, 0.0);
    assert_eq!(life.entries.len(), 1);
    let row = &life.entries[0];
    assert_eq!(row.mod_name, "Life");
    assert_eq!(row.mod_type, ModType::Override);
    assert_eq!(row.value, 1.0);
    assert_eq!(row.source, "Chaos Inoculation");
    assert!(row.primary);
    Ok(())
}

#[test]
fn rating_separates_per_slot_bases_and_post_scaling_modifiers() -> TestResult {
    let tree = tree()?;
    let skill = global_mod_skill(
        "ShieldBuff",
        &["Spell"],
        ("flat_shield", 1.0),
        ("EnergyShieldTotal", "BASE", Some(40.0)),
        ("Buff", "Shield Buff"),
    );
    let data = data_with_skill(skill)?;
    let mut doc = crate::with_robe("1,12", "", "")?;
    set_skill(&mut doc, "ShieldBuff", true)?;
    let input = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: None,
    };
    let shield = required_breakdown(&doc, &input, "EnergyShield")?;
    assert_eq!(shield.base_total, 100.0);
    assert_eq!(shield.inc_total, 0.0);
    assert_eq!(shield.post_scaling_total, 40.0);
    assert_eq!(shield.final_value, 190.0);
    for (name, value, primary) in [
        ("EnergyShield", 100.0, true),
        ("EnergyShield", 50.0, false),
        ("EnergyShieldTotal", 40.0, false),
    ] {
        assert!(
            shield.entries.iter().any(|row| row.mod_name == name
                && Some(row.value) == Some(value)
                && row.primary == primary),
            "{shield:?}"
        );
    }
    Ok(())
}

#[test]
fn critical_chance_uses_the_base_override_before_scaling() -> TestResult {
    let tree = tree()?;
    let mut skill = mapped_skill(
        "PracticeSpell",
        Some(1.0),
        &["Spell"],
        &["spell", "hit"],
        &json!([]),
        &json!({}),
    );
    skill["levels"][0]["crit_chance"] = json!(5.0);
    let data = data_with_skill(skill)?;
    let config = r#"<Input name="customMods" string="Base Critical Hit Chance for Spells is 20%&#10;50% increased Critical Hit Chance"/>"#;
    let mut doc = build(1, "1", "", "", config)?;
    set_skill(&mut doc, "PracticeSpell", false)?;
    let input = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: None,
    };
    let crit = required_breakdown(&doc, &input, "CritChance")?;
    assert_eq!(crit.base_total, 20.0);
    assert_eq!(crit.inc_total, 50.0);
    assert_eq!(crit.override_value, None);
    assert_eq!(crit.final_value, 30.0);
    assert!(crit.entries.iter().any(|row| row.primary
        && row.source == "Config:Custom"
        && row.mod_name == "CritChanceBase"));
    Ok(())
}

#[test]
fn cannot_have_energy_shield_explains_zero_and_invalid_class_is_an_error() -> TestResult {
    let config = r#"<Input name="customMods" string="+100 to maximum Energy Shield&#10;Cannot have Energy Shield"/>"#;
    let mut doc = build(1, "1", "", "", config)?;
    let tree = tree()?;
    let data = data()?;
    let input = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: None,
    };
    let shield = required_breakdown(&doc, &input, "EnergyShield")?;
    assert_eq!(shield.final_value, 0.0);
    assert_eq!(shield.override_value, Some(0.0));
    assert!(
        shield
            .entries
            .iter()
            .any(|row| row.mod_type == ModType::Override
                && row.source == "Cannot have Energy Shield"
                && row.primary)
    );
    assert_eq!(stat_breakdown(&doc, &input, "Unsupported"), Ok(None));
    doc.meta.class_name = None;
    doc.specs.clear();
    assert_eq!(
        stat_breakdown(&doc, &input, "EnergyShield"),
        Err(CalcError::UnknownClass)
    );
    Ok(())
}

#[test]
fn conditional_ailment_and_life_recharge_breakdowns_match_the_output() -> TestResult {
    let stats = [
        "min_fire",
        "max_fire",
        "min_phys",
        "max_phys",
        "bleed_chance",
        "bleed_faster",
        "poison_chance",
    ];
    let effects = stats.map(|key| json!({"key": key, "value": 100.0}));
    let spell = mapped_skill(
        "AilmentHit",
        Some(1.0),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit"],
        &json!(effects),
        &json!({
            "bleed_chance": map_entry("BleedChance", "BASE", None, 0),
            "bleed_faster": map_entry("BleedFaster", "INC", None, 0),
            "poison_chance": map_entry("PoisonChance", "BASE", None, 0),
        }),
    );
    let mut recharge = global_mod_skill(
        "LifeRecharge",
        &["Spell"],
        ("recharge_flag", 1.0),
        ("EnergyShieldRechargeAppliesToLife", "FLAG", None),
        ("Buff", "Life Recharge"),
    );
    recharge["stat_sets"][0]["stat_map"]["recharge_flag"]["mods"][0]["value"] = json!(true);
    let mut bundle = serde_json::to_value(data()?)?;
    bundle["skills"] = json!([spell, recharge]);
    let data = serde_json::from_value(bundle)?;
    let tree = tree()?;
    let constants = standard_constants()?;
    let mut build = build(1, "1", "", "", r#"<Input name="enemyArmour" number="0"/>"#)?;
    let groups = format!(
        "{}{}",
        gem_slot("AilmentHit", false),
        gem_slot("LifeRecharge", true)
    );
    let skills = BuildDocument::parse(&format!(
        "<PathOfBuilding2><Build/><Skills>{groups}</Skills></PathOfBuilding2>"
    ))?;
    build.skill_sets = skills.skill_sets;
    let input = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: Some(&constants),
    };
    let result = calculate_build_with_constants(&build, &tree, &data, &constants);
    for key in ["IgniteDPS", "BleedDPS", "PoisonDPS", "LifeRecharge"] {
        let b = required_breakdown(&build, &input, key)?;
        assert_eq!(result.output.number(key), Some(b.final_value), "{key}");
        assert!(!b.components.is_empty(), "{key}");
        if key == "BleedDPS" {
            assert!(
                b.entries
                    .iter()
                    .any(|row| row.mod_name == "BleedFaster" && row.mod_type == ModType::Inc)
            );
        }
    }
    Ok(())
}

#[test]
fn physical_reduction_breakdown_uses_the_when_hit_inputs() -> TestResult {
    let mut ignore = global_mod_skill(
        "IgnoreBaseReduction",
        &["Spell"],
        ("ignore_base", 1.0),
        ("SelfIgnoreBasePhysicalDamageReduction", "FLAG", None),
        ("Buff", "Ignore Base Reduction"),
    );
    ignore["stat_sets"][0]["stat_map"]["ignore_base"]["mods"][0]["value"] = json!(true);
    let data = data_with_skill(ignore)?;
    let tree = tree()?;
    let constants = standard_constants()?;
    let input = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: Some(&constants),
    };
    let mut doc = build(
        1,
        "1",
        "",
        "",
        r#"
        <Input name="enemyPhysicalDamage" number="100"/>
        <Input name="enemyPhysicalOverwhelm" number="7"/>
        <Input name="enemyCritChance" number="0"/>
        <Input name="customMods" string="+1000 to Armour&#10;10% additional Physical Damage Reduction from Hits"/>
    "#,
    )?;
    for (ignore, expected_base) in [(false, 10.0), (true, 0.0)] {
        if ignore {
            set_skill(&mut doc, "IgnoreBaseReduction", true)?;
        }
        let b = required_breakdown(&doc, &input, "PhysicalDamageReduction")?;
        let component = |label| {
            b.components
                .iter()
                .find(|row| row.label == label)
                .map(|row| row.value)
        };
        assert_eq!(component("Additional reduction"), Some(expected_base));
        assert_eq!(component("Enemy overwhelm"), Some(7.0));
        assert_eq!(component("Armour reduction"), Some(50.0));
        assert_eq!(component("Damage reduction cap"), Some(90.0));
        assert_eq!(
            component("Base physical reduction disabled"),
            ignore.then_some(0.0)
        );
        assert!((b.final_value - (50.0 + expected_base - 7.0)).abs() < 1e-9);
        assert!(
            b.entries
                .iter()
                .any(|row| row.mod_name == "PhysicalDamageReductionWhenHit"
                    && row.mod_type == ModType::Base)
        );
    }
    Ok(())
}

#[test]
fn effective_movement_speed_uses_the_override_before_action_speed() -> TestResult {
    let speed = global_mod_skill(
        "FixedMovementSpeed",
        &["Spell"],
        ("fixed_speed", 1.5),
        ("MovementSpeed", "OVERRIDE", Some(1.5)),
        ("Buff", "Fixed Movement Speed"),
    );
    let data = data_with_skill(speed)?;
    let tree = tree()?;
    let config = r#"<Input name="customMods" string="20% increased Action Speed"/>"#;
    let mut doc = build(1, "1", "", "", config)?;
    set_skill(&mut doc, "FixedMovementSpeed", true)?;
    let input = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: None,
    };
    let movement = required_breakdown(&doc, &input, "MovementSpeedMod")?;
    let effective = required_breakdown(&doc, &input, "EffectiveMovementSpeedMod")?;
    assert_eq!(movement.override_value, Some(1.5));
    assert_eq!(effective.override_value, None);
    assert!((effective.final_value - 1.8).abs() < 1e-9);
    assert!(
        effective
            .entries
            .iter()
            .any(|row| row.mod_name == "MovementSpeed"
                && row.mod_type == ModType::Override
                && !row.primary)
    );
    Ok(())
}
