use pob_build::SidebarRow;

use super::{SummaryRow, summary_blocks};
use crate::BuildView;
use crate::tests::loaded_state;
use crate::views::DeltaDirection;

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

/// The build of the session fixture with `player` sidebar blocks and `stats`.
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
    let armour = blocks[1][0].change.clone().ok_or("Armour changes")?;
    assert_eq!(
        (armour.text.as_str(), armour.direction),
        ("-50 (-100%)", DeltaDirection::Negative),
        "a stat that the compared build lacks is lost"
    );
    assert_eq!(
        texts(&blocks[2][0]),
        ("ChaosResist", "30%", "75%"),
        "a stat that the list of the compared build leaves out keeps its value"
    );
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
    compared.stats.insert("Speed".to_owned(), f64::INFINITY);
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

#[test]
fn the_size_of_a_change_orders_percentages_and_numbers() -> TestResult {
    let rows = vec![vec![
        sidebar_row("Life", "Life", "100"),
        sidebar_row("Mana", "Mana", "0"),
        sidebar_row("BlockChance", "Block chance", "1%"),
        sidebar_row("CritMultiplier", "Crit multiplier", "500%"),
        sidebar_row("Speed", "Speed", "2"),
    ]];
    let stats = |values: [f64; 5]| {
        ["Life", "Mana", "BlockChance", "CritMultiplier", "Speed"]
            .into_iter()
            .zip(values)
            .collect::<Vec<_>>()
    };
    let primary = build(rows.clone(), &stats([100., 0., 1., 500., 2.]))?;
    let compared = build(rows, &stats([150., 40., 3., 250., 2.]))?;
    let blocks = summary_blocks(&primary, &compared);
    let sizes: Vec<String> = blocks[0]
        .iter()
        .map(|row| format!("{:.1}", row.change_size))
        .collect();
    assert_eq!(sizes, ["50.0", "100.0", "2.0", "50.0", "0.0"]);
    let zero: Vec<&str> = blocks[0]
        .iter()
        .filter(|row| row.is_zero_in_one)
        .map(|row| row.key.as_str())
        .collect();
    assert_eq!(zero, ["Mana"]);
    let from_zero = |key: &str| {
        let row = blocks[0].iter().find(|row| row.key == key);
        row.map(|row| row.is_from_zero)
    };
    assert_eq!(from_zero("Mana"), Some(true));
    assert_eq!(from_zero("Life"), Some(false));
    Ok(())
}
