mod breakdowns;
mod sidebar_breakdowns;

use std::collections::{BTreeMap, HashMap};

use pob_core::Game;
use pob_core::breakdown::BreakdownEntry;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{ModQuery, ModQueryResult, ModType};
use pob_data_gen::display::DisplayData;

use super::sidebar::tests::pairs;
use super::{CalcSectionView, calc_sections};
use crate::evaluate::{CalcsSkillTarget, UnifiedCalcOutput, calcs_view};
use crate::tests::game_data;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The sections, when each query of `data` has one modifier and the total `total`.
fn view(
    data: &DisplayData,
    output: &UnifiedCalcOutput,
    show_minion: bool,
    total: f64,
) -> Vec<CalcSectionView> {
    let result = ModQueryResult {
        total,
        entries: vec![BreakdownEntry {
            mod_name: "Damage".to_owned(),
            mod_type: ModType::Inc,
            value: total,
            source: "Tree:1".to_owned(),
            primary: false,
            meta: None,
        }],
        source_totals: BTreeMap::new(),
    };
    let mods: HashMap<&ModQuery, &ModQueryResult> =
        data.mod_queries().map(|query| (query, &result)).collect();
    calc_sections(output, show_minion, mods).view(data)
}

fn rows(sections: &[CalcSectionView]) -> Vec<(String, String)> {
    sections
        .iter()
        .flat_map(|section| &section.sub_sections)
        .flat_map(|sub| &sub.rows)
        .map(|row| {
            let cells: Vec<String> = row
                .cells
                .iter()
                .map(|cell| cell.text.iter().map(|span| span.text.as_str()).collect())
                .collect();
            (row.label.clone().unwrap_or_default(), cells.join("|"))
        })
        .collect()
}

#[test]
fn rows_show_outputs_and_totals_of_modifiers() -> TestResult {
    let data = pob_fixtures::display(Game::Poe1)?;
    let mut output =
        UnifiedCalcOutput::poe1_stats([("Life", 4321.0), ("LifeRegenRecovery", 12.34)]);
    let defense = [
        ("Inc. from Tree", "125%"),
        ("Total", "4,321"),
        ("Regen", "12.3"),
    ];
    assert_eq!(rows(&view(&data, &output, false, 125.0)), pairs(&defense));

    output.skill.set_flag("hit", true);
    output.stats.insert("LifeRecoverable".to_owned(), 1.0);
    let all = view(&data, &output, false, 125.0);
    let want = [
        ("", "All Types:|Fire:"),
        ("Total Increased", "125%|"),
        ("Inc. from Tree", "125%"),
        ("Total", "4,321"),
        ("Recoverable", "1"),
        ("Regen", "12.3"),
    ];
    assert_eq!(rows(&all), pairs(&want));
    let header = &all[0].sub_sections[0].rows[0].cells[1].text[0];
    assert_eq!(header.color.as_deref(), Some("FIRE"));
    let life = &all[1].sub_sections;
    assert_eq!(life[0].extra[0].text, "0/4,321");
    assert_eq!((life[0].collapsed, life[1].collapsed), (false, true));
    Ok(())
}

#[test]
fn only_cells_with_a_breakdown_have_an_id() -> TestResult {
    let data = pob_fixtures::display(Game::Poe1)?;
    let output = UnifiedCalcOutput::poe1_stats([("Life", 100.0)]);
    let sections = view(&data, &output, false, 1.0);
    let ids: Vec<_> = sections[0]
        .sub_sections
        .iter()
        .flat_map(|sub| &sub.rows)
        .flat_map(|row| &row.cells)
        .map(|cell| cell.id.as_deref())
        .collect();
    assert_eq!(ids, [Some("1.0.0.0"), Some("1.0.1.0"), None]);
    Ok(())
}

