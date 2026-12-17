use std::collections::BTreeMap;

use pob_app::SidebarRow;

use super::{SummaryRow, summary_blocks};
use crate::BuildView;
use crate::tests::loaded_state;
use crate::views::{DeltaDirection, NonFiniteKind};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn sidebar_row(key: &str, label: &str, text: &str) -> SidebarRow {
    SidebarRow {
        key: key.to_owned(),
        label: label.to_owned(),
        color: None,
        text: text.to_owned(),
        note: None,
        skill_part: None,
        source: None,
        negative: false,
        breakdown: None,
        scale: 1.0,
        lower_is_better: false,
    }
}

/// The build of the workbench fixture with `player` sidebar blocks and `stats`.
fn build(
    player: Vec<Vec<SidebarRow>>,
    stats: &[(&str, f64)],
) -> Result<BuildView, Box<dyn std::error::Error>> {
    let mut build = loaded_state()?.build_view()?.ok_or("no build view")?;
    build.sidebar.player = player;
    build.sidebar.minion = None;
    build.stats = stats
        .iter()
        .map(|(key, value)| ((*key).to_owned(), *value))
        .collect();
    build.non_finite_stats = BTreeMap::new();
    Ok(build)
}

fn texts(row: &SummaryRow) -> (&str, &str, &str) {
    (
        row.key.as_str(),
        row.primary_text.as_str(),
        row.compared_text.as_str(),
    )
}

#[test]
fn the_blocks_keep_their_gaps_and_a_label_only_row_shows_apart_from_its_stat() -> TestResult {
    let immune = SidebarRow {
        note: Some("Immune".to_owned()),
        ..sidebar_row("ChaosResist:Immune", "Chaos Resistance", "75%")
    };
    let primary = build(
        vec![
            vec![sidebar_row("Life", "Life", "100")],
            vec![sidebar_row("Armour", "Armour", "50")],
            vec![sidebar_row("ChaosResist", "Chaos Resistance", "30%")],
        ],
        &[("Armour", 50.0), ("ChaosResist", 30.0), ("Life", 100.0)],
    )?;
    let compared = build(
        vec![vec![sidebar_row("Life", "Life", "120")], vec![immune]],
        &[("ChaosResist", 75.0), ("Life", 120.0)],
    )?;
    let blocks = summary_blocks(&primary, &compared);
    assert_eq!(blocks.len(), 4);
    assert_eq!(texts(&blocks[0][0]), ("Life", "100", "120"));
    let life = blocks[0][0].change.clone().ok_or("Life changes")?;
    assert_eq!(
        (life.text.as_str(), life.direction),
        ("+20 (+20%)", DeltaDirection::Positive)
    );
    assert_eq!(texts(&blocks[1][0]), ("Armour", "50", "0"));
    assert_eq!(texts(&blocks[2][0]), ("ChaosResist", "30%", "0"));
    assert_eq!(texts(&blocks[3][0]), ("ChaosResist:Immune", "-", "Immune"));
    assert_eq!(blocks[3][0].change, None);
    Ok(())
}

#[test]
fn a_lower_stat_that_is_better_and_a_non_finite_stat_show_their_change() -> TestResult {
    let taken = SidebarRow {
        lower_is_better: true,
        ..sidebar_row("PhysicalTakenHit", "Phys taken", "90")
    };
    let rows = vec![vec![taken, sidebar_row("Speed", "Speed", "1")]];
    let primary = build(rows.clone(), &[("PhysicalTakenHit", 100.0), ("Speed", 2.0)])?;
    let mut compared = build(rows, &[("PhysicalTakenHit", 90.0)])?;
    compared
        .non_finite_stats
        .insert("Speed".to_owned(), NonFiniteKind::Inf);
    let blocks = summary_blocks(&primary, &compared);
    let changes: Vec<_> = blocks[0]
        .iter()
        .map(|row| {
            row.change
                .clone()
                .map(|change| (change.text, change.direction))
        })
        .collect();
    assert_eq!(
        changes,
        [
            Some(("-10 (-10%)".to_owned(), DeltaDirection::Positive)),
            Some(("2 → inf".to_owned(), DeltaDirection::Neutral)),
        ]
    );
    Ok(())
}
