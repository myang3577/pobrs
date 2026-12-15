//! Tests of the game-neutral stat describer.

use std::collections::BTreeMap;

use serde_json::json;

use super::{NumberFormat, StatDescriptions, StatValue};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn descriptions() -> Result<StatDescriptions, serde_json::Error> {
    serde_json::from_value(json!({
        "value_names": {},
        "scopes": {
            "base": {"parent": null, "stat_index": {"damage_+%": 0, "duration_ms": 1, "hidden": 2},
                "descriptions": [
                    {"stats": ["damage_+%"], "variants": [
                        {"limits": [[1, null]], "text": "{0}% increased Damage", "transforms": [],
                            "gem_quality": false},
                        {"limits": [[null, -1]], "text": "{0}% reduced Damage",
                            "transforms": [{"name": "negate", "stat": 0}], "gem_quality": false}]},
                    {"stats": ["duration_ms"], "variants": [
                        {"limits": [[null, null]], "text": "Lasts {0} seconds\\nCannot stack",
                            "transforms": [{"name": "milliseconds_to_seconds", "stat": 0}],
                            "gem_quality": false}]},
                    {"stats": ["hidden"], "variants": []}]},
            "skill": {"parent": "base", "stat_index": {"min_fire": 0, "max_fire": 0, "quality": 1},
                "descriptions": [
                    {"stats": ["min_fire", "max_fire"], "variants": [
                        {"limits": [[null, null], [null, null]],
                            "text": "Deals {0} to {1} Fire Damage", "transforms": [],
                            "gem_quality": false}]},
                    {"stats": ["quality"], "variants": [
                        {"limits": [{"not": 0}], "text": "{0:+d}% to Quality", "transforms": [],
                            "gem_quality": true},
                        {"limits": [{"not": 0}], "text": "Quality {:+d}%%", "transforms": [],
                            "gem_quality": false}]}]},
        },
    }))
}

fn transform(name: &str, value: &mut StatValue) {
    match name {
        "negate" => value.map(None, |v| -v),
        "milliseconds_to_seconds" => value.map(Some(NumberFormat::General), |v| v / 1000.0),
        _ => {}
    }
}

fn describe(stats: &[(&str, f64)], quality: bool) -> Result<Vec<String>, serde_json::Error> {
    let stats: BTreeMap<String, f64> = stats.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect();
    Ok(descriptions()?
        .describe(&stats, "skill", quality, transform)
        .into_iter()
        .map(|line| line.text)
        .collect())
}

#[test]
fn describes_parent_scope_stats_before_the_scope_stats() -> TestResult {
    let lines = describe(
        &[
            ("min_fire", 10.0),
            ("max_fire", 20.5),
            ("damage_+%", -15.0),
            ("hidden", 1.0),
        ],
        false,
    )?;
    assert_eq!(lines, ["15% reduced Damage", "Deals 10 to 20 Fire Damage"]);
    Ok(())
}

#[test]
fn splits_lines_and_applies_value_functions() -> TestResult {
    let lines = describe(&[("duration_ms", 2500.0), ("unknown", 3.0)], false)?;
    assert_eq!(lines, ["Lasts 2.5 seconds", "Cannot stack"]);
    Ok(())
}

#[test]
fn gem_quality_variants_match_only_for_quality() -> TestResult {
    assert_eq!(describe(&[("quality", 5.0)], true)?, ["+5% to Quality"]);
    assert_eq!(describe(&[("quality", 5.0)], false)?, ["Quality 5%"]);
    assert_eq!(describe(&[("quality", 0.0)], true)?, Vec::<String>::new());
    Ok(())
}
