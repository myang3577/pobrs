//! A disabled skill adds nothing: no supports, no flags, and no modifiers of its own
//! (`CalcActiveSkill.lua:546`).

use pob_core::{CalcPurpose, CalcRequest};
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::{Poe1GameData, calculate_request};
use serde_json::json;

use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, eval_bundle, group};
use crate::calc::skill_fixtures::bundle_with_types;
use crate::{Gear, Node, Spec, TestResult, build_xml, constants, item, tree};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// A notable that disables spells.
const NO_SPELLS: Node = Node(2, "NoSpells", "notable", &["Your Spells are disabled"]);

/// The game data with the spell `Bolt`.
fn bolt_data() -> Res<GameDataBundle> {
    let mut bundle = crate::data()?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell(
            "Bolt",
            "spell_minimum_base_fire_damage",
            [10.0, 20.0],
            "FireMin",
        ),
    )?;
    Ok(bundle)
}

/// `FortifyDuration` and `TotalDPS` of `TestStrike` linked to a support of 30% increased Fortify
/// duration, with the weapons `main` and `off`. The strike needs weapons of two types.
fn fortify_strike(main: &str, off: &str) -> Res<(f64, f64)> {
    let mut bundle = bundle_with_types(&["DualWieldRequiresDifferentTypes"])?;
    let support = SkillSpec::support(
        "FortifySupport",
        &["Attack"],
        "fortify_duration_+%",
        [30.0, 30.0],
        "FortifyDuration",
        "INC",
    );
    add_skill(&mut bundle, &support)?;
    let gear = [
        Gear {
            slot: "Weapon 1",
            text: item(main, &[]),
        },
        Gear {
            slot: "Weapon 2",
            text: item(off, &[]),
        },
    ];
    let spec = Spec {
        gear: &gear,
        groups: &group(&["TestStrike", "FortifySupport"]),
        config: &[r#"<Input name="buffFortification" boolean="true"/>"#],
        ..Spec::default()
    };
    let out = eval_bundle(&spec, &[START_NODE], &bundle)?;
    Ok((out.stat("FortifyDuration"), out.stat("TotalDPS")))
}

#[test]
fn two_weapons_of_one_type_disable_a_skill_that_needs_two_types() -> TestResult {
    let (duration, dps) = fortify_strike("Rusted Sword", "Test Wand")?;
    assert!((duration - 7.8).abs() < 1e-9, "{duration}");
    assert!(dps > 0.0);
    // The disabled skill has no supports, so the Fortify duration is the base 6 seconds.
    assert_eq!(fortify_strike("Rusted Sword", "Rusted Sword")?, (6.0, 0.0));
    Ok(())
}

#[test]
fn a_disabled_skill_gets_no_level_from_its_supports() -> TestResult {
    let mut bundle = bolt_data()?;
    let mut level = SkillSpec::support(
        "SpellLevel",
        &[],
        "supported_spell_skill_gem_level_+",
        [1.0, 1.0],
        "SupportedGemProperty",
        "LIST",
    );
    level.mod_val = json!({"keyword": "grants_active_skill", "key": "level", "value": null});
    add_skill(&mut bundle, &level)?;
    let nodes = [START_NODE, NO_SPELLS];
    let gem_level = |alloc: &[u32]| -> Res<f64> {
        let spec = Spec {
            nodes: alloc,
            groups: &group(&["Bolt", "SpellLevel"]),
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, &nodes, &bundle)?.stat("GemLevel"))
    };
    assert_eq!(gem_level(&[])?, 2.0);
    assert_eq!(gem_level(&[2])?, 1.0);
    Ok(())
}

#[test]
fn a_weapon_that_cannot_use_a_buff_disables_it() -> TestResult {
    let armor = |weapon_types: &[&str]| -> Res<f64> {
        let mut bundle = crate::data()?;
        for skill in bundle.skills.iter_mut().filter(|s| s.id == "Determination") {
            skill.weapon_types = weapon_types.iter().map(|t| (*t).to_owned()).collect();
        }
        let gear = [Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &[]),
        }];
        let spec = Spec {
            gear: &gear,
            groups: &group(&["Determination"]),
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, &[START_NODE], &bundle)?.stat("Armour"))
    };
    assert_eq!(armor(&["One Handed Sword"])?, 100.0);
    assert_eq!(armor(&["Bow"])?, 0.0);
    Ok(())
}

