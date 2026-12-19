//! The rows, the modifier groups, and the pinned row of the Calcs comparison.

use std::collections::{BTreeMap, BTreeSet};

use pob_build::{
    BreakdownEntry, CalcCellView, CalcRowView, CalcSectionView, CalcSubSectionView,
    SkillChoicesUpdate, TextSpan,
};
use pob_core::Game;
use pob_core::mod_db::ModType;

use super::{
    CompareCalcRow, CompareCalcSection, SkillHeaderLabels, common_value, compare_calc_sections,
    compared_calcs_edit, entry_value, group_mods, next_pinned, shown_effect_lines,
};
use crate::edit::sets::compare::ComparedEdit;

fn text(value: &str) -> Vec<TextSpan> {
    vec![TextSpan {
        text: value.to_owned(),
        color: None,
    }]
}

fn row(label: &str, value: &str, id: Option<&str>) -> CalcRowView {
    CalcRowView {
        label: Some(label.to_owned()),
        color: None,
        cells: vec![CalcCellView {
            text: text(value),
            id: id.map(str::to_owned),
        }],
    }
}

fn section(id: &str, rows: Vec<CalcRowView>, extra: &str) -> CalcSectionView {
    let header = CalcRowView {
        label: None,
        color: None,
        cells: Vec::new(),
    };
    CalcSectionView {
        id: id.to_owned(),
        width: 1,
        group: 1,
        color: String::new(),
        sub_sections: vec![CalcSubSectionView {
            id: "Attack".to_owned(),
            label: "Attack".to_owned(),
            extra: text(extra),
            collapsed: false,
            col_width: None,
            rows: std::iter::once(header).chain(rows).collect(),
        }],
    }
}

fn labels(sections: &[CompareCalcSection]) -> Vec<Vec<String>> {
    sections
        .iter()
        .map(|section| {
            section
                .sub_sections
                .iter()
                .flat_map(|sub| sub.rows.iter().map(|row| row.label.clone()))
                .collect()
        })
        .collect()
}

fn offense() -> (Vec<CalcSectionView>, Vec<CalcSectionView>) {
    let primary = vec![section(
        "Offense",
        vec![row("Damage", "10", None), row("Speed", "1.5", None)],
        "",
    )];
    let compared = vec![section(
        "Offense",
        vec![
            row("Damage", "12", None),
            row("Speed", "1.5", None),
            row("Crit", "5%", None),
        ],
        "",
    )];
    (primary, compared)
}

#[test]
fn only_differences_keep_the_rows_that_differ_or_that_one_build_has() {
    let (primary, compared) = offense();
    let none = BTreeSet::new();
    let sections = compare_calc_sections(&primary, &compared, Some(&none));
    assert_eq!(labels(&sections), [["Damage", "Crit"]]);
    let values: Vec<_> = sections[0].sub_sections[0]
        .rows
        .iter()
        .map(|row| (row.primary.clone(), row.compared.clone()))
        .collect();
    assert_eq!(
        values,
        [
            (Some(text("10")), Some(text("12"))),
            (None, Some(text("5%")))
        ]
    );
}

#[test]
fn a_row_with_the_same_value_shows_when_its_breakdown_differs() {
    let own = vec![section(
        "Offense",
        vec![row("Speed", "1.5", Some("0.0.1.0"))],
        "",
    )];
    assert_eq!(
        compare_calc_sections(&own, &own, Some(&BTreeSet::new())),
        []
    );
    let differing = BTreeSet::from(["0.0.1.0".to_owned()]);
    assert_eq!(
        labels(&compare_calc_sections(&own, &own, Some(&differing))),
        [["Speed"]]
    );
}

#[test]
fn every_row_shows_without_the_filter_in_the_order_of_the_active_build() {
    let (primary, compared) = offense();
    assert_eq!(
        labels(&compare_calc_sections(&primary, &compared, None)),
        [["Damage", "Speed", "Crit"]]
    );
}

#[test]
fn a_part_without_differences_shows_only_when_its_summaries_differ() {
    let none = BTreeSet::new();
    let same = vec![section("Offense", vec![row("Damage", "10", None)], "100")];
    assert_eq!(compare_calc_sections(&same, &same, Some(&none)), []);
    let other = vec![section("Offense", vec![row("Damage", "10", None)], "200")];
    let sections = compare_calc_sections(&same, &other, Some(&none));
    assert_eq!(labels(&sections), [Vec::<String>::new()]);
    assert_eq!(sections[0].sub_sections[0].compared_extra, text("200"));
}

