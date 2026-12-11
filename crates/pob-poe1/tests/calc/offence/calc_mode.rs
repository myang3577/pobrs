//! Calculation modes of the Calcs tab.

use pob_core::{CalcMode, CalcRequest};
use pob_poe1::calc::{Poe1CalcOutput, Poe1GameData, calculate_request};

use crate::calc::dot::{dot_bundle, dot_group};
use crate::calc::fixtures::START_NODE;
use crate::{Spec, TestResult, build_xml, tree};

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
