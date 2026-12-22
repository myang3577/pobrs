//! Tests of the game-neutral stat describer.

use std::collections::BTreeMap;

use serde_json::json;

use super::{DescribeOptions, NumberFormat, StatDescriptions, StatReminder, StatValue};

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
        .describe(
            &stats,
            "skill",
            DescribeOptions {
                quality,
                ruthless: false,
            },
            transform,
        )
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

#[test]
fn attaches_reminders_from_winning_variant_respecting_ruthless_and_dnt() -> TestResult {
    let descriptions: StatDescriptions = serde_json::from_value(json!({
        "value_names": {},
        "reminder_texts": {
            "ReminderTextOnslaught": {
                "text": "(Onslaught standard)",
                "ruthless_text": "(Onslaught ruthless)"
            },
            "ReminderTextDnt": {"text": "[DNT] (Internal)"},
            "ReminderTextMulti": {"text": "(Multi-line note)"}
        },
        "scopes": {
            "skill": {
                "parent": null,
                "stat_index": {"onslaught_stat": 0, "multi_stat": 1},
                "descriptions": [
                    {
                        "stats": ["onslaught_stat"],
                        "variants": [{
                            "limits": [[1, null]],
                            "text": "Gain Onslaught",
                            "transforms": [],
                            "gem_quality": false,
                            "reminder_ids": ["ReminderTextDnt", "ReminderTextOnslaught"]
                        }]
                    },
                    {
                        "stats": ["multi_stat"],
                        "variants": [{
                            "limits": [[1, null]],
                            "text": "First line\\nSecond line",
                            "transforms": [],
                            "gem_quality": false,
                            "reminder_ids": ["ReminderTextMulti"]
                        }]
                    }
                ]
            }
        }
    }))?;
    let stats = BTreeMap::from([
        ("onslaught_stat".to_owned(), 1.0),
        ("multi_stat".to_owned(), 1.0),
    ]);

    let standard = descriptions.describe(
        &stats,
        "skill",
        DescribeOptions {
            quality: false,
            ruthless: false,
        },
        transform,
    );
    assert_eq!(standard.len(), 3);
    assert_eq!(
        standard[0].reminders,
        [StatReminder {
            id: "ReminderTextOnslaught".to_owned(),
            text: "(Onslaught standard)".to_owned(),
        }]
    );
    // Split variants attach their reminders only to the last emitted line.
    assert_eq!(standard[1].reminders, [] as [StatReminder; 0]);
    assert_eq!(
        standard[2].reminders,
        [StatReminder {
            id: "ReminderTextMulti".to_owned(),
            text: "(Multi-line note)".to_owned(),
        }]
    );

    let ruthless = descriptions.describe(
        &stats,
        "skill",
        DescribeOptions {
            quality: false,
            ruthless: true,
        },
        transform,
    );
    assert_eq!(
        ruthless[0].reminders,
        [StatReminder {
            id: "ReminderTextOnslaught".to_owned(),
            text: "(Onslaught ruthless)".to_owned(),
        }]
    );
    Ok(())
}
