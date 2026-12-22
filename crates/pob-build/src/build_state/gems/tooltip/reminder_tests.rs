//! Tests for `PoE` 1 gem and granted-skill tooltip reminder texts: attachment, deduplication,
//! Ruthless wording, `[DNT]` filtering, quality previews, and `PoE` 2 non-interference.

use std::path::Path;

use pob_core::Game;
use serde_json::{Value, json};

use super::GemTooltipLine;
use super::tests::{SCOPE, TestResult, gem, skill};
use crate::build_state::gems::GemPick;
use crate::tests::{data_with_tree, game_data, tree_fixture};
use crate::{BuildState, GameData};

fn line_text(line: &GemTooltipLine) -> String {
    line.spans.iter().map(|span| span.text.as_str()).collect()
}

fn reminders_of<'a>(lines: &'a [GemTooltipLine], contains: &str) -> Option<&'a [String]> {
    lines
        .iter()
        .find(|line| line_text(line).contains(contains))
        .map(|line| line.reminders.as_slice())
}

fn all_reminders(lines: &[GemTooltipLine]) -> Vec<&str> {
    lines
        .iter()
        .flat_map(|line| line.reminders.iter().map(String::as_str))
        .collect()
}

fn synthetic_descriptions() -> Value {
    json!({
        "value_names": {},
        "reminder_texts": {
            "ReminderTextImpale": {"text": "(Impale reminder)"},
            "ReminderTextOnslaught": {
                "text": "(Onslaught grants 20% increased Attack, Cast, and Movement Speed)",
                "ruthless_text": "(Onslaught grants 20% increased Attack and Cast Speed)"
            },
            "ReminderTextDnt": {"text": "[DNT] (Internal only)"},
            "ReminderTextMultiline": {"text": "(First reminder line\nSecond reminder line)"}
        },
        "scopes": {
            SCOPE: {
                "parent": null,
                "stat_index": {
                    "impale_chance_%": 0,
                    "impale_effect_+%": 1,
                    "onslaught_on_hit": 2,
                    "dnt_only_stat": 3,
                    "multiline_stat": 4
                },
                "descriptions": [
                    {
                        "stats": ["impale_chance_%"],
                        "variants": [{
                            "limits": [[1, null]],
                            "text": "{0}% chance to Impale",
                            "transforms": [],
                            "gem_quality": false,
                            "reminder_ids": ["ReminderTextImpale"]
                        }]
                    },
                    {
                        "stats": ["impale_effect_+%"],
                        "variants": [{
                            "limits": [[1, null]],
                            "text": "{0}% increased Impale Effect",
                            "transforms": [],
                            "gem_quality": false,
                            "reminder_ids": ["ReminderTextImpale"]
                        }]
                    },
                    {
                        "stats": ["onslaught_on_hit"],
                        "variants": [{
                            "limits": [[1, null]],
                            "text": "Gain Onslaught on Hit",
                            "transforms": [],
                            "gem_quality": false,
                            "reminder_ids": ["ReminderTextDnt", "ReminderTextOnslaught"]
                        }]
                    },
                    {
                        "stats": ["dnt_only_stat"],
                        "variants": [{
                            "limits": [[1, null]],
                            "text": "Internal Stat {0}",
                            "transforms": [],
                            "gem_quality": false,
                            "reminder_ids": ["ReminderTextDnt"]
                        }]
                    },
                    {
                        "stats": ["multiline_stat"],
                        "variants": [{
                            "limits": [[1, null]],
                            "text": "First stat line\nSecond stat line",
                            "transforms": [],
                            "gem_quality": false,
                            "reminder_ids": ["ReminderTextMultiline"]
                        }]
                    }
                ]
            }
        }
    })
}

fn skill_with_stats(
    id: &str,
    constant_stats: &[(&str, f64)],
    quality_stats: &[(&str, f64)],
) -> Value {
    let mut sk = skill(id, &json!({}));
    sk["stat_sets"][0]["stat_keys"] = json!([]);
    sk["stat_sets"][0]["levels"][0]["values"] = json!([]);
    sk["stat_sets"][0]["levels"][1]["values"] = json!([]);
    sk["stat_sets"][0]["constant_stats"] = json!(
        constant_stats
            .iter()
            .map(|(key, value)| json!({"key": key, "value": value}))
            .collect::<Vec<_>>()
    );
    sk["quality_stats"] = json!(
        quality_stats
            .iter()
            .map(|(stat, per_quality)| json!({
                "stat_set_indexes": [],
                "stat": stat,
                "per_quality": per_quality
            }))
            .collect::<Vec<_>>()
    );
    sk
}

