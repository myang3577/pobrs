//! Attributes, their inherent bonuses, and the defences that depend on other stats.

use pob_poe1::calc::calculate_build;

use crate::calc::fixtures::{START_NODE, assert_close};
use crate::{Node, START, Spec, TestResult, build_xml, constants, data, run, tree};

fn stats(
    lines: &'static [&'static str],
    config: &[&str],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let spec = Spec {
        nodes: &[2],
        config,
        ..Spec::default()
    };
    run(&spec, &[START_NODE, Node(2, "Lines", "normal", lines)])
}

#[test]
fn attribute_comparison_changes_another_attribute() -> TestResult {
    const LINE: &str = "50% increased Dexterity if Strength is higher than Intelligence";
    assert_eq!(stats(&[], &[])?.stat("Dex"), 14.0);
    assert_eq!(stats(&["+10 to Strength", LINE], &[])?.stat("Dex"), 21.0);
    Ok(())
}

#[test]
fn omniscience_takes_the_modifiers_of_the_attributes() -> TestResult {
    let out = stats(
        &[
            "Modifiers to Attributes instead apply to Omniscience",
            "+10 to Strength",
            "+5 to Dexterity and Intelligence",
            "+20 to all Attributes",
        ],
        &[],
    )?;
    // Each line counts once, and the attributes of the class do not change.
    assert_eq!(out.stat("Omni"), 35.0);
    assert_eq!(out.stat("Dex"), 14.0);
    Ok(())
}

#[test]
fn class_line_needs_a_passive_next_to_the_start_of_the_class() -> TestResult {
    let nodes = [
        START_NODE,
        Node(2, "Start", "normal", &["Marauder: +50 to Strength"]),
    ];
    let spec = Spec {
        nodes: &[2],
        ..Spec::default()
    };
    let strength = |edges: &[u32]| -> Result<f64, Box<dyn std::error::Error>> {
        let mut passives = tree(&nodes)?;
        passives.nodes[1].out_edges = edges.to_vec();
        let build = build_xml(&spec)?;
        let out = calculate_build(&build, &passives, &data()?, &constants()?)?;
        Ok(out.stat("Str"))
    };
    assert_eq!(strength(&[])?, 32.0);
    assert_eq!(strength(&[START])?, 82.0);
    Ok(())
}

#[test]
fn fortification_stacks_scale_other_modifiers() -> TestResult {
    // Stuns last a whole number of server ticks.
    let fortified = r#"<Input name="buffFortification" boolean="true"/>"#;
    let out = stats(
        &["4% increased Stun and Block Recovery per Fortification"],
        &[fortified],
    )?;
    assert_close(out.stat("FortificationStacks"), 20.0);
    assert_close(out.stat("StunDuration"), 0.198);
    Ok(())
}

#[test]
fn attacks_of_different_kinds_can_have_their_own_evade_chance() -> TestResult {
    const EVASION: &str = "+100 to Evasion Rating";
    let same = stats(&[EVASION], &[])?;
    assert_eq!(same.flags.get("noSplitEvade"), Some(&true));
    let split = stats(&[EVASION, "20% more chance to Evade Melee Attacks"], &[])?;
    assert_eq!(split.flags.get("splitEvade"), Some(&true));
    Ok(())
}