#[test]
fn only_the_sections_of_the_active_build_show() {
    let (primary, mut compared) = offense();
    compared.push(section("Defense", vec![row("Life", "50", None)], ""));
    let ids: Vec<_> = compare_calc_sections(&primary, &compared, None)
        .into_iter()
        .map(|section| section.id)
        .collect();
    assert_eq!(ids, ["Offense"]);
}

#[test]
fn a_calcs_choice_of_the_compared_build_is_its_edit() {
    let choices = SkillChoicesUpdate {
        skill_part: Some(3),
        ..SkillChoicesUpdate::default()
    };
    assert_eq!(
        compared_calcs_edit(0, None, choices.clone()),
        ComparedEdit::CalcsSkill {
            group_index: 0,
            active_skill: None,
            choices,
        }
    );
}

fn entry(source: &str, value: f64) -> BreakdownEntry {
    BreakdownEntry {
        mod_name: "Life".to_owned(),
        mod_type: ModType::Base,
        value,
        source: source.to_owned(),
        primary: true,
        meta: None,
    }
}

#[test]
fn modifiers_split_by_source_name_and_type_highest_value_first() {
    let groups = group_mods(
        &[
            entry("Tree:Thick Skin", 10.0),
            entry("Item:Band", 20.0),
            entry("Base", 50.0),
        ],
        &[
            entry("Base", 60.0),
            entry("Item:Loop", 30.0),
            entry("Tree:Thick Skin", 10.0),
        ],
    );
    let common: Vec<_> = groups
        .common
        .iter()
        .map(|mod_| {
            (
                mod_.primary.source.as_str(),
                mod_.primary.value,
                mod_.compared.value,
            )
        })
        .collect();
    assert_eq!(
        common,
        [("Base", 50.0, 60.0), ("Tree:Thick Skin", 10.0, 10.0)]
    );
    assert_eq!(groups.primary_only[0].source, "Item:Band");
    assert_eq!(groups.compared_only[0].source, "Item:Loop");
    assert_eq!(common_value(&groups.common[0]), "+50 / +60");
    assert_eq!(common_value(&groups.common[1]), "+10");
}

#[test]
fn modifier_values_show_as_their_type() {
    assert_eq!(entry_value(ModType::Inc, 12.5), "+12.5%");
    assert_eq!(entry_value(ModType::More, -10.0), "-10%");
    assert_eq!(entry_value(ModType::Base, 1234.0), "+1,234");
    assert_eq!(entry_value(ModType::Override, 0.123_456), "= 0.1235");
    assert_eq!(entry_value(ModType::Flag, 1.0), "1");
}

fn pinnable(label: &str, id: Option<&str>) -> CompareCalcRow {
    CompareCalcRow {
        label: label.to_owned(),
        cell_id: id.map(str::to_owned),
        color: None,
        primary: None,
        compared: None,
    }
}

#[test]
fn a_click_pins_a_row_and_a_second_click_or_a_click_elsewhere_unpins_it() {
    let total = pinnable("Total", Some("Life.Total"));
    let regen = pinnable("Regen", Some("Life.Regen"));
    let pinned = next_pinned(None, Some(&total));
    assert_eq!(pinned.as_ref(), Some(&total));
    assert_eq!(next_pinned(pinned.as_ref(), Some(&regen)), Some(regen));
    assert_eq!(next_pinned(pinned.as_ref(), Some(&total)), None);
    assert_eq!(next_pinned(pinned.as_ref(), None), None);
    let label_only = pinnable("Name", None);
    assert_eq!(next_pinned(None, Some(&label_only)), None);
    let other_section = pinnable("Total", Some("Spirit.Total"));
    assert!(!total.is(&other_section));
}

#[test]
fn the_lines_of_buffs_and_curses_show_when_either_build_has_them() {
    let buffs = BTreeMap::from([("BuffList".to_owned(), "Blood Rage".to_owned())]);
    let combat = BTreeMap::from([("CombatList".to_owned(), "Onslaught".to_owned())]);
    let shown: Vec<_> = shown_effect_lines(&buffs, &combat)
        .into_iter()
        .map(|line| line.label)
        .collect();
    assert_eq!(shown, ["Aura/Buff Skills", "Combat Buffs"]);
}

#[test]
fn poe_2_skill_headers_have_no_mines_row() {
    assert_eq!(SkillHeaderLabels::of(Game::Poe1).mines, Some("Mines"));
    assert_eq!(SkillHeaderLabels::of(Game::Poe2).mines, None);
}
