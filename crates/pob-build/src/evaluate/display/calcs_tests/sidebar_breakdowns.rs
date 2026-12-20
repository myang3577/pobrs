//! The breakdowns of the sidebar stats with the `modNames` and `ignoredSections` of upstream
//! (`GetStatBreakdownKey` and `GetSidebarBreakdown`).

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use serde_json::json;

use super::TestResult;
use crate::evaluate::{AllocationCounts, evaluate_shown_build, sidebar_breakdown, sidebar_view};
use crate::tests::game_data;
use crate::{CellBreakdownPart, GameData};

/// Game data with the Life cells of the Calcs tab and the Life and Strength rows of the sidebar
/// of upstream (`CalcSections.lua` and `BuildDisplayStats.lua`). Strength has no `modNames`.
fn upstream_life_data(
    game: Game,
    ignored: &[&str],
) -> Result<GameData, Box<dyn std::error::Error>> {
    let mut game_data = game_data(game)?;
    let mods = |label: &str, mod_type: &str, source: Option<&str>| {
        json!({"label": label, "cells": [{"format": "{0:mod:1}", "entries": [{
            "mod_name": ["Life"], "mod_type": mod_type, "mod_source": source, "gear_only": false,
            "skip_side_bar_index": false
        }]}]})
    };
    let rows = json!([
        mods("Base from Gear", "BASE", Some("Item")),
        mods("Inc. from Tree", "INC", Some("Tree")),
        mods("Total Base", "BASE", None),
        mods("Total Increased", "INC", None),
        mods("Total More", "MORE", None),
        {"label": "Total", "cells": [{"format": "{0:output:Life}", "entries": [
            {"breakdown": "Life", "gear_only": false, "skip_side_bar_index": false}
        ]}]},
    ]);
    game_data.display.calc_sections[1].sub_sections[0].rows = serde_json::from_value(rows)?;
    game_data.display.sidebar = serde_json::from_value(json!([
        {"stat": {"stat": "Str", "label": "Strength", "fmt": "d", "breakdown": "Str"}},
        {"stat": {
            "stat": "Life", "label": "Total Life", "fmt": "d",
            "mod_names": ["Life"], "ignored_sections": ignored
        }},
    ]))?;
    Ok(game_data)
}

fn level_one_build(custom_mods: &str) -> Result<BuildDocument, Box<dyn std::error::Error>> {
    Ok(BuildDocument::parse(&format!(
        "<PathOfBuilding><Build level=\"1\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree>\
         <Config><Input name=\"customMods\" string=\"{custom_mods}\"/></Config></PathOfBuilding>"
    ))?)
}

fn labels(parts: &[CellBreakdownPart]) -> Vec<Option<&str>> {
    parts.iter().map(|part| part.label.as_deref()).collect()
}

/// A new build has no increased or more life, so upstream has no breakdown of life. Its sidebar
/// row still lists the life modifiers, and a row with a key always shows a breakdown.
#[test]
fn a_new_build_lists_the_life_modifiers_without_a_life_breakdown() -> TestResult {
    let doc = level_one_build("")?;
    let game_data = upstream_life_data(Game::Poe1, &["Base from Gear", "Inc. from Tree"])?;
    let output = evaluate_shown_build(&doc, &game_data)?;
    assert_eq!(output.breakdowns.get("Life"), None);
    let view = sidebar_view(&game_data.display, &output, &AllocationCounts::default());
    let keys: Vec<_> = view
        .player
        .iter()
        .flatten()
        .map(|row| row.breakdown.as_deref())
        .collect();
    // Strength has neither a calculated breakdown nor `modNames`.
    assert_eq!(keys, [None, Some("Life")]);

    let life = sidebar_breakdown(&doc, &game_data, "Life")?.ok_or("no Life breakdown")?;
    assert_eq!(life.label, "Total Life");
    assert_eq!(labels(&life.parts), [None]);
    let mods = &life.parts[0];
    assert!(mods.breakdown.is_none());
    assert!(mods.mod_table.is_some());
    assert_ne!(mods.mods, [] as [pob_core::breakdown::BreakdownEntry; 0]);
    assert!(mods.mods.iter().all(|entry| entry.mod_name == "Life"));
    Ok(())
}

/// With a calculated breakdown of life, the sidebar shows the Total cell and the Life cells of
/// the section that have modifiers, without the ignored ones.
#[test]
fn a_life_breakdown_shows_the_life_cells_without_the_ignored_ones() -> TestResult {
    let doc = level_one_build("10% increased maximum Life")?;
    for (ignored, shown) in [
        (
            &["Base from Gear", "Inc. from Tree"][..],
            &[None, Some("Total Base"), Some("Total Increased")][..],
        ),
        (&["Total Increased"][..], &[None, Some("Total Base")][..]),
    ] {
        let game_data = upstream_life_data(Game::Poe1, ignored)?;
        let life = sidebar_breakdown(&doc, &game_data, "Life")?.ok_or("no Life breakdown")?;
        assert_eq!(life.label, "Total");
        assert_eq!(labels(&life.parts), shown);
        let lines = life.parts[0].breakdown.as_ref().map(|b| b.lines.len());
        assert!(lines.is_some_and(|lines| lines > 0));
    }
    Ok(())
}
