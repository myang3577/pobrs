//! The auras and heralds that affect the player, which upstream counts over all active skills,
//! disabled ones too (`CalcPerform.lua:2257`).

use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, eval_bundle, group};
use crate::{Node, Spec, TestResult};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// Armour of a build with the skill `id` and a passive with `lines`, without and with a passive
/// that disables spells.
fn armour(
    bundle: &pob_data_gen::game_data::GameDataBundle,
    id: &str,
    lines: &'static [&'static str],
) -> Res<[f64; 2]> {
    let nodes = [
        START_NODE,
        Node(2, "Check", "notable", lines),
        Node(3, "NoSpells", "notable", &["Your Spells are disabled"]),
    ];
    let mut armour = [0.0; 2];
    for (value, alloc) in armour.iter_mut().zip([&[2][..], &[2, 3]]) {
        let spec = Spec {
            nodes: alloc,
            groups: &group(&[id]),
            ..Spec::default()
        };
        *value = eval_bundle(&spec, &nodes, bundle)?.stat("Armour");
    }
    Ok(armour)
}

#[test]
fn a_disabled_herald_still_counts_as_a_herald() -> TestResult {
    let mut bundle = crate::data()?;
    add_skill(
        &mut bundle,
        &SkillSpec {
            types: &["Spell", "Herald", "Buff"],
            ..SkillSpec::spell("TestHerald", "herald_stat", [1.0, 1.0], "Armour")
        },
    )?;
    let lines = &[
        "+100 to Armour while affected by a Herald",
        "+50 to Armour for each Herald affecting you",
    ];
    assert_eq!(armour(&bundle, "TestHerald", lines)?, [150.0, 150.0]);
    Ok(())
}

#[test]
fn a_disabled_aura_still_counts_as_an_aura() -> TestResult {
    let lines = &["+10 to Armour for each of your Aura or Herald Skills affecting you"];
    // Determination gives 100 armour only when it is enabled.
    let bundle = crate::data()?;
    assert_eq!(armour(&bundle, "Determination", lines)?, [110.0, 10.0]);
    Ok(())
}