fn synthetic_state(tree_version: Option<&str>) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut vaal_impale = gem("Vaal Impale", "VaalImpale", "Attack, Vaal", false);
    vaal_impale["secondary_granted_effect_id"] = json!("BaseImpale");

    let skills = [
        skill_with_stats(
            "VaalImpale",
            &[
                ("impale_chance_%", 40.0),
                ("onslaught_on_hit", 1.0),
                ("dnt_only_stat", 1.0),
                ("multiline_stat", 1.0),
            ],
            &[("impale_effect_+%", 1.0), ("impale_chance_%", 0.5)],
        ),
        skill_with_stats(
            "BaseImpale",
            &[("impale_chance_%", 20.0)],
            &[("impale_effect_+%", 0.5)],
        ),
        skill_with_stats("ItemOnslaught", &[("onslaught_on_hit", 1.0)], &[]),
    ];

    let version = tree_version.unwrap_or("3_30");
    let tree = tree_fixture(Game::Poe1, version, "Marauder", "10% increased Life");
    let mut data = data_with_tree(Game::Poe1, tree)?;
    data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": Game::Poe1,
        "upstream_commit": "test",
        "bases": [],
        "gems": [vaal_impale],
        "skills": skills,
        "stat_descriptions": synthetic_descriptions(),
    })))?;
    let mut state = BuildState::new();
    state.load_game_data(data);
    if let Some(version) = tree_version {
        state.import_build(&format!(
            "<PathOfBuilding><Build level=\"80\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
             <Tree activeSpec=\"1\"><Spec treeVersion=\"{version}\" classId=\"1\" nodes=\"1\"/></Tree>\
             <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\">\
             <Gem nameSpec=\"Vaal Impale\" skillId=\"VaalImpale\" level=\"20\" quality=\"20\" enabled=\"true\"/>\
             </Skill></SkillSet></Skills></PathOfBuilding>"
        ))?;
    }
    Ok(state)
}

#[test]
fn deduplicates_reminders_hides_dnt_and_attaches_to_last_multiline_stat() -> TestResult {
    let state = synthetic_state(Some("3_30"))?;
    let tooltip = state.socketed_gem_tooltip(0, 0)?;

    // First Impale line (40% base + 10% from 20% quality) gets the reminder; quality stat and
    // secondary skill do not repeat it.
    assert_eq!(
        reminders_of(&tooltip.lines, "50% chance to Impale"),
        Some(&["(Impale reminder)".to_owned()][..])
    );
    assert_eq!(
        reminders_of(&tooltip.lines, "20% increased Impale Effect"),
        Some(&[][..])
    );
    assert_eq!(
        reminders_of(&tooltip.lines, "20% chance to Impale"),
        Some(&[][..])
    );

    // `[DNT]` reminder is filtered out on both mixed and DNT-only variants.
    assert_eq!(
        reminders_of(&tooltip.lines, "Gain Onslaught on Hit"),
        Some(&["(Onslaught grants 20% increased Attack, Cast, and Movement Speed)".to_owned()][..])
    );
    assert_eq!(
        reminders_of(&tooltip.lines, "Internal Stat 1"),
        Some(&[][..])
    );

    // Multi-line stat attaches its reminder to its last emitted line, preserving `\n` inside it.
    assert_eq!(
        reminders_of(&tooltip.lines, "First stat line"),
        Some(&[][..])
    );
    assert_eq!(
        reminders_of(&tooltip.lines, "Second stat line"),
        Some(&["(First reminder line\nSecond reminder line)".to_owned()][..])
    );

    // Quality preview tooltip deduplicates independently across quality stats and secondary skill.
    assert_eq!(all_reminders(&tooltip.quality_lines), ["(Impale reminder)"]);
    assert_eq!(
        reminders_of(&tooltip.quality_lines, "20% increased Impale Effect"),
        Some(&["(Impale reminder)".to_owned()][..])
    );
    assert_eq!(
        reminders_of(&tooltip.quality_lines, "10% chance to Impale"),
        Some(&[][..])
    );
    Ok(())
}

