use std::collections::HashMap;

use pob_core::Game;
use pob_core::breakdown::{BreakdownEntry, CalcBreakdown, SlotRow, slot_table};
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, ModDB, ModType};

use super::TestResult;
use crate::evaluate::display::calc_sections;
use crate::evaluate::display::sidebar::breakdown_index::breakdown_cell;
use crate::evaluate::{CalcsSkillTarget, UnifiedCalcOutput, calcs_view, sidebar_breakdown};
use crate::tests::game_data;

#[test]
fn the_calcs_tab_has_the_breakdowns_of_the_calculation() -> TestResult {
    let doc = BuildDocument::parse(
        "<PathOfBuilding><Build level=\"10\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree></PathOfBuilding>",
    )?;
    let view = calcs_view(
        &doc,
        &game_data(Game::Poe1)?,
        &CalcsSkillTarget::default(),
        None,
    )?;
    let fire = view
        .output
        .breakdowns
        .get("FireResist")
        .ok_or("no breakdown")?;
    assert_eq!(fire.lines, ["Min: -200%", "Max: 75%", "Total: -60%"]);
    Ok(())
}

/// Upstream shows the whole breakdown of the first Calcs cell of the breakdown of a sidebar stat
/// (`GetSidebarBreakdown`). Increased life makes the breakdown of life.
#[test]
fn a_sidebar_stat_shows_the_breakdown_of_its_calcs_cell() -> TestResult {
    let doc = BuildDocument::parse(
        "<PathOfBuilding><Build level=\"10\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree>\
         <Config><Input name=\"customMods\" string=\"10% increased maximum Life\"/></Config>\
         </PathOfBuilding>",
    )?;
    let game_data = game_data(Game::Poe1)?;
    let life = sidebar_breakdown(&doc, &game_data, "Life")?.ok_or("no breakdown")?;
    let modifiers = life.parts.last().ok_or("no part")?;
    assert_eq!(
        (life.label.as_str(), modifiers.label.as_deref()),
        ("Total", Some("Modifiers"))
    );
    assert_ne!(modifiers.mods, [] as [BreakdownEntry; 0]);
    // Missing breakdowns and missing minions return `None`.
    assert_eq!(sidebar_breakdown(&doc, &game_data, "NoSuchStat")?, None);
    assert_eq!(sidebar_breakdown(&doc, &game_data, "")?, None);
    assert_eq!(sidebar_breakdown(&doc, &game_data, "Minion.Life")?, None);
    Ok(())
}

/// Upstream marks `Base from Armours` (`gearOnly`) with `skipSideBarIndex`, so sidebar breakdowns
/// for Energy Shield, Armor, and Evasion resolve to `Total` instead of the gear-only row.
#[test]
fn sidebar_breakdown_skips_gear_only_rows_for_total() -> TestResult {
    let mut data = pob_fixtures::display(Game::Poe1)?;
    let rows = &mut data.calc_sections[1].sub_sections[0].rows;
    let mut base_from_armors = rows[1].clone();
    base_from_armors.label = Some("Base from Armours".to_owned());
    base_from_armors.cells[0].entries.truncate(1);
    base_from_armors.cells[0].entries[0].gear_only = true;
    rows.insert(1, base_from_armors);

    let indexed = breakdown_cell(&data, "Life").ok_or("no breakdown cell")?;
    assert_eq!(indexed.row.label.as_deref(), Some("Total"));

    let mut output = UnifiedCalcOutput::poe1_stats([("Life", 100.0)]);
    output.breakdowns.set_breakdown(
        "Life",
        CalcBreakdown {
            lines: vec!["100 (base)".to_owned()],
            ..CalcBreakdown::default()
        },
    );
    let sections = calc_sections(&output, false, HashMap::new());
    let cell = sections
        .sidebar_breakdown(&data, "Life", false)
        .ok_or("no sidebar breakdown")?;
    assert_eq!(cell.label, "Total");
    let breakdown = cell.parts[0]
        .breakdown
        .as_ref()
        .ok_or("no breakdown part")?;
    assert_eq!(breakdown.lines, ["100 (base)"]);
    Ok(())
}

/// `BuildDisplayStats.lua` sets `breakdown = "PreEffectiveCritChance"`, which has no Calcs cell;
/// upstream `GetSidebarBreakdown` falls back to the actor's recorded breakdown.
#[test]
fn pre_effective_crit_chance_falls_back_to_direct_breakdown() -> TestResult {
    let mut spell = crate::build_state::spell_skill("Arc", 10.0, &[], &serde_json::json!([]));
    spell["levels"][0]["crit_chance"] = serde_json::json!(5.0);
    spell["stat_sets"][0]["levels"][0]["crit_chance"] = serde_json::json!(5.0);
    for (game, root, class, mods) in [
        (
            Game::Poe1,
            "PathOfBuilding",
            "Marauder",
            "100% increased Critical Strike Chance",
        ),
        (
            Game::Poe2,
            "PathOfBuilding2",
            "Sorceress",
            "100% increased Critical Hit Chance",
        ),
    ] {
        let doc = BuildDocument::parse(&format!(
            "<{root}><Build level=\"10\" className=\"{class}\" mainSocketGroup=\"1\"/>\
             <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree>\
             <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"><Skill enabled=\"true\">\
             <Gem nameSpec=\"Arc\" skillId=\"Arc\" enabled=\"true\" level=\"1\" quality=\"0\"/>\
             </Skill></SkillSet></Skills>\
             <Config><Input name=\"customMods\" string=\"{mods}\"/></Config></{root}>"
        ))?;
        let mut game_data = game_data(game)?;
        game_data.data =
            serde_json::from_value(pob_fixtures::complete_game_data(serde_json::json!({
                "game": game,
                "upstream_commit": "test",
                "bases": [],
                "gems": [],
                "skills": [spell],
            })))?;
        assert!(breakdown_cell(&game_data.display, "PreEffectiveCritChance").is_none());
        let crit = sidebar_breakdown(&doc, &game_data, "PreEffectiveCritChance")?
            .ok_or_else(|| format!("missing PreEffectiveCritChance breakdown for {game:?}"))?;
        assert_eq!(crit.parts.len(), 1);
        let lines = &crit.parts[0]
            .breakdown
            .as_ref()
            .ok_or("missing recorded breakdown")?
            .lines;
        assert!(
            !lines.is_empty(),
            "expected PreEffectiveCritChance breakdown lines for {game:?}"
        );
    }
    Ok(())
}

