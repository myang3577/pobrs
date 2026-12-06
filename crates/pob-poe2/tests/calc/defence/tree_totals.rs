//! Tree-only totals (`Spec:*`) read with a `Tree` source filter.

use crate::{NO_QUESTS, build, num, run_with_constants};

#[test]
fn tree_evasion_total_keeps_runtime_conditions_and_skips_config_flags() -> Result<(), String> {
    // `Channelling` is a runtime condition, so the matching config checkbox must not hide it.
    let config = format!(
        "{NO_QUESTS}<Input name=\"conditionChannelling\" boolean=\"true\"/>\
         <Input name=\"multiplierChannelling\" number=\"1\"/>"
    );
    let out = run_with_constants(&build(1, "1,14,15", "", "", &config)?)?;
    assert_eq!(num(&out, "Spec:EvasionInc"), 25.0 + 40.0);

    // Without the runtime condition, the config flag alone does not count as a tree condition.
    let config = format!("{NO_QUESTS}<Input name=\"conditionChannelling\" boolean=\"true\"/>");
    let out = run_with_constants(&build(1, "1,14,15", "", "", &config)?)?;
    assert_eq!(num(&out, "Spec:EvasionInc"), 25.0);
    Ok(())
}

#[test]
fn surrounded_needs_the_minimum_enemy_count_to_drop_to_one() -> Result<(), String> {
    let spec = |nodes: &str, extra_cfg: &str| -> Result<f64, String> {
        let cfg = format!("{NO_QUESTS}{extra_cfg}");
        let out = run_with_constants(&build(1, nodes, "", "", &cfg)?)?;
        Ok(num(&out, "Spec:EvasionInc"))
    };
    assert_eq!(spec("1,16", "")?, 0.0);
    assert_eq!(spec("1,16,17", "")?, 30.0);
    // An enemy beyond the surrounded radius (default 30) turns `Surrounded` off.
    let far = "<Input name=\"enemyDistance\" number=\"50\"/>";
    assert_eq!(spec("1,16,17", far)?, 0.0);
    Ok(())
}