#[test]
fn the_minion_of_the_skill_has_its_own_outputs() -> TestResult {
    let data = pob_fixtures::display(Game::Poe2)?;
    let output = UnifiedCalcOutput::poe1_stats([("Life", 100.0), ("Minion.Life", 900.0)]);
    let total = |show_minion| {
        rows(&view(&data, &output, show_minion, 1.0))
            .into_iter()
            .find(|(label, _)| label == "Total")
    };
    assert_eq!(total(false), pairs(&[("Total", "100")]).pop());
    assert_eq!(total(true), pairs(&[("Total", "900")]).pop());
    Ok(())
}

#[test]
fn color_escapes_of_an_output_do_not_show() -> TestResult {
    let mut data = pob_fixtures::display(Game::Poe1)?;
    let cell = &mut data.calc_sections[1].sub_sections[0].rows[1].cells[0];
    cell.format = Some("{output:ReqStrString}".to_owned().try_into()?);
    let mut output = UnifiedCalcOutput::poe1_stats([]);
    output
        .strings
        .insert("ReqStrString".to_owned(), "^xDD0022155^7/200".to_owned());
    let shown = rows(&view(&data, &output, false, 0.0));
    assert!(shown.contains(&("Total".to_owned(), "155/200".to_owned())));
    Ok(())
}

#[test]
fn the_breakdown_of_a_cell_has_the_modifiers() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let root = if game == Game::Poe1 {
            "PathOfBuilding"
        } else {
            "PathOfBuilding2"
        };
        let class = if game == Game::Poe1 {
            "Marauder"
        } else {
            "Sorceress"
        };
        let doc = BuildDocument::parse(&format!(
            "<{root}><Build level=\"10\" className=\"{class}\" mainSocketGroup=\"1\"/>\
             <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree></{root}>"
        ))?;
        let target = CalcsSkillTarget::default();
        let view = calcs_view(&doc, &game_data(game)?, &target, Some("1.0.1.0"))?;
        let breakdown = view.cell_breakdown.ok_or("no breakdown")?;
        assert_eq!(breakdown.label, "Total");
        let (recorded, modifiers) = match breakdown.parts.as_slice() {
            [modifiers] => (None, modifiers),
            [recorded, modifiers] => (recorded.breakdown.as_ref(), modifiers),
            parts => return Err(format!("unexpected parts: {parts:?}").into()),
        };
        // Without increased or more life, upstream has no breakdown of life. The quest
        // rewards of PoE 2 give 5% increased life.
        let first = recorded.and_then(|view| view.lines.first()).map(|line| {
            line.iter()
                .map(|span| span.text.as_str())
                .collect::<String>()
        });
        let expected = (game == Game::Poe2).then(|| "196 (base)".to_owned());
        assert_eq!(first, expected);
        assert_eq!(modifiers.label.as_deref(), Some("Modifiers"));
        assert!(
            modifiers
                .mod_table
                .as_ref()
                .is_some_and(|t| !t.rows.is_empty())
        );
    }
    Ok(())
}

#[test]
fn rowless_parent_and_empty_secondary_subsections_are_kept_when_card_enabled() -> TestResult {
    let mut data = pob_fixtures::display(Game::Poe1)?;
    let life = &mut data.calc_sections[1];
    // Insert a rowless parent header like `Charges`, and keep empty secondary subsections.
    let parent = pob_data_gen::display::CalcSubSection {
        label: "Charges".to_owned(),
        extra: None,
        default_collapsed: true,
        col_width: None,
        condition: pob_data_gen::display::DisplayCondition::default(),
        rows: Vec::new(),
    };
    let empty_secondary = pob_data_gen::display::CalcSubSection {
        label: "Empty Secondary".to_owned(),
        extra: None,
        default_collapsed: false,
        col_width: None,
        condition: pob_data_gen::display::DisplayCondition::default(),
        rows: Vec::new(),
    };
    life.sub_sections.insert(0, parent);
    life.sub_sections.push(empty_secondary);

    let output = UnifiedCalcOutput::poe1_stats([("Life", 100.0)]);
    let sections = view(&data, &output, false, 1.0);
    let labels: Vec<&str> = sections[0]
        .sub_sections
        .iter()
        .map(|sub| sub.label.as_str())
        .collect();
    assert_eq!(labels[0], "Charges");
    assert!(labels.contains(&"Empty Secondary"));
    Ok(())
}