#[test]
fn a_cell_of_the_base_from_armors_shows_the_armor_items_alone() -> TestResult {
    let mut data = pob_fixtures::display(Game::Poe1)?;
    let row = &mut data.calc_sections[1].sub_sections[0].rows[1];
    row.label = Some("Base from Armours".to_owned());
    let entries = &mut row.cells[0].entries;
    entries.truncate(1);
    entries[0].gear_only = true;
    let db = ModDB::new();
    let row = |base| SlotRow::new(&db, &EvalConfig::default(), (base, None), &["Life"]);
    let mut output = UnifiedCalcOutput::poe1_stats([("Life", 100.0)]);
    output.breakdowns.set_breakdown(
        "Life",
        CalcBreakdown {
            tables: vec![slot_table(vec![
                row(2300.0).with_source("Global", ""),
                row(40.0).with_item("Helmet", "^xC8C8C8Iron Hat"),
            ])],
            ..CalcBreakdown::default()
        },
    );
    let sections = calc_sections(&output, false, HashMap::new());
    let cell = sections
        .cell_breakdown(&data, "1.0.1.0")
        .ok_or("no breakdown")?;
    assert_eq!(cell.label, "Base from Armours");
    let tables = cell.parts[0].breakdown.as_ref().ok_or("no part")?;
    // `CalcBreakdownControl.lua:244-257`: Value, Source, and Name of the armor items.
    assert_eq!(
        tables.tables[0].rows,
        [["40", "Helmet", "^xC8C8C8Iron Hat"]]
    );
    Ok(())
}

#[test]
fn the_lists_of_buffs_and_curses_open_their_modifiers() -> TestResult {
    let data = pob_fixtures::display(Game::Poe1)?;
    let armor = BreakdownEntry {
        mod_name: "Armour".to_owned(),
        mod_type: ModType::Base,
        value: 100.0,
        source: "Skill:Determination".to_owned(),
        primary: false,
        meta: None,
    };
    let mut output = UnifiedCalcOutput::poe1_stats([]);
    output.breakdowns.set_breakdown(
        "SkillBuffs",
        CalcBreakdown {
            mods: vec![armor.clone()],
            ..CalcBreakdown::default()
        },
    );
    let sections = calc_sections(&output, false, HashMap::new());
    let cell = sections
        .cell_breakdown(&data, "SkillBuffs")
        .ok_or("no breakdown")?;
    // `CalcsTab.lua:141`: the row of the list shows `breakdown.SkillBuffs`.
    assert_eq!(cell.label, "Aura and Buff Skills");
    let mods = cell.parts[0].breakdown.as_ref().map(|b| b.mods.clone());
    assert_eq!(mods, Some(vec![armor]));
    let curses = sections.cell_breakdown(&data, "SkillDebuffs");
    assert!(curses.is_some_and(|cell| cell.parts[0].breakdown.is_none()));
    Ok(())
}

#[test]
fn the_id_of_a_list_of_effects_names_its_actor_when_the_minion_shows() -> TestResult {
    let data = pob_fixtures::display(Game::Poe1)?;
    let buff = |source: &str| BreakdownEntry {
        mod_name: "Armour".to_owned(),
        mod_type: ModType::Base,
        value: 100.0,
        source: source.to_owned(),
        primary: false,
        meta: None,
    };
    let mut output = UnifiedCalcOutput::poe1_stats([("Minion.Life", 900.0)]);
    for (name, source) in [
        ("SkillBuffs", "Skill:Determination"),
        ("Minion.SkillBuffs", "Skill:Convocation"),
    ] {
        let mods = vec![buff(source)];
        let breakdown = CalcBreakdown {
            mods,
            ..CalcBreakdown::default()
        };
        output.breakdowns.set_breakdown(name, breakdown);
    }
    let sections = calc_sections(&output, true, HashMap::new());
    let mods = |id| {
        let cell = sections.cell_breakdown(&data, id)?;
        cell.parts[0].breakdown.as_ref().map(|b| b.mods.clone())
    };
    // `CompareCalcsHelpers.lua:364-370`: the comparison reads the lists of the player.
    assert_eq!(mods("SkillBuffs"), Some(vec![buff("Skill:Determination")]));
    // `CalcBreakdownControl.lua:51`: the Calcs tab reads the lists of the shown minion.
    assert_eq!(
        mods("Minion.SkillBuffs"),
        Some(vec![buff("Skill:Convocation")])
    );
    Ok(())
}
