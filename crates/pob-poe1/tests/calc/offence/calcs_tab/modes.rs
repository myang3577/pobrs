//! Calculation modes.

use pob_core::mod_db::ModType;
use pob_core::{CalcMode, CalcRequest};
use pob_poe1::calc::{Poe1CalcOutput, Poe1GameData, calculate_request};

use super::{calculate, query};
use crate::calc::dot::{dot_bundle, dot_group};
use crate::calc::fixtures::{START_NODE, rusted_sword};
use crate::{Node, Spec, TestResult, build_xml, tree};

const RESISTANT_ENEMY: &str = r#"<Input name="enemyLightningResist" number="50"/>"#;
const FORTIFIED: &str = r#"<Input name="buffFortification" boolean="true"/>"#;

fn in_mode(mode: CalcMode) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let (data, constants) = dot_bundle()?;
    let data = serde_json::from_value(serde_json::to_value(data)?)?;
    let tree = tree(&[START_NODE])?;
    let build = build_xml(&Spec {
        groups: &dot_group("", 1),
        config: &[RESISTANT_ENEMY, FORTIFIED],
        ..Spec::default()
    })?;
    let game = Poe1GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
    };
    let request = CalcRequest {
        mode,
        ..CalcRequest::default()
    };
    Ok(calculate_request(&build, &game, &request)?.output)
}

#[test]
fn only_effective_dps_includes_the_resistance_of_the_enemy() -> TestResult {
    assert_eq!(in_mode(CalcMode::Effective)?.stat("TotalDot"), 50.0);
    for mode in [CalcMode::Combat, CalcMode::Buffed, CalcMode::Unbuffed] {
        assert_eq!(in_mode(mode)?.stat("TotalDot"), 100.0);
    }
    Ok(())
}

#[test]
fn fortification_needs_combat() -> TestResult {
    for mode in [CalcMode::Effective, CalcMode::Combat] {
        assert_eq!(in_mode(mode)?.stat("FortificationStacks"), 20.0);
    }
    for mode in [CalcMode::Buffed, CalcMode::Unbuffed] {
        assert_eq!(in_mode(mode)?.stat("FortificationStacks"), 0.0);
    }
    Ok(())
}

#[test]
fn the_skill_flags_have_the_mode() -> TestResult {
    let flags = |mode| {
        let out = in_mode(mode)?;
        Ok::<_, Box<dyn std::error::Error>>(
            ["buffs", "combat", "effective"].map(|flag| out.skill.has_flag(flag)),
        )
    };
    assert_eq!(flags(CalcMode::Unbuffed)?, [false, false, false]);
    assert_eq!(flags(CalcMode::Buffed)?, [true, false, false]);
    assert_eq!(flags(CalcMode::Combat)?, [true, true, false]);
    assert_eq!(flags(CalcMode::Effective)?, [true, true, true]);
    Ok(())
}

#[test]
fn only_effective_dps_includes_the_boss_and_the_distance() -> TestResult {
    const BOSS: Node = Node(
        2,
        "Boss Hunter",
        "notable",
        &["+25% to Critical Strike Multiplier against Unique Enemies"],
    );
    const FAR: Node = Node(
        3,
        "Farther",
        "notable",
        &[
            "Projectiles gain Damage as they travel farther, dealing up to 40% more Damage with Hits and Ailments",
        ],
    );
    let gear = rusted_sword();
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[2, 3],
        config: &[
            r#"<Input name="enemyIsBoss" string="Pinnacle"/>"#,
            r#"<Input name="meleeDistance" number="70"/>"#,
        ],
        ..Spec::default()
    };
    let crit = query("CritMultiplier", ModType::Base, "skill");
    let damage = query("Damage", ModType::More, "skill");
    let totals = |mode| {
        let request = CalcRequest {
            mode,
            queries: &[&crit, &damage],
            ..CalcRequest::default()
        };
        let mods = calculate(&spec, &[START_NODE, BOSS, FAR], &request)?.mods;
        Ok::<_, Box<dyn std::error::Error>>([mods[0].total, mods[1].total])
    };
    assert_eq!(totals(CalcMode::Effective)?, [75.0, 1.4]);
    for mode in [CalcMode::Combat, CalcMode::Buffed, CalcMode::Unbuffed] {
        assert_eq!(totals(mode)?, [50.0, 1.0]);
    }
    Ok(())
}
