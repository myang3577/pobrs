//! Breakdown sources and their agreement with the main calculation.

use pob_core::CalcMode;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::ModType;
use pob_poe1::calc::{
    Poe1CalcOutput, Poe1GameData, SUPPORTED_BREAKDOWN_STATS, calculate_build, stat_breakdown,
};

use crate::calc::fixtures::START_NODE;
use crate::{Gear, Node, Spec, TestResult, build_xml, constants, data, item, tree};

fn composite_stats() -> &'static [&'static str] {
    &[
        "HitChance",
        "AccuracyHitChance",
        "AverageHit",
        "CombinedDPS",
        "FullDPS",
        "TotalDotDPS",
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
    ]
}

fn check_supported_stats(
    build: &BuildDocument,
    input: &Poe1GameData<'_>,
    out: &Poe1CalcOutput,
) -> TestResult {
    for &key in SUPPORTED_BREAKDOWN_STATS {
        let detail = stat_breakdown(build, input, CalcMode::Effective, key)?;
        if matches!(
            key,
            "IgniteDPS"
                | "BleedDPS"
                | "PoisonDPS"
                | "TotalPoisonDPS"
                | "ImpaleDPS"
                | "LifeRecharge"
        ) {
            assert_eq!(
                detail.map(|b| b.final_value),
                out.stats.get(key).copied(),
                "{key}"
            );
            continue;
        }
        let detail = detail.ok_or(key)?;
        let hand = if key == "Accuracy" { "MainHand." } else { "" };
        let value = out.stats.get(&format!("{hand}{key}"));
        assert_eq!(value, Some(&detail.final_value), "{key}");
        if composite_stats().contains(&key) {
            assert!(!detail.components.is_empty(), "{key}");
            assert!(
                detail.components.iter().all(|row| row.value.is_finite()),
                "{key}"
            );
        }
    }
    Ok(())
}

#[test]
fn breakdown_reports_active_tree_item_config_and_skill_modifiers() -> TestResult {
    let passive = Node(
        2,
        "Might",
        "normal",
        &[
            "+10 to Strength",
            "+20 to maximum Life",
            "+30% to Fire Resistance",
            "12% increased Melee Damage",
            "95% increased Spell Damage",
        ],
    );
    let gear = [
        Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &["Quality: 0"]),
        },
        Gear {
            slot: "Body Armour",
            text: item(
                "Plate Vest",
                &[
                    "+9 to Strength",
                    "+15 to maximum Life",
                    "+18% to Fire Resistance",
                    "7% increased Global Physical Damage",
                ],
            ),
        },
    ];
    let spec = Spec {
        nodes: &[2],
        gear: &gear,
        skill: true,
        gems: r#"<Gem nameSpec="Brutality" level="1" enabled="true"/>"#,
        config: &[
            r#"<Input name="customMods" string="+7 to Strength&#10;+11 to maximum Life&#10;+40% to Fire Resistance&#10;5% increased Damage"/>"#,
        ],
        ..Spec::default()
    };
    let build = build_xml(&spec)?;
    let tree = tree(&[START_NODE, passive])?;
    let data = data()?;
    let constants = constants()?;
    let input = Poe1GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
    };
    let out = calculate_build(&build, &tree, &data, &constants)?;
    check_supported_stats(&build, &input, &out)?;
    for (key, expected) in [
        ("Str", [10.0, 9.0, 7.0]),
        ("Life", [20.0, 15.0, 11.0]),
        ("FireResist", [30.0, 18.0, 40.0]),
        ("TotalDPS", [12.0, 7.0, 5.0]),
    ] {
        let breakdown = stat_breakdown(&build, &input, CalcMode::Effective, key)?.ok_or(key)?;
        assert_eq!(Some(&breakdown.final_value), out.stats.get(key), "{key}");
        for (source, value) in ["Tree:Might", "Item:", "Config:Custom"]
            .into_iter()
            .zip(expected)
        {
            assert!(
                breakdown
                    .entries
                    .iter()
                    .any(|e| e.source.starts_with(source) && Some(e.value) == Some(value)),
                "{key}: {source} {breakdown:?}"
            );
        }
        if key == "TotalDPS" {
            assert_eq!(Some(breakdown.inc_total), Some(35.0));
            assert!(
                breakdown
                    .entries
                    .iter()
                    .any(|e| e.source == "Skill:Brutality"
                        && e.mod_type == ModType::More
                        && Some(e.value) == Some(30.0))
            );
            assert!(
                breakdown
                    .entries
                    .iter()
                    .all(|e| Some(e.value) != Some(95.0))
            );
        }
    }
    assert!(stat_breakdown(&build, &input, CalcMode::Effective, "Invalid")?.is_none());
    Ok(())
}

