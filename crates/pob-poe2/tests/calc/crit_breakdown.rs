//! Breakdowns of the critical hit chance and the critical damage bonus.

use pob_core::CalcMode;
use pob_core::breakdown::StatBreakdown;
use pob_poe2::calc::{Poe2GameData, stat_breakdown};
use serde_json::json;

use crate::breakdown::{TestResult, data_with_skill, set_skill};
use crate::common::builders::mapped_skill;
use crate::{build, tree};

/// Crit chance breakdown of a spell with a 5% base crit chance and 50% increased crit chance.
fn crit_breakdown(
    inputs: &str,
    custom_mods: &str,
) -> Result<StatBreakdown, Box<dyn std::error::Error>> {
    crit_breakdown_in(CalcMode::Effective, inputs, custom_mods)
}

fn crit_breakdown_in(
    mode: CalcMode,
    inputs: &str,
    custom_mods: &str,
) -> Result<StatBreakdown, Box<dyn std::error::Error>> {
    practice_spell_breakdown(mode, "CritChance", inputs, custom_mods)
}

/// Breakdown of `stat` of the spell of [`crit_breakdown`].
fn practice_spell_breakdown(
    mode: CalcMode,
    stat: &str,
    inputs: &str,
    custom_mods: &str,
) -> Result<StatBreakdown, Box<dyn std::error::Error>> {
    let tree = tree()?;
    let mut skill = mapped_skill(
        "PracticeSpell",
        Some(1.0),
        &["Spell"],
        &["spell", "hit"],
        &json!([]),
        &json!({}),
    );
    skill["levels"][0]["crit_chance"] = json!(5.0);
    let data = data_with_skill(skill)?;
    let config = format!(
        r#"{inputs}<Input name="customMods" string="{custom_mods}&#10;50% increased Critical Hit Chance"/>"#
    );
    let mut doc = build(1, "1", "", "", &config)?;
    set_skill(&mut doc, "PracticeSpell", false)?;
    let input = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: &crate::constants()?,
        conquest_source: None,
    };
    stat_breakdown(&doc, &input, mode, stat)?.ok_or_else(|| format!("no {stat}").into())
}

#[test]
fn critical_chance_uses_the_base_override_before_scaling() -> TestResult {
    let crit = crit_breakdown("", "Base Critical Hit Chance for Spells is 20%")?;
    assert_eq!(crit.base_total, 20.0);
    assert_eq!(crit.inc_total, 50.0);
    assert_eq!(crit.override_value, None);
    assert_eq!(crit.final_value, 30.0);
    assert!(
        crit.entries
            .iter()
            .any(|row| row.primary && row.source == "Custom" && row.mod_name == "CritChanceBase")
    );
    Ok(())
}

#[test]
fn critical_weakness_adds_after_scaling() -> TestResult {
    let weak = r#"<Input name="conditionEnemyCriticalWeakness" boolean="true"/>"#;
    let crit = crit_breakdown(weak, "")?;
    assert_eq!((crit.base_total, crit.inc_total), (5.0, 50.0));
    assert_eq!(crit.post_scaling_total, 10.0);
    assert_eq!(crit.final_value, 17.5);
    assert!(
        crit.entries
            .iter()
            .any(|row| !row.primary && row.source == "Critical Weakness")
    );
    Ok(())
}

#[test]
fn only_effective_dps_includes_the_crit_chance_of_the_enemy() -> TestResult {
    let weak = r#"<Input name="conditionEnemyCriticalWeakness" boolean="true"/>"#;
    for (mode, chance) in [(CalcMode::Effective, 17.5), (CalcMode::Combat, 7.5)] {
        assert_eq!(crit_breakdown_in(mode, weak, "")?.final_value, chance);
    }
    Ok(())
}

#[test]
fn inevitable_critical_hits_halve_the_bonus_for_each_failed_roll() -> TestResult {
    let multiplier = practice_spell_breakdown(
        CalcMode::Effective,
        "CritMultiplier",
        "",
        "Inevitable Critical Hits",
    )?;
    // 7.5% crit chance. Upstream 1.0 `data.inevitableCritDamageBonusPerReroll` is -50: the first
    // roll gives the full bonus, the second half of it, and the third none.
    // 0.075 + 0.5 x 0.925 x 0.075 = 0.1097, so 89% less Critical Damage Bonus.
    assert!(
        (multiplier.final_value - 1.11).abs() < 1e-9,
        "{}",
        multiplier.final_value
    );
    Ok(())
}
