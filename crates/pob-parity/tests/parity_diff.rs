//! Integration tests for `pob-parity` snapshot loading and differential comparisons.

use std::path::PathBuf;

use pob_core::Game;
use pob_parity::{
    GoldenSnapshot, MismatchKind, ParityTolerance, StatValue, build_scorecard, compare_snapshot,
};

fn smoke_fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/smoke_poe1.golden.json")
}

#[test]
fn golden_snapshot_matches_itself() {
    let golden = GoldenSnapshot::from_path(&smoke_fixture_path());
    assert!(golden.is_ok());
    let Ok(golden) = golden else {
        return;
    };
    assert_eq!(golden.game, Game::Poe1);

    let report = compare_snapshot(&golden, &golden.output, ParityTolerance::default());
    assert!(report.passed());
    assert_eq!(report.matched_keys, golden.output.len());
    assert_eq!(report.covered_keys, golden.output.len());
}

#[test]
fn detects_missing_non_finite_type_and_tolerance_mismatches() {
    let Ok(golden) = GoldenSnapshot::from_path(&smoke_fixture_path()) else {
        return;
    };
    let mut actual = golden.output.clone();
    actual.remove("Armour");
    actual.insert("CritChance".to_owned(), StatValue::Number(f64::NAN));
    actual.insert("LowLife".to_owned(), StatValue::Number(0.0));
    actual.insert("Life".to_owned(), StatValue::Number(5405.0));
    actual.insert("TotalDPS".to_owned(), StatValue::Number(1_250_000.500_05));

    let report = compare_snapshot(&golden, &actual, ParityTolerance::default());
    assert!(!report.passed());
    assert_eq!(report.mismatches.len(), 4);

    let kinds: Vec<(&str, &MismatchKind)> = report
        .mismatches
        .iter()
        .map(|m| (m.key.as_str(), &m.kind))
        .collect();
    assert!(kinds.contains(&("Armour", &MismatchKind::Missing)));
    assert!(kinds.contains(&("CritChance", &MismatchKind::NonFinite)));
    assert!(kinds.contains(&("LowLife", &MismatchKind::TypeMismatch)));
    assert!(kinds.contains(&("Life", &MismatchKind::ValueDiff)));

    let scorecard = build_scorecard(vec![report]);
    assert_eq!(scorecard.total_builds, 1);
    assert_eq!(scorecard.passed_builds, 0);
    assert_eq!(scorecard.top_mismatch_keys.len(), 4);
}
