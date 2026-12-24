//! The rows that show and the columns of the sections.

use pob_build::{ConfigHeadingView, ConfigOptionView, ConfigSectionView};
use pob_data_gen::game_data::{ConfigOptionKind, ConfigOptionValue};

use super::{TestResult, build, option, saved, section, uses};
use crate::BuildView;
use crate::views::config_tab::layout::{
    SectionPosition, SectionSize, column_count, section_positions,
};
use crate::views::config_tab::visible::visible_options;

const SECTION_WIDTH: f32 = 360.;

fn skill_section() -> ConfigSectionView {
    ConfigSectionView {
        name: "Skill Options".to_owned(),
        column: Some(2),
        headings: vec![ConfigHeadingView {
            id: "h".to_owned(),
            label: "Unhinge:".to_owned(),
            before: 1,
            show_all_excluded: true,
        }],
        options: vec![
            ConfigOptionView {
                default: Some(ConfigOptionValue::Number(0.)),
                ..option("1", ConfigOptionKind::Count)
            },
            ConfigOptionView {
                default: Some(ConfigOptionValue::Number(0.)),
                show_all_excluded: true,
                ..option("2", ConfigOptionKind::Count)
            },
            ConfigOptionView {
                default: Some(ConfigOptionValue::Number(0.)),
                hide_if_invalid: true,
                ..option("3", ConfigOptionKind::Count)
            },
        ],
    }
}

/// The options that show, each below its heading.
fn labels(build: &BuildView, query: &str, show_all: bool) -> Vec<String> {
    let sections = [skill_section()];
    visible_options(&sections, build, query, show_all)
        .into_iter()
        .map(|visible| {
            let heading = visible.heading.unwrap_or_default();
            let invalid = if visible.invalid { " (invalid)" } else { "" };
            format!("{heading}{}{invalid}", visible.row.option.label)
        })
        .collect()
}

#[test]
fn shows_the_options_that_the_build_uses_with_the_heading_that_it_uses() -> TestResult {
    let mut build = build()?;
    assert_eq!(labels(&build, "", false), Vec::<String>::new());
    uses(&mut build, &["1", "h", "2"]);
    assert_eq!(labels(&build, "", false), ["Option 1", "Unhinge:Option 2"]);
    uses(&mut build, &["1", "2"]);
    assert_eq!(labels(&build, "", false), ["Option 1", "Option 2"]);
    Ok(())
}

#[test]
fn marks_a_changed_option_that_the_build_does_not_use_as_invalid() -> TestResult {
    let mut build = build()?;
    saved(&mut build, "option1", "4");
    saved(&mut build, "option3", "4");
    assert_eq!(labels(&build, "", false), ["Option 1 (invalid)"]);
    Ok(())
}

#[test]
fn exposes_the_options_that_show_all_does_not_exclude() -> TestResult {
    assert_eq!(labels(&build()?, "", true), ["Option 1", "Option 3"]);
    Ok(())
}

#[test]
fn matches_the_label_and_the_heading_of_each_option_with_alternatives() -> TestResult {
    let mut build = build()?;
    uses(&mut build, &["1", "h", "2"]);
    assert_eq!(labels(&build, "UNHINGE", false), ["Unhinge:Option 2"]);
    assert_eq!(
        labels(&build, " option 1|unhinge ", false),
        ["Option 1", "Unhinge:Option 2"]
    );
    assert_eq!(labels(&build, "option -1", false), ["Unhinge:Option 2"]);
    Ok(())
}

#[test]
fn finds_an_option_by_its_full_and_its_short_label() -> TestResult {
    let mut build = build()?;
    uses(&mut build, &["9"]);
    let sections = [section(
        "Enemy Stats",
        vec![ConfigOptionView {
            label: "Is the enemy a Boss?".to_owned(),
            ..option("9", ConfigOptionKind::Check)
        }],
    )];
    for query in ["enemy type", "is the enemy a boss"] {
        let found = visible_options(&sections, &build, query, false);
        assert_eq!(found.len(), 1, "{query}");
    }
    assert!(visible_options(&sections, &build, "map", false).is_empty());
    Ok(())
}

#[test]
fn packs_sections_in_their_columns_while_they_fit() {
    let sizes = [
        (Some(1), 200.),
        (Some(2), 300.),
        (Some(1), 100.),
        (Some(3), 50.),
    ]
    .map(|(column, height)| SectionSize { column, height });
    let count = column_count(1100., SECTION_WIDTH);
    assert_eq!(
        section_positions(&sizes, count, 1000., 18.),
        [
            SectionPosition {
                column: 0,
                offset: 0.
            },
            SectionPosition {
                column: 1,
                offset: 0.
            },
            SectionPosition {
                column: 0,
                offset: 218.
            },
            SectionPosition {
                column: 2,
                offset: 0.
            },
        ]
    );
}

#[test]
fn moves_a_section_to_the_shortest_column_when_its_column_is_full_or_absent() {
    let sizes = [(Some(1), 500.), (Some(1), 400.), (Some(3), 100.)]
        .map(|(column, height)| SectionSize { column, height });
    let count = column_count(740., SECTION_WIDTH);
    assert_eq!(
        section_positions(&sizes, count, 800., 18.),
        [
            SectionPosition {
                column: 0,
                offset: 0.
            },
            SectionPosition {
                column: 1,
                offset: 0.
            },
            SectionPosition {
                column: 1,
                offset: 418.
            },
        ]
    );
    let wide =
        [(Some(1), 200.), (Some(3), 100.)].map(|(column, height)| SectionSize { column, height });
    assert_eq!(
        section_positions(&wide, column_count(1150., 560.), 1000., 24.),
        [
            SectionPosition {
                column: 0,
                offset: 0.
            },
            SectionPosition {
                column: 1,
                offset: 0.
            },
        ]
    );
}
