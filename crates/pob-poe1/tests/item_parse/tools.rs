//! Range helpers (`TestItemTools_spec.lua`).

use pob_poe1::item::{
    RangeInput, apply_range, apply_value_scalar, is_mod_line_scalable, is_zero_value_line,
};

/// One `applyRange` case: line, range, value scalar, base value scalar, expected text.
type Case = (&'static str, f64, f64, Option<f64>, &'static str);

const CASES: &[Case] = &[
    // Number without range
    ("+10 to maximum Life", 1.0, 1.0, None, "+10 to maximum Life"),
    ("+10 to maximum Life", 1.0, 1.5, None, "+15 to maximum Life"),
    ("+10 to maximum Life", 0.5, 1.0, None, "+10 to maximum Life"),
    ("+10 to maximum Life", 0.5, 1.5, None, "+15 to maximum Life"),
    // One range
    (
        "+(10-20) to maximum Life",
        1.0,
        1.0,
        None,
        "+20 to maximum Life",
    ),
    (
        "+(10-20) to maximum Life",
        1.0,
        1.5,
        None,
        "+30 to maximum Life",
    ),
    (
        "+(10-20) to maximum Life",
        0.5,
        1.0,
        None,
        "+15 to maximum Life",
    ),
    (
        "+(10-20) to maximum Life",
        0.5,
        1.5,
        None,
        "+22 to maximum Life",
    ),
    // Two ranges
    (
        "Adds (60-80) to (270-300) Physical Damage",
        1.0,
        1.0,
        None,
        "Adds 80 to 300 Physical Damage",
    ),
    (
        "Adds (60-80) to (270-300) Physical Damage",
        1.0,
        1.5,
        None,
        "Adds 120 to 450 Physical Damage",
    ),
    (
        "Adds (60-80) to (270-300) Physical Damage",
        0.5,
        1.0,
        None,
        "Adds 70 to 285 Physical Damage",
    ),
    (
        "Adds (60-80) to (270-300) Physical Damage",
        0.5,
        1.5,
        None,
        "Adds 105 to 427 Physical Damage",
    ),
    // Range with increased/reduced
    (
        "(10--10)% increased Charges per use",
        1.0,
        1.0,
        None,
        "10% reduced Charges per use",
    ),
    (
        "(10--10)% increased Charges per use",
        1.0,
        1.5,
        None,
        "15% reduced Charges per use",
    ),
    (
        "(10--10)% increased Charges per use",
        0.5,
        1.0,
        None,
        "0% increased Charges per use",
    ),
    (
        "(10--10)% increased Charges per use",
        0.5,
        1.5,
        None,
        "0% increased Charges per use",
    ),
    (
        "(10--10)% increased Charges per use",
        0.0,
        1.0,
        None,
        "10% increased Charges per use",
    ),
    (
        "(10--10)% increased Charges per use",
        0.0,
        1.5,
        None,
        "15% increased Charges per use",
    ),
    // Range with constant numbers after
    (
        "(15-20)% increased Cold Damage per 1% Cold Resistance above 75%",
        1.0,
        1.0,
        None,
        "20% increased Cold Damage per 1% Cold Resistance above 75%",
    ),
    (
        "(15-20)% increased Cold Damage per 1% Cold Resistance above 75%",
        1.0,
        1.5,
        None,
        "30% increased Cold Damage per 1% Cold Resistance above 75%",
    ),
    (
        "(15-20)% increased Cold Damage per 1% Cold Resistance above 75%",
        0.5,
        1.0,
        None,
        "18% increased Cold Damage per 1% Cold Resistance above 75%",
    ),
    (
        "(15-20)% increased Cold Damage per 1% Cold Resistance above 75%",
        0.5,
        1.5,
        None,
        "27% increased Cold Damage per 1% Cold Resistance above 75%",
    ),
    // High precision range
    (
        "Regenerate (66.7-75) Life per second",
        1.0,
        1.0,
        None,
        "Regenerate 75 Life per second",
    ),
    (
        "Regenerate (66.7-75) Life per second",
        1.0,
        1.5,
        None,
        "Regenerate 112.5 Life per second",
    ),
    (
        "Regenerate (66.7-75) Life per second",
        0.5,
        1.0,
        None,
        "Regenerate 70.9 Life per second",
    ),
    (
        "Regenerate (66.7-75) Life per second",
        0.5,
        1.5,
        None,
        "Regenerate 106.3 Life per second",
    ),
    // Range with plus sign that is removed when negative
    (
        "+(-25-50)% to Fire Resistance",
        1.0,
        1.0,
        None,
        "+50% to Fire Resistance",
    ),
    (
        "+(-25-50)% to Fire Resistance",
        1.0,
        1.5,
        None,
        "+75% to Fire Resistance",
    ),
    (
        "+(-25-50)% to Fire Resistance",
        0.0,
        1.0,
        None,
        "-25% to Fire Resistance",
    ),
    (
        "+(-25-50)% to Fire Resistance",
        0.0,
        1.5,
        None,
        "-37% to Fire Resistance",
    ),
    // Fallback scaling
    (
        "+(10-20) to unsupported value",
        1.0,
        1.0,
        Some(1.22),
        "+24 to unsupported value",
    ),
    (
        "+(10-20) to unsupported value",
        1.0,
        1.5,
        Some(1.22),
        "+36 to unsupported value",
    ),
    // Formatting which doesn't result in zero value
    (
        "0.1 metres to Weapon Range per 10% Quality",
        1.0,
        1.0,
        Some(1.0),
        "0.1 metres to Weapon Range per 10% Quality",
    ),
    (
        "0.1 metres to Weapon Range per 10% Quality",
        0.5,
        1.0,
        Some(1.0),
        "0.1 metres to Weapon Range per 10% Quality",
    ),
];