#[test]
fn iron_reflexes_scales_native_armour_and_converted_evasion_separately() -> TestResult {
    let iron_reflexes = Node(
        2,
        "Iron Reflexes",
        "keystone",
        &["Converts all Evasion Rating to Armour. Dexterity provides no bonus to Evasion Rating"],
    );
    let combined = Node(
        3,
        "Combined Defences",
        "normal",
        &[
            "+100 to Armour and Evasion Rating",
            "50% increased Evasion Rating",
            "20% more Evasion Rating",
        ],
    );
    let document = build_xml(&Spec {
        nodes: &[2, 3],
        ..Spec::default()
    })?;
    let tree = tree(&[START_NODE, iron_reflexes, combined])?;
    let data = data()?;
    let constants = constants()?;
    let input = Poe1GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
    };
    let out = calculate_build(&document, &tree, &data, &constants)?;
    let armour = stat_breakdown(&document, &input, CalcMode::Effective, "Armour")?
        .ok_or("missing Armour")?;
    assert_eq!(armour.base_total, 215.0);
    assert_eq!(armour.inc_total, 0.0);
    assert_eq!(armour.more_mult, 1.0);
    assert!((armour.post_scaling_total - 92.0).abs() < 1e-9);
    let scaled = armour.base_total * (1.0 + armour.inc_total / 100.0) * armour.more_mult;
    assert_eq!(
        armour.final_value,
        (scaled + armour.post_scaling_total).round()
    );
    assert_eq!(armour.final_value, out.stat("Armour"));
    assert!(
        armour
            .entries
            .iter()
            .any(|row| row.mod_name == "Evasion" && row.mod_type == ModType::Inc && !row.primary)
    );
    let evasion = stat_breakdown(&document, &input, CalcMode::Effective, "Evasion")?
        .ok_or("missing Evasion")?;
    assert_eq!(
        (evasion.base_total, evasion.inc_total, evasion.more_mult),
        (0.0, 0.0, 1.0)
    );
    assert_eq!(evasion.override_value, Some(0.0));
    assert_eq!(evasion.final_value, 0.0);
    assert!(
        evasion
            .entries
            .iter()
            .any(|row| row.source == "Iron Reflexes" && row.primary)
    );
    Ok(())
}

#[test]
fn chaos_inoculation_overrides_life_and_missing_spec_is_an_error() -> TestResult {
    let ci = Node(
        2,
        "Chaos Inoculation",
        "keystone",
        &["Maximum Life becomes 1, Immune to Chaos Damage"],
    );
    let mut document = build_xml(&Spec {
        nodes: &[2],
        ..Spec::default()
    })?;
    let tree = tree(&[START_NODE, ci])?;
    let data = data()?;
    let constants = constants()?;
    let input = Poe1GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
    };
    let life =
        stat_breakdown(&document, &input, CalcMode::Effective, "Life")?.ok_or("missing Life")?;
    assert_eq!(life.final_value, 1.0);
    assert_eq!(life.override_value, Some(1.0));
    assert_eq!(life.base_total, 0.0);
    assert!(
        life.entries
            .iter()
            .any(|row| row.source == "Chaos Inoculation" && row.primary)
    );
    document.specs.clear();
    assert_eq!(
        stat_breakdown(&document, &input, CalcMode::Effective, "Life"),
        Err(pob_poe1::calc::CalcError::NoTreeSpec)
    );
    Ok(())
}

#[test]
fn dual_wielded_speed_totals_use_the_main_hand() -> TestResult {
    let gear = [
        Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &[]).replace("Test Item", "Main Hand"),
        },
        Gear {
            slot: "Weapon 2",
            text: item("Rusted Sword", &["20% increased Attack Speed"])
                .replace("Test Item", "Off Hand"),
        },
    ];
    let document = build_xml(&Spec {
        gear: &gear,
        skill: true,
        ..Spec::default()
    })?;
    let tree = tree(&[START_NODE])?;
    let data = data()?;
    let constants = constants()?;
    let input = Poe1GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
    };
    let detail =
        stat_breakdown(&document, &input, CalcMode::Effective, "Speed")?.ok_or("missing Speed")?;
    let rate = |source: &str, primary| {
        detail
            .entries
            .iter()
            .find(|row| {
                row.source.starts_with(source)
                    && row.mod_type == ModType::Base
                    && row.primary == primary
            })
            .map(|row| row.value)
    };
    let main = rate("Item:Main Hand", true)
        .ok_or_else(|| format!("missing main hand speed: {detail:?}"))?;
    let off = rate("Item:Off Hand", false)
        .ok_or_else(|| format!("missing off hand speed: {detail:?}"))?;
    assert_eq!(detail.base_total, main);
    assert!(off > main);
    let scaled =
        2.0 / (main.recip() + off.recip()) * (1.0 + detail.inc_total / 100.0) * detail.more_mult;
    assert!((detail.final_value - scaled).abs() < 1e-9);
    Ok(())
}
