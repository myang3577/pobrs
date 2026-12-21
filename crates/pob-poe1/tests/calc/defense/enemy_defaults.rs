//! The numbers that empty enemy options stand for.

use pob_core::CalcRequest;
use pob_poe1::calc::{Poe1GameData, calculate_request};

use crate::calc::fixtures::START_NODE;
use crate::{Spec, TestResult, build_xml, constants, data, tree};

const PINNACLE: &str = r#"<Input name="enemyIsBoss" string="Pinnacle"/>"#;

/// The defaults of the enemy options `names` with the XML `inputs`.
fn defaults<const N: usize>(
    inputs: &[&str],
    names: [&str; N],
) -> Result<[Option<f64>; N], Box<dyn std::error::Error>> {
    let doc = build_xml(&Spec {
        config: inputs,
        ..Spec::default()
    })?;
    let (tree, data, constants) = (tree(&[START_NODE])?, data()?, constants()?);
    let game = Poe1GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
        parser: crate::parser(),
    };
    let request = CalcRequest {
        config_usage: true,
        ..CalcRequest::default()
    };
    let usage = calculate_request(&doc, &game, &request)?.config_usage;
    let usage = usage.ok_or("no config usage")?;
    Ok(names.map(|name| usage.enemy_defaults.get(name).copied()))
}

#[test]
fn the_boss_tier_sets_the_defaults_of_the_enemy_options() -> TestResult {
    let names = ["enemyFireResist", "enemyChaosResist", "enemyPhysicalDamage"];
    let [fire, chaos, pinnacle_damage] = defaults(&[PINNACLE], names)?;
    assert_eq!([fire, chaos], [Some(50.0), Some(30.0)]);
    assert_eq!(defaults(&[PINNACLE], ["enemyLevel"])?, [Some(84.0)]);
    let [fire, chaos, damage] = defaults(&[r#"<Input name="enemyIsBoss" string="None"/>"#], names)?;
    // The level table gives 100 base damage.
    assert_eq!([fire, chaos, damage], [Some(0.0), Some(0.0), Some(150.0)]);
    assert!(pinnacle_damage > damage);
    Ok(())
}

#[test]
fn a_boss_skill_sets_the_defaults_and_an_input_does_not() -> TestResult {
    let inputs = [
        PINNACLE,
        r#"<Input name="presetBossSkills" string="Atziri Flameblast"/>"#,
        r#"<Input name="enemySpeed" number="900"/>"#,
        r#"<Input name="enemyFireResist" number="10"/>"#,
        r#"<Input name="enemyLevel" number="70"/>"#,
    ];
    let names = [
        "enemySpeed",
        "enemyFirePen",
        "enemyFireResist",
        "enemyLevel",
    ];
    assert_eq!(
        defaults(&inputs, names)?,
        [Some(25000.0), Some(10.0), Some(50.0), Some(84.0)]
    );
    Ok(())
}