#[test]
fn the_target_selects_the_calculation_mode() -> TestResult {
    let doc = BuildDocument::parse(
        "<PathOfBuilding><Build level=\"10\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"\"/></Tree>\
         <Config><Input name=\"buffFortification\" boolean=\"true\"/></Config></PathOfBuilding>",
    )?;
    let game_data = game_data(Game::Poe1)?;
    for (target, stacks) in [
        (CalcsSkillTarget::default(), Some(20.0)),
        (
            CalcsSkillTarget {
                mode: pob_core::CalcMode::Buffed,
                ..CalcsSkillTarget::default()
            },
            None,
        ),
    ] {
        let output = calcs_view(&doc, &game_data, &target, None)?.output;
        assert_eq!(output.stat("FortificationStacks"), stacks);
    }
    Ok(())
}

#[test]
fn build_state_calcs_view_caches_calculation_across_cell_hovers_and_invalidates_on_edit()
-> TestResult {
    use std::sync::Arc;

    use crate::BuildState;

    let mut state = BuildState::new();
    state.load_game_data(game_data(Game::Poe1)?);
    state.import_build(
        "<PathOfBuilding><Build level=\"10\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"\"/></Tree></PathOfBuilding>",
    )?;
    let target = CalcsSkillTarget::default();
    let initial = state.calcs_view(&target, None)?;
    assert!(initial.cell_breakdown.is_none());
    let first_calc = state
        .cached_calcs_arc(&target)
        .ok_or("expected cached calculation")?;

    let hovered = state.calcs_view(&target, Some("1.0.1.0"))?;
    assert!(hovered.cell_breakdown.is_some());
    let second_calc = state
        .cached_calcs_arc(&target)
        .ok_or("expected cached calculation on cell hover")?;
    assert!(
        Arc::ptr_eq(&first_calc, &second_calc),
        "cell hover should reuse the cached Calculation"
    );

    state.set_build_header(Some(20), "Marauder", None, None)?;
    assert!(state.cached_calcs_arc(&target).is_none());
    let after_edit = state.calcs_view(&target, Some("1.0.1.0"))?;
    assert!(after_edit.cell_breakdown.is_some());
    let third_calc = state
        .cached_calcs_arc(&target)
        .ok_or("expected repopulated cache")?;
    assert!(!Arc::ptr_eq(&first_calc, &third_calc));
    Ok(())
}

#[test]
fn single_element_mod_name_list_keeps_stat_column_and_source_total_name() -> TestResult {
    let mut game_data = game_data(Game::Poe1)?;
    // Mark the Life Inc. from Tree query as a single-element list (`modName = { "Life" }`).
    let entry = &mut game_data.display.calc_sections[1].sub_sections[0].rows[0].cells[0].entries[0];
    let query = entry.mods.as_mut().ok_or("missing Life query")?;
    query.is_list = true;
    query.source = None;
    let doc = BuildDocument::parse(
        "<PathOfBuilding><Build level=\"10\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"\"/></Tree>\
         <Config><CustomModifierBlock title=\"T\" enabled=\"true\">10% increased maximum Life</CustomModifierBlock></Config>\
         </PathOfBuilding>",
    )?;
    let view = calcs_view(
        &doc,
        &game_data,
        &CalcsSkillTarget::default(),
        Some("1.0.0.0"),
    )?;
    let table = view
        .cell_breakdown
        .as_ref()
        .and_then(|b| b.parts.first())
        .and_then(|p| p.mod_table.as_ref())
        .ok_or("missing mod table")?;
    let headers: Vec<&str> = table.columns.iter().map(|c| c.label.as_str()).collect();
    assert!(
        headers.contains(&"Stat"),
        "single-element modName list must keep Stat column: {headers:?}"
    );
    Ok(())
}
