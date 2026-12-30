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

fn series_fixture() -> Result<StatDescriptions, serde_json::Error> {
    serde_json::from_value(json!({
        "value_names": {},
        "scopes": {
            "skill": {
                "parent": null,
                "stat_index": {
                    "min_fire": 0, "max_fire": 0,
                    "const_stat": 1,
                    "projectiles": 2,
                    "more_dmg": 3,
                    "cwdt_chance": 4, "cwdt_threshold": 4,
                    "dual_a": 5, "dual_b": 5,
                    "paired_a": 6, "paired_b": 6
                },
                "descriptions": [
                    {
                        "stats": ["min_fire", "max_fire"],
                        "variants": [{
                            "limits": [[1, null], [1, null]],
                            "text": "Deals {0} to {1} Fire Damage",
                            "transforms": [],
                            "gem_quality": false
                        }]
                    },
                    {
                        "stats": ["const_stat"],
                        "variants": [{
                            "limits": [[1, null]],
                            "text": "{0}% chance to Ignite",
                            "transforms": [],
                            "gem_quality": false
                        }]
                    },
                    {
                        "stats": ["projectiles"],
                        "variants": [
                            {"limits": [[1, 1]], "text": "Fires 1 Projectile", "transforms": [], "gem_quality": false},
                            {"limits": [[2, null]], "text": "Fires {0} Projectiles", "transforms": [], "gem_quality": false}
                        ]
                    },
                    {
                        "stats": ["more_dmg"],
                        "variants": [
                            {"limits": [[1, null]], "text": "Deals {0}% more Damage", "transforms": [], "gem_quality": false},
                            {"limits": [[null, -1]], "text": "Deals {0}% less Damage", "transforms": [{"name": "negate", "stat": 0}], "gem_quality": false}
                        ]
                    },
                    {
                        "stats": ["cwdt_chance", "cwdt_threshold"],
                        "variants": [{
                            "limits": [[1, null], [1, null]],
                            "text": "{0}% chance to Trigger on {1} total Damage",
                            "transforms": [],
                            "gem_quality": false
                        }]
                    },
                    {
                        "stats": ["dual_a", "dual_b"],
                        "variants": [{
                            "limits": [[1, null], [1, null]],
                            "text": "{0}% for Normal\n{1}% for Rare\nConstant trailing note",
                            "transforms": [],
                            "gem_quality": false
                        }]
                    },
                    {
                        "stats": ["paired_a", "paired_b"],
                        "variants": [{
                            "limits": [[1, null], [1, null]],
                            "text": "Gains {0}% per second, up to {1}%",
                            "transforms": [],
                            "gem_quality": false
                        }]
                    }
                ]
            }
        }
    }))
}

#[test]
fn describe_series_extracts_only_varying_stats_and_handles_variant_switches()
-> Result<(), serde_json::Error> {
    let descriptions = series_fixture()?;
    let level = |pairs: &[(&str, f64)]| -> BTreeMap<String, f64> {
        pairs.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect()
    };
    let levels = vec![
        level(&[
            ("min_fire", 9.0),
            ("max_fire", 14.0),
            ("const_stat", 25.0),
            ("projectiles", 1.0),
            ("more_dmg", -15.0),
            ("cwdt_chance", 100.0),
            ("cwdt_threshold", 528.0),
            ("dual_a", 15.0),
            ("dual_b", 80.0),
            ("paired_a", 20.0),
            ("paired_b", 80.0),
        ]),
        level(&[
            ("min_fire", 1883.0),
            ("max_fire", 2825.0),
            ("const_stat", 25.0),
            ("projectiles", 3.0),
            ("more_dmg", 0.0),
            ("cwdt_chance", 100.0),
            ("cwdt_threshold", 3272.0),
            ("dual_a", 19.0),
            ("dual_b", 99.0),
            ("paired_a", 35.0),
            ("paired_b", 140.0),
        ]),
        level(&[
            ("min_fire", 2500.0),
            ("max_fire", 3500.0),
            ("const_stat", 25.0),
            ("projectiles", 4.0),
            ("more_dmg", 5.0),
            ("cwdt_chance", 100.0),
            ("cwdt_threshold", 4000.0),
            ("dual_a", 20.0),
            ("dual_b", 100.0),
            ("paired_a", 40.0),
            ("paired_b", 160.0),
        ]),
    ];
    let series =
        descriptions.describe_series(&levels, "skill", DescribeOptions::default(), transform);
    let headers: Vec<&str> = series.iter().map(|s| s.header.as_str()).collect();
    assert_eq!(
        headers,
        [
            "Deals # Fire Damage",
            "Fires # Projectiles",
            "Deals #% more Damage",
            "100% chance to Trigger on # total Damage",
            "#% for Normal",
            "#% for Rare",
            "Gains #% per second, up to #%",
        ]
    );
    let opt = |v: &[Option<&str>]| v.iter().map(|s| s.map(str::to_owned)).collect::<Vec<_>>();
    assert_eq!(
        series[0].values,
        opt(&[
            Some("9\u{2013}14"),
            Some("1,883\u{2013}2,825"),
            Some("2,500\u{2013}3,500")
        ])
    );
    assert_eq!(series[1].values, opt(&[Some("1"), Some("3"), Some("4")]));
    assert_eq!(series[2].values, opt(&[Some("-15%"), None, Some("+5%")]));
    assert_eq!(
        series[3].values,
        opt(&[Some("528"), Some("3,272"), Some("4,000")])
    );
    assert_eq!(
        series[4].values,
        opt(&[Some("15%"), Some("19%"), Some("20%")])
    );
    assert_eq!(
        series[5].values,
        opt(&[Some("80%"), Some("99%"), Some("100%")])
    );
    assert_eq!(
        series[6].values,
        opt(&[Some("20% / 80%"), Some("35% / 140%"), Some("40% / 160%")])
    );
    Ok(())
}