#[test]
fn apply_range_matches_upstream_cases() {
    for (line, range, value_scalar, base, expected) in CASES {
        let result = apply_range(line, RangeInput::One(*range), *value_scalar, *base);
        assert_eq!(
            &result, expected,
            "applyRange({line:?}, {range}, {value_scalar}, {base:?})"
        );
    }
}

#[test]
fn per_range_roll_positions() {
    let line = "Adds (60-80) to (270-300) Physical Damage";
    let result = apply_range(line, RangeInput::Each(&[0.0, 1.0]), 1.0, None);
    assert_eq!(result, "Adds 60 to 300 Physical Damage");
    // Missing entries default to 0.5.
    let result = apply_range(line, RangeInput::Each(&[1.0]), 1.0, None);
    assert_eq!(result, "Adds 80 to 285 Physical Damage");
}

#[test]
fn detects_scalability_after_resolving_ranges() {
    assert!(is_mod_line_scalable(
        "+(10-20) to maximum Life",
        RangeInput::One(1.0),
        1.0
    ));
}

#[test]
fn value_scalar_skips_following_dot() {
    assert_eq!(
        apply_value_scalar("10% increased Damage", 1.5, None, 1, None),
        "15% increased Damage"
    );
    assert_eq!(
        apply_value_scalar("5.5 metres", 1.0, None, 1, Some(1)),
        "5.5 metres"
    );
    assert_eq!(
        apply_value_scalar("1.5 metres", 2.0, None, 1, Some(1)),
        "3 metres"
    );
}

#[test]
fn zero_value_lines_are_hidden() {
    assert!(is_zero_value_line("0% increased Damage"));
    assert!(is_zero_value_line("+0 to maximum Life"));
    assert!(is_zero_value_line("Adds 0-0 Fire Damage"));
    assert!(is_zero_value_line("Adds 0 to 0 Fire Damage"));
    assert!(!is_zero_value_line("Adds 0 to 5 Fire Damage"));
    assert!(!is_zero_value_line("+10 to maximum Life"));
}
