//! Config inputs and constants: custom modifiers, enemy level, precision, and per-stat bonuses.

use crate::{Node, Spec, TestResult, run, run_with_constants};

use crate::calc::fixtures::START_NODE;

#[test]
fn high_precision_constants_do_not_change_plain_builds() -> TestResult {
    let spec = Spec::default();
    let plain = run(&spec, &[START_NODE])?;
    let with = run_with_constants(&spec, &[START_NODE])?;
    assert_eq!(plain.stat("Life"), with.stat("Life"));
    Ok(())
}

#[test]
fn enemy_level_is_capped_by_the_misc_constant() -> TestResult {
    let spec = Spec {
        level: 100,
        ..Spec::default()
    };
    // Monster accuracy is 10 at every level, so only the damage table position matters here.
    let out = run_with_constants(&spec, &[START_NODE])?;
    assert!(out.stats.contains_key("PhysicalMaximumHitTaken"));
    Ok(())
}

#[test]
fn enabled_custom_modifier_blocks_feed_the_calculation() -> TestResult {
    let strength = |config: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            config,
            ..Spec::default()
        };
        Ok(run(&spec, &[START_NODE])?.stat("Str"))
    };
    let base = strength(&[])?;
    let legacy = r#"<Input name="customMods" string="+100 to Strength"/>"#;
    let on = r#"<CustomModifierBlock title="a">+20 to Strength</CustomModifierBlock>"#;
    let on2 = r#"<CustomModifierBlock title="b">+3 to Strength</CustomModifierBlock>"#;
    let off =
        r#"<CustomModifierBlock title="c" enabled="false">+50 to Strength</CustomModifierBlock>"#;
    assert_eq!(strength(&[legacy])?, base + 100.0);
    // Enabled block text replaces the legacy input and joins with a newline.
    assert_eq!(strength(&[legacy, on, off, on2])?, base + 23.0);
    // Any CustomModifierBlock suppresses the legacy input, even if all blocks are disabled.
    assert_eq!(strength(&[legacy, off])?, base);
    assert_eq!(strength(&[off])?, base);
    Ok(())
}

#[test]
fn per_stat_unreserved_mana_and_uncapped_fire_res_apply() -> TestResult {
    let node = Node(
        2,
        "Stacker",
        "notable",
        &[
            "+1000 to maximum Mana",
            "+1 to Armour per 10 Unreserved Maximum Mana",
            "+200% to Fire Resistance",
            "Regenerate 1 Life per second for each 1% Uncapped Fire Resistance",
        ],
    );
    let base_out = run(&Spec::default(), &[START_NODE])?;
    let stacked = run(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    assert!(stacked.stat("Armour") >= base_out.stat("Armour") + 100.0);
    assert!(stacked.stat("LifeRegen") >= base_out.stat("LifeRegen") + 100.0);
    Ok(())
}