#[test]
fn uses_ruthless_reminder_text_for_ruthless_tree_specs() -> TestResult {
    let standard_text = "(Onslaught grants 20% increased Attack, Cast, and Movement Speed)";
    let ruthless_text = "(Onslaught grants 20% increased Attack and Cast Speed)";

    let standard = synthetic_state(Some("3_30"))?;
    let standard_tip = standard.socketed_gem_tooltip(0, 0)?;
    assert_eq!(
        reminders_of(&standard_tip.lines, "Gain Onslaught on Hit"),
        Some(&[standard_text.to_owned()][..])
    );

    for version in ["3_30_ruthless", "3_28_ruthless_alternate"] {
        let ruthless = synthetic_state(Some(version))?;
        let socketed = ruthless.socketed_gem_tooltip(0, 0)?;
        assert_eq!(
            reminders_of(&socketed.lines, "Gain Onslaught on Hit"),
            Some(&[ruthless_text.to_owned()][..]),
            "{version}"
        );
        // Item-granted skill tooltips (`gem_tooltip` with `skill_id`, no gem) also use Ruthless.
        let pick = GemPick {
            name: "ItemOnslaught",
            gem_id: None,
            skill_id: Some("ItemOnslaught"),
        };
        let granted = ruthless.gem_tooltip(Game::Poe1, &pick, 20, 0)?;
        assert_eq!(
            reminders_of(&granted.lines, "Gain Onslaught on Hit"),
            Some(&[ruthless_text.to_owned()][..]),
            "{version}"
        );
    }
    Ok(())
}

#[test]
fn poe2_gem_tooltips_have_no_reminders() -> TestResult {
    let mut data = game_data(Game::Poe2)?;
    data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": Game::Poe2,
        "upstream_commit": "test",
        "bases": [],
        "gems": [gem("Spark", "Spark", "Spell", false)],
        "skills": [skill("Spark", &json!({}))],
        "stat_descriptions": super::tests::stat_descriptions(),
    })))?;
    let mut state = BuildState::new();
    state.load_game_data(data);
    let tooltip = state.gem_tooltip(Game::Poe2, &GemPick::named("Spark"), 20, 20)?;
    assert_eq!(all_reminders(&tooltip.lines), [] as [&str; 0]);
    assert_eq!(all_reminders(&tooltip.quality_lines), [] as [&str; 0]);
    Ok(())
}

#[test]
fn real_poe1_gems_and_granted_skills_attach_expected_reminders() -> TestResult {
    let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let mut state = BuildState::new();
    state.load_game_data(GameData::load_from_dir(Game::Poe1, &data_dir)?);

    // Impale Support: level stat attaches the Impale reminder once.
    let impale = state.gem_tooltip(Game::Poe1, &GemPick::named("Impale"), 20, 20)?;
    let impale_reminders = reminders_of(&impale.lines, "chance to Impale Enemies on Hit")
        .ok_or("expected Impale chance line")?;
    assert_eq!(impale_reminders.len(), 1);
    assert!(
        impale_reminders[0].contains("When an Impaled enemy is hit"),
        "{impale_reminders:?}"
    );
    assert_eq!(
        all_reminders(&impale.lines)
            .iter()
            .filter(|text| text.contains("When an Impaled enemy is hit"))
            .count(),
        1
    );

    // Fortify Support: melee hits fortify stat carries both Fortifying Hit and Fortification.
    let fortify = state.gem_tooltip(Game::Poe1, &GemPick::named("Fortify"), 20, 0)?;
    let fortify_reminders =
        reminders_of(&fortify.lines, "Melee Hits from Supported Skills Fortify")
            .ok_or("expected Fortify stat line")?;
    assert_eq!(fortify_reminders.len(), 2, "{fortify_reminders:?}");
    assert!(fortify_reminders[0].contains("Fortifying grants"));
    assert!(fortify_reminders[1].contains("Take 1% less Damage from Hits per Fortification"));

    // Quality preview: Chain Hook quality stat grants Rage on hit and attaches its reminders.
    let chain_hook = state.gem_tooltip(Game::Poe1, &GemPick::named("Chain Hook"), 20, 0)?;
    assert!(
        all_reminders(&chain_hook.quality_lines)
            .iter()
            .any(|text| text.contains("Rage")),
        "{:?}",
        chain_hook.quality_lines
    );

    // Item-granted skill without a gem: Flames of Judgement carries the Ignite reminder.
    let granted_pick = GemPick {
        name: "AtziriUniqueStaffFlameblast",
        gem_id: None,
        skill_id: Some("AtziriUniqueStaffFlameblast"),
    };
    let granted = state.gem_tooltip(Game::Poe1, &granted_pick, 20, 0)?;
    assert_eq!(granted.gem_id, None);
    assert!(
        all_reminders(&granted.lines)
            .iter()
            .any(|text| text.contains("Ignite")),
        "{:?}",
        granted.lines
    );
    Ok(())
}