#[test]
fn a_disabled_chilling_area_still_chills() -> TestResult {
    // Upstream counts the chill of every active skill (`CalcPerform.lua:1469`).
    let bundle = crate::calc::ailments::skitterbot_bundle()?;
    let nodes = [START_NODE, NO_SPELLS];
    let spec = Spec {
        nodes: &[2],
        groups: &group(&["TestChillArea"]),
        ..Spec::default()
    };
    assert_eq!(
        eval_bundle(&spec, &nodes, &bundle)?.stat("CurrentChill"),
        10.0
    );
    Ok(())
}

#[test]
fn the_aegis_line_disables_primal_aegis_too() -> TestResult {
    // Upstream enables Primal Aegis with a tag that never matches (`ModParser.lua:2881`), and
    // reads the level of a skill with only level 20 data as 20 (`calcLib.validateGemLevel`). For
    // Primal Aegis of Bastion of Elements as the main skill, it gives `GemLevel` 20 and no speed.
    let mut bundle = crate::data()?;
    let aegis = SkillSpec {
        types: &["Spell", "Aegis"],
        ..SkillSpec::spell(
            "Primal Aegis",
            "spell_minimum_base_fire_damage",
            [10.0, 20.0],
            "FireMin",
        )
    };
    add_skill(&mut bundle, &aegis)?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == "Primal Aegis")
        .ok_or("missing Primal Aegis")?;
    skill.levels.truncate(1);
    skill.levels[0].level = 20;
    let nodes = [
        START_NODE,
        Node(
            2,
            "Bastion",
            "notable",
            &["Other Aegis Skills are Disabled"],
        ),
    ];
    let outputs = |alloc: &[u32]| -> Res<(f64, bool)> {
        let spec = Spec {
            nodes: alloc,
            groups: &group(&["Primal Aegis"]),
            ..Spec::default()
        };
        let out = eval_bundle(&spec, &nodes, &bundle)?;
        Ok((out.stat("GemLevel"), out.stats.contains_key("Speed")))
    };
    assert_eq!(outputs(&[])?, (20.0, true));
    assert_eq!(outputs(&[2])?, (20.0, false));
    Ok(())
}

#[test]
fn a_disabled_skill_shows_no_gem_level_or_quality_sources() -> TestResult {
    // Upstream's disabled skill has no modifiers, so the Calcs tab shows 0 from each source
    // (`CalcPerform.lua:4054-4099`), also for a gem of level 2 and quality 20.
    let bundle = bolt_data()?;
    let indexed: GameDataBundle = serde_json::from_value(serde_json::to_value(&bundle)?)?;
    let nodes = [START_NODE, NO_SPELLS];
    let game = Poe1GameData {
        tree: &tree(&nodes)?,
        data: &indexed,
        constants: &constants()?,
        parser: crate::parser(),
    };
    let spec = Spec {
        nodes: &[2],
        groups: &group(&["Bolt"])
            .replace("level=\"1\" quality=\"0\"", "level=\"2\" quality=\"20\""),
        ..Spec::default()
    };
    let request = CalcRequest {
        purpose: CalcPurpose::Calcs,
        ..CalcRequest::default()
    };
    let out = calculate_request(&build_xml(&spec)?, &game, &request)?.output;
    let lines = |name: &str| {
        out.breakdowns
            .as_ref()
            .and_then(|b| b.get(name))
            .map(|b| b.lines.clone())
    };
    let owned = |lines: &[&str]| Some(lines.iter().map(|&line| line.to_owned()).collect());
    assert_eq!(
        lines("GemLevel"),
        owned(&["0 ^8(level from gem)", "^8Limited to Level 2", "= 2"])
    );
    assert_eq!(
        lines("GemQuality"),
        owned(&["0 ^8(quality from gem)", "= 0"])
    );
    Ok(())
}

#[test]
fn a_disabled_skill_keeps_the_average_flag_of_its_data() -> TestResult {
    // Upstream sets `notAverage` before it stops at a disabled skill (`CalcOffence.lua:362`), so
    // the sidebar and the saved file show `CombinedDPS` 0.
    let bundle = bolt_data()?;
    let nodes = [START_NODE, NO_SPELLS];
    let spec = Spec {
        nodes: &[2],
        groups: &group(&["Bolt"]),
        ..Spec::default()
    };
    let out = eval_bundle(&spec, &nodes, &bundle)?;
    assert!(out.skill.has_flag("disable"));
    assert_eq!(
        out.skill.disable_reason.as_deref(),
        Some("Skills of this type are disabled")
    );
    assert!(out.skill.has_flag("notAverage"));
    assert!(!out.skill.has_flag("showAverage"));
    assert_eq!(out.stat("CombinedDPS"), 0.0);
    Ok(())
}
