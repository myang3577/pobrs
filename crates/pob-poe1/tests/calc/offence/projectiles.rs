//! Projectile counts of the main skill.

use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, eval_main, spell_group};
use crate::{Node, Spec, TestResult, constants, data};

/// The split count text of a projectile spell with `types` and a passive that adds two splits.
fn split_text(
    types: &'static [&'static str],
) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    let spell = SkillSpec {
        types,
        ..SkillSpec::spell("TestBolt", "spell_min_fire", [10.0, 10.0], "FireMin")
    };
    add_skill(&mut bundle, &spell)?;
    let node = Node(
        2,
        "Split",
        "notable",
        &["Projectiles Split towards +2 targets"],
    );
    let spec = Spec {
        nodes: &[2],
        groups: &spell_group("TestBolt", 1),
        ..Spec::default()
    };
    let out = eval_main(&bundle, &constants()?, &spec, &[START_NODE, node])?;
    Ok(out
        .text
        .get("SplitCountString")
        .cloned()
        .or_else(|| out.stats.get("SplitCountString").map(f64::to_string)))
}

#[test]
fn a_skill_that_cannot_split_shows_it() -> TestResult {
    // Upstream gives "Cannot split" to a skill with a fixed number of projectiles that has splits
    // (`CalcOffence.lua:1107-1113`), as for Sniper's Mark on the real build `2vz5a2ZMyfcl`.
    let fixed = split_text(&["Spell", "Projectile", "ProjectileNumber"])?;
    assert_eq!(fixed.as_deref(), Some("Cannot split"));
    assert_eq!(split_text(&["Spell", "Projectile"])?.as_deref(), Some("2"));
    Ok(())
}
