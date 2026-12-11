use super::super::node_power::types::{PowerStat, normalize_zero, read_resolved};
use super::types::{AnointRankEntry, anoint_deltas, sort_entries};
use crate::UnifiedCalcOutput;

#[test]
fn numeric_hygiene_baseline_lock_zero_normalization_and_relative_delta_guards() {
    // Baseline key locking: CombinedDps falls back to TotalDPS only when CombinedDPS is absent.
    let no_combined = UnifiedCalcOutput::poe1_stats([("TotalDPS", 100.0), ("TotalEHP", 500.0)]);
    let resolved = PowerStat::resolve_all(&no_combined);
    assert_eq!(
        resolved[PowerStat::CombinedDps.index()],
        Some(("TotalDPS", 100.0))
    );
    assert_eq!(resolved[PowerStat::Ehp.index()], Some(("TotalEHP", 500.0)));

    // Candidate that adds CombinedDPS still reads the baseline-locked TotalDPS key.
    let candidate_out = UnifiedCalcOutput::poe1_stats([
        ("TotalDPS", 120.0),
        ("CombinedDPS", 9999.0),
        ("TotalEHP", 550.0),
    ]);
    let after = read_resolved(&candidate_out, &resolved);
    assert_eq!(after[PowerStat::CombinedDps.index()], Some(120.0));

    // Present but non-finite CombinedDPS does not fall back to TotalDPS.
    let nan_combined =
        UnifiedCalcOutput::poe1_stats([("CombinedDPS", f64::NAN), ("TotalDPS", 100.0)]);
    assert_eq!(PowerStat::CombinedDps.resolve(&nan_combined), None);

    // -0.0 normalization on baseline, delta, and relative_delta.
    let neg_zero = UnifiedCalcOutput::poe1_stats([("Life", -0.0)]);
    let (_, base) = PowerStat::Life.resolve(&neg_zero).unwrap_or(("", f64::NAN));
    assert!(!base.is_sign_negative());
    assert!(!normalize_zero(-0.0).is_sign_negative());

    let (delta, rel) = anoint_deltas(100.0, 100.0).unwrap_or((f64::NAN, None));
    assert_eq!(delta, 0.0);
    assert!(!delta.is_sign_negative());
    assert_eq!(rel, Some(0.0));
    assert!(rel.is_some_and(|r| !r.is_sign_negative()));

    // Zero, negative, non-finite, or overflow ratios yield `relative_delta == None`.
    assert_eq!(anoint_deltas(0.0, 50.0), Some((50.0, None)));
    assert_eq!(anoint_deltas(-10.0, 20.0), Some((30.0, None)));
    assert_eq!(
        anoint_deltas(f64::MIN_POSITIVE, f64::MAX),
        Some((f64::MAX, None))
    );
    assert_eq!(anoint_deltas(f64::NAN, 10.0), None);
    assert_eq!(anoint_deltas(10.0, f64::INFINITY), None);

    // Deterministic tie-breaking: delta desc, name asc, node_id asc.
    let entry = |node_id, name: &str, delta| AnointRankEntry {
        node_id,
        name: name.to_owned(),
        stats: Vec::new(),
        recipe: Vec::new(),
        delta,
        relative_delta: None,
    };
    let mut entries = vec![
        entry(20, "Same", 10.0),
        entry(5, "Same", 10.0),
        entry(1, "Beta", 10.0),
        entry(2, "Alpha", 10.0),
        entry(99, "Top", 25.0),
    ];
    sort_entries(&mut entries);
    let order: Vec<(u32, &str)> = entries
        .iter()
        .map(|e| (e.node_id, e.name.as_str()))
        .collect();
    assert_eq!(
        order,
        [
            (99, "Top"),
            (2, "Alpha"),
            (1, "Beta"),
            (5, "Same"),
            (20, "Same"),
        ]
    );
}
