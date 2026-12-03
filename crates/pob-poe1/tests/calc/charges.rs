//! Charge limits, config flags, and charge-based maximums.

use crate::{Node, Spec, TestResult, run, run_with_constants};

use crate::calc::fixtures::START_NODE;

#[test]
fn charges_follow_config_flags_overrides_and_limits() -> TestResult {
    let node = Node(
        2,
        "Charges",
        "notable",
        &[
            "+2 to Maximum Power Charges",
            "Maximum Endurance Charges is equal to Maximum Frenzy Charges",
        ],
    );
    let config = [
        r#"<Input name="usePowerCharges" boolean="true"/>"#,
        r#"<Input name="overridePowerCharges" number="2"/>"#,
        r#"<Input name="useFrenzyCharges" boolean="true"/>"#,
    ];
    let out = run_with_constants(
        &Spec {
            nodes: &[2],
            config: &config,
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    assert_eq!(out.stat("PowerChargesMax"), 5.0);
    assert_eq!(out.stat("PowerCharges"), 2.0);
    assert_eq!(out.stat("FrenzyCharges"), 3.0);
    assert_eq!(out.stat("EnduranceCharges"), 0.0);
    assert_eq!(out.stat("EnduranceChargesMax"), 3.0);
    assert_eq!(out.stat("TotalCharges"), 5.0);
    assert_eq!(out.stat("SiphoningChargesMax"), 0.0);
    assert_eq!(out.stat("RemovablePowerCharges"), 2.0);
    assert_eq!(out.stat("BrineChargesMax"), 3.0);
    assert_eq!(out.stat("PowerChargesDuration"), 10.0);
    Ok(())
}

#[test]
fn brutal_absorption_affliction_charges_start_at_zero() -> TestResult {
    let out = run(&Spec::default(), &[START_NODE])?;
    for name in ["BrutalCharges", "AbsorptionCharges", "AfflictionCharges"] {
        assert!(out.stats.contains_key(name), "{name} is missing");
        assert_eq!(out.stat(name), 0.0);
    }
    Ok(())
}

fn run_str_power_charges_case(
    lines: &'static [&'static str],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let node = Node(2, "StrCharges", "notable", lines);
    let plain = run(&Spec::default(), &[START_NODE])?;
    let scaled = run(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    let expected = plain.stat("PowerChargesMax") + (scaled.stat("Str") / 20.0).floor();
    assert!(expected > plain.stat("PowerChargesMax"));
    assert_eq!(scaled.stat("PowerChargesMax"), expected);
    Ok(scaled)
}

#[test]
fn charge_limits_use_attributes_from_the_later_pass() -> TestResult {
    let _scaled = run_str_power_charges_case(&["+1 to Maximum Power Charges per 20 Strength"])?;
    Ok(())
}

#[test]
fn frenzy_equal_to_power_charges_uses_the_final_power_maximum() -> TestResult {
    let scaled = run_str_power_charges_case(&[
        "+1 to Maximum Power Charges per 20 Strength",
        "Your Maximum Frenzy Charges is equal to your Maximum Power Charges",
    ])?;
    assert_eq!(
        scaled.stat("FrenzyChargesMax"),
        scaled.stat("PowerChargesMax")
    );
    Ok(())
}
