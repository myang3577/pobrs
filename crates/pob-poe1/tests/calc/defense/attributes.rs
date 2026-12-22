//! Attributes, their inherent bonuses, and the defenses that depend on other stats.

use pob_poe1::calc::calculate_build;

use crate::calc::fixtures::{START_NODE, assert_close, stats};
use crate::{Node, START, Spec, TestResult, build_xml, constants, data, tree};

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
        let out = calculate_build(&build, &passives, &data()?, &constants()?, crate::parser())?;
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

#[test]
fn a_fixed_evade_chance_does_not_depend_on_the_type_of_attack() -> TestResult {
    let out = stats(&["Cannot Evade Enemy Attacks"], &[])?;
    assert_eq!(out.stat("EvadeChance"), 0.0);
    assert!(!out.flags.contains_key("noSplitEvade"));
    Ok(())
}

#[test]
fn an_enemy_that_deals_damage_over_time_does_not_hit() -> TestResult {
    let config = r#"<Input name="enemyDamageType" string="DamageOverTime"/>"#;
    let out = stats(&[], &[config])?;
    for stat in ["AverageEvadeChance", "enemySkillTime", "EHPSurvivalTime"] {
        assert!(!out.stats.contains_key(stat), "{stat}");
    }
    Ok(())
}
