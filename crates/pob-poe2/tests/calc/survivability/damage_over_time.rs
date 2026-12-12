//! Damage over time that the modifiers of the character deal to it.

use super::eval_mods;
use serde_json::json;

use crate::common::builders::num;
use crate::common::calcs_output;

#[test]
fn damage_taken_per_second_lowers_the_net_recovery() -> Result<(), String> {
    let out = eval_mods(&["100 Chaos Damage taken per second"])?;
    assert_eq!(num(&out, "ChaosBuildDegen")?, 100.0);
    assert_eq!(num(&out, "TotalBuildDegen")?, 100.0);
    assert_eq!(
        num(&out, "NetLifeRegen")?,
        num(&out, "LifeRegenRecovery")? - 100.0
    );
    Ok(())
}

#[test]
fn resistance_lowers_the_damage_taken_per_second() -> Result<(), String> {
    let out = eval_mods(&[
        "100 Chaos Damage taken per second",
        "+25% to Chaos Resistance",
    ])?;
    assert_eq!(num(&out, "TotalBuildDegen")?, 75.0);
    Ok(())
}

#[test]
fn the_breakdowns_show_the_damage_taken_per_second_and_the_net_recovery() -> Result<(), String> {
    let mods = r#"<CustomModifierBlock title="T" enabled="true">100 Chaos Damage taken per second</CustomModifierBlock>"#;
    let out = calcs_output(&json!({}), "", "", mods)?;
    let breakdown = |name: &str| {
        let b = out.breakdowns.as_ref().and_then(|b| b.get(name));
        b.cloned().ok_or_else(|| format!("no breakdown {name}"))
    };
    let rows = |name: &str| breakdown(name).map(|b| b.tables[0].rows.clone());
    // `CalcDefence.lua:3839-3991`.
    assert_eq!(
        rows("TotalBuildDegen")?,
        [["Chaos", "Chaos", "100.0", "x 100.00%", "x 1.00", "100.0"]]
    );
    assert_eq!(
        rows("ChaosBuildDegen")?,
        [["Chaos", "100.0", "x 100.00%", "x 1.00", "100.0"]]
    );
    let regen = num(&out, "LifeRegenRecovery")?;
    let life = breakdown("NetLifeRegen")?;
    assert_eq!(life.tables[0].label.as_deref(), Some("Total Life Degen"));
    assert_eq!(life.tables[0].rows, [["Chaos", "100.00"]]);
    assert_eq!(
        life.lines,
        [
            format!("{regen:.1} ^8(total life regen)"),
            "- 100.0 ^8(total life degen)".to_owned(),
            format!("= {:.1}", regen - 100.0),
        ]
    );
    assert_eq!(
        breakdown("NetWardRegen")?.lines,
        ["0.0 ^8(total runic ward regen)"]
    );
    let total = breakdown("TotalNetRegen")?.lines;
    assert_eq!(total[3], "+ Net Runic Ward Regen: 0.0");
    assert_eq!(total.len(), 5);
    Ok(())
}
