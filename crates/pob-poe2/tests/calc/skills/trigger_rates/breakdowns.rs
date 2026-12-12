//! Breakdowns of trigger rates in the Calcs tab (`CalcTriggers.lua`).

use pob_poe2::calc::CalcOutput;
use serde_json::json;

use super::{CRIT_SUPPORT, eval_meta_with, spell, triggered_skills, with_level};
use crate::common::builders::{calcs_fixture, tree_and_constants};

fn lines<'a>(out: &'a CalcOutput, name: &str) -> &'a [String] {
    out.breakdowns.as_ref().map_or(&[], |b| b.lines_of(name))
}

#[test]
fn a_critical_hit_trigger_shows_the_cooldown_the_source_and_the_chance() -> Result<(), String> {
    let (skills, xml) = triggered_skills("HollowResonancePlayer", Some(0.5), 10.0);
    let (tree, constants) = tree_and_constants(&[])?;
    let none = json!([]);
    let config = r#"<Input name="enemyFireResist" number="0"/>"#;
    let out = calcs_fixture(
        &tree,
        &constants,
        (&none, &none, &skills),
        ("", &xml, config),
    )?;
    // `defaultTriggerHandler` (`CalcTriggers.lua:776-905`): the cooldown of 0.5 seconds rounds
    // up to 16 server ticks of 0.033 seconds.
    assert_eq!(
        lines(&out, "TriggerRateCap"),
        [
            "0.50 ^8(base cooldown of triggered skill)",
            "/ 1.00 ^8(increased/reduced cooldown recovery)",
            "= 0.5000 ^8(final cooldown of triggered skill)",
            "",
            "0.528 ^8(adjusted for server tick rate)",
            "^8(extra ICDR of 2% would reach next breakpoint)",
            "",
            "Trigger rate:",
            "1 / 0.528",
            "= 1.89 ^8per second",
        ]
    );
    assert_eq!(
        lines(&out, "EffectiveSourceRate"),
        [
            "1.00 ^8(Source cast rate)",
            "= 1.00 ^8(Effective source rate)"
        ]
    );
    assert_eq!(
        lines(&out, "SkillTriggerRate"),
        [
            "100% ^8(Base chance)",
            "x 10.00% ^8(Source crit chance)",
            "= 10.00% ^8(Effective chance to trigger)",
            "",
            "1.00 ^8(Effective source rate)",
            "/ 10.00 ^8(Estimated impact of cooldown alignment and trigger chance)",
            "= 0.10 ^8per second",
        ]
    );
    Ok(())
}

#[test]
fn a_meta_gem_shows_its_energy_and_the_critical_hits_that_fill_it() -> Result<(), String> {
    let source = with_level(spell("Source"), "crit_chance", 10.0);
    let first = spell("First");
    let out = eval_meta_with(CRIT_SUPPORT, &["First"], "", &first, &source, true)?;
    // `metaGemTriggerHandler` (`CalcTriggers.lua:572-631`): one hit per second with 10% critical
    // hit chance, and 20 Energy per critical hit, the Monster Power of a unique enemy.
    assert_eq!(
        lines(&out, "MaxEnergy"),
        [
            "Energy cost of each socketed skill (100 per second of base cast time, 200 per \
             second of added total cast time):",
            "+ 100 ^8(First)",
            "= 100 ^8(maximum Energy)",
        ]
    );
    assert_eq!(
        lines(&out, "EnergyPerSecond"),
        [
            "20.00 ^8(base Energy per Critical Hit from Source)",
            "^8(Monster Power x unmitigated Critical Hit damage / enemy Ailment Threshold, up to \
             Monster Power)",
            "x 0.10 ^8(Critical Hits per second)",
            "= 2.00 ^8(Energy per second)",
        ]
    );
    assert_eq!(
        lines(&out, "SkillTriggerRate"),
        [
            "0.10 ^8(Critical Hits per second)",
            "/ 5 ^8(Critical Hits to reach 100 maximum Energy)",
            "= 0.02 ^8per second",
        ]
    );
    Ok(())
}
