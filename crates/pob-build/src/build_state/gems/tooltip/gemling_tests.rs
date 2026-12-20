//! Tests for `PoE` 2 Gemling alternate quality stats in gem and quality tooltips.

use pob_core::Game;
use serde_json::{Value, json};

use super::GemTextColor;
use super::tests::{SCOPE, TestResult, color_of, gem, skill, stat_descriptions, texts};
use crate::BuildState;
use crate::build_state::gems::GemPick;
use crate::tests::{data_with_tree, tree_fixture};

fn gemling_descriptions() -> Value {
    let mut descriptions = stat_descriptions();
    let scope = &mut descriptions["scopes"][SCOPE];
    scope["stat_index"]["active_skill_area_of_effect_+%_final"] = json!(2);
    scope["stat_index"]["unmapped_alt_quality_stat"] = json!(3);
    if let Some(entries) = scope["descriptions"].as_array_mut() {
        entries.push(json!({
            "stats": ["active_skill_area_of_effect_+%_final"],
            "variants": [{"limits": [[1, null]], "text": "{0}% more Area of Effect",
                "transforms": [], "gem_quality": false}]
        }));
        entries.push(json!({
            "stats": ["unmapped_alt_quality_stat"],
            "variants": [{"limits": [[1, null]], "text": "{0}% Unmapped Alt Effect",
                "transforms": [], "gem_quality": false}]
        }));
    }
    descriptions
}

fn gemling_state(nodes: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mapped = json!({"mods": [], "base": null, "mult": null, "div": null, "value": null,
        "skill_flag": null, "groups": []});
    let mut spark = skill("Spark", &json!({}));
    spark["stat_sets"][0]["stat_map"]["base_cast_speed_+%"] = mapped.clone();
    spark["stat_sets"][0]["stat_map"]["active_skill_area_of_effect_+%_final"] = mapped.clone();
    spark["alt_quality_stats"] = json!([
        {"stat_set_indexes": [0], "stat": "active_skill_area_of_effect_+%_final", "per_quality": 1.0},
        {"stat_set_indexes": [0], "stat": "unmapped_alt_quality_stat", "per_quality": 0.5}
    ]);
    let mut alt_only = skill("AltOnly", &json!({}));
    alt_only["quality_stats"] = json!([]);
    alt_only["alt_quality_stats"] = json!([
        {"stat_set_indexes": [0], "stat": "active_skill_area_of_effect_+%_final", "per_quality": 1.0}
    ]);
    alt_only["stat_sets"][0]["stat_map"]["active_skill_area_of_effect_+%_final"] = mapped;

    let tree = tree_fixture(
        Game::Poe2,
        "0_5",
        "Sorceress",
        "Gem Quality grants Socketed Skills an additional effect",
    );
    let mut data = data_with_tree(Game::Poe2, tree)?;
    data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": Game::Poe2, "upstream_commit": "test", "bases": [],
        "gems": [
            gem("Spark", "Spark", "Spell", false),
            gem("AltOnly", "AltOnly", "Spell", false)
        ],
        "skills": [spark, alt_only],
        "stat_descriptions": gemling_descriptions(),
    })))?;
    let mut state = BuildState::new();
    state.load_game_data(data);
    state.import_build(&format!(
        "<PathOfBuilding2><Build level=\"80\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"0_5\" classId=\"1\" nodes=\"{nodes}\"/></Tree>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\">\
         <Gem nameSpec=\"Spark\" skillId=\"Spark\" level=\"20\" quality=\"20\" enabled=\"true\"/>\
         <Gem nameSpec=\"AltOnly\" skillId=\"AltOnly\" level=\"20\" quality=\"0\" enabled=\"true\"/>\
         </Skill></SkillSet></Skills></PathOfBuilding2>"
    ))?;
    Ok(state)
}

#[test]
fn without_gemling_quality_alt_stats_stay_hidden() -> TestResult {
    let state = gemling_state("1")?;
    let plain = state.socketed_gem_tooltip(0, 0)?;
    assert!(
        !texts(&plain.lines)
            .iter()
            .any(|line| line.contains("Area of Effect"))
    );
    assert_eq!(
        texts(&plain.quality_lines),
        ["# Spark", "At +20% Quality:", "10% increased Cast Speed"]
    );
    assert_eq!(
        texts(&state.socketed_gem_tooltip(0, 1)?.quality_lines),
        Vec::<String>::new()
    );
    Ok(())
}

#[test]
fn with_gemling_quality_tooltips_show_alt_stats_in_enchanted_color() -> TestResult {
    let state = gemling_state("1,2")?;
    let gemling = state.socketed_gem_tooltip(0, 0)?;
    assert_eq!(
        color_of(&gemling.lines, "10% increased Cast Speed"),
        Some(GemTextColor::Magic)
    );
    assert_eq!(
        color_of(&gemling.lines, "20% more Area of Effect"),
        Some(GemTextColor::Enchanted)
    );
    assert_eq!(
        color_of(&gemling.lines, "10% Unmapped Alt Effect"),
        Some(GemTextColor::Unsupported)
    );
    assert_eq!(
        texts(&gemling.quality_lines),
        [
            "# Spark",
            "At +20% Quality:",
            "10% increased Cast Speed",
            "20% more Area of Effect",
            "10% Unmapped Alt Effect (Not supported in PoB yet)",
        ]
    );
    assert_eq!(
        color_of(&gemling.quality_lines, "10% increased Cast Speed"),
        Some(GemTextColor::Magic)
    );
    assert_eq!(
        color_of(&gemling.quality_lines, "20% more Area of Effect"),
        Some(GemTextColor::Enchanted)
    );
    assert_eq!(
        color_of(&gemling.quality_lines, "10% Unmapped Alt Effect"),
        Some(GemTextColor::Unsupported)
    );

    let alt_only_tip = state.socketed_gem_tooltip(0, 1)?;
    assert_eq!(
        texts(&alt_only_tip.quality_lines),
        ["# AltOnly", "At +20% Quality:", "20% more Area of Effect"]
    );
    assert_eq!(
        color_of(&alt_only_tip.quality_lines, "20% more Area of Effect"),
        Some(GemTextColor::Enchanted)
    );

    let dropdown = state.gem_tooltip(Game::Poe2, &GemPick::named("Spark"), 20, 20)?;
    assert_eq!(
        color_of(&dropdown.lines, "20% more Area of Effect"),
        Some(GemTextColor::Enchanted)
    );
    assert_eq!(
        color_of(&dropdown.quality_lines, "20% more Area of Effect"),
        Some(GemTextColor::Enchanted)
    );
    Ok(())
}
