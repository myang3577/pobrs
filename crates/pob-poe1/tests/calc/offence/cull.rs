//! Culling strike: combined DPS multipliers.

use crate::{Node, Spec, TestResult};

use crate::calc::dot::{ZERO_RESIST, dot_bundle, dot_group};
use crate::calc::fixtures::{START_NODE, assert_close, eval_main};

/// Calculates the 100 DPS test dot skill with one notable.
fn dot_with(
    lines: &'static [&'static str],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let (bundle, consts) = dot_bundle()?;
    let group = dot_group("", 1);
    eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2],
            groups: &group,
            config: &ZERO_RESIST,
            ..Spec::default()
        },
        &[START_NODE, Node(2, "Cull", "notable", lines)],
    )
}

#[test]
fn combined_dps_applies_ten_percent_cull() -> TestResult {
    let out = dot_with(&["Kill Enemies that have 10% or lower Life when Hit by your Skills"])?;
    assert_close(out.stat("CullMultiplier"), 100.0 / 90.0);
    assert_close(out.stat("CombinedDPS"), 100.0 * 100.0 / 90.0);
    assert_close(out.stat("CullingDPS"), 100.0 * (100.0 / 90.0 - 1.0));
    Ok(())
}

#[test]
fn combined_dps_applies_slayer_twenty_percent_cull() -> TestResult {
    let out = dot_with(&["Kill Enemies that have 20% or lower Life when Hit by your Skills"])?;
    assert_close(out.stat("CombinedDPS"), 125.0);
    assert_close(out.stat("CullingDPS"), 25.0);
    Ok(())
}

#[test]
fn full_cull_keeps_dps_finite() -> TestResult {
    let out = dot_with(&["Kill Enemies that have 100% or lower Life when Hit by your Skills"])?;
    assert!(out.stat("CullMultiplier").is_finite());
    assert!(out.stat("CombinedDPS").is_finite());
    assert!(out.stat("CullingDPS").is_finite());
    assert!(out.stat("CombinedDPS") >= 100.0);
    Ok(())
}

#[test]
fn no_cull_keeps_plain_dps() -> TestResult {
    let out = dot_with(&["+1 to Maximum Power Charges"])?;
    assert_close(out.stat("CullMultiplier"), 1.0);
    assert_close(out.stat("CombinedDPS"), 100.0);
    assert_close(out.stat("CullingDPS"), 0.0);
    Ok(())
}
