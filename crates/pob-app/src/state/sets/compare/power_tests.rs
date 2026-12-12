//! The compare power report of upstream `CompareTab:ComparePowerBuilder`.

use super::tests::{build_xml, loaded};
use crate::{ComparePowerCategories, ComparePowerCategory, ComparePowerRow};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ALL: ComparePowerCategories = ComparePowerCategories {
    tree: true,
    items: true,
    skill_gems: true,
    support_gems: true,
    config: true,
};

fn ring(name: &str, life: u32) -> String {
    format!("Rarity: UNIQUE\n{name}\nGold Ring\nImplicits: 0\n+{life} to maximum Life")
}

fn items_xml(ring_text: &str) -> String {
    format!(
        "<Items activeItemSet=\"1\"><Item id=\"1\">{ring_text}</Item>\
         <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/></ItemSet></Items>"
    )
}

#[test]
fn nodes_and_items_of_the_compared_build_have_their_change() -> TestResult {
    let mut state = loaded(&build_xml(10, "1", &items_xml(&ring("Band", 20))))?;
    state.add_compared_build(
        &build_xml(10, "1,2", &items_xml(&ring("Loop", 50))),
        "Other",
    )?;
    let snapshot = state.compare_power_snapshot(0)?;
    let strength = snapshot.compute("Str", ALL)?;
    assert_eq!(
        strength.rows,
        [ComparePowerRow {
            category: ComparePowerCategory::Tree,
            name: "Bonus".to_owned(),
            impact: 10.0,
            percent: 50.0,
            points: Some(1),
            per_point: Some(10.0),
            node_id: Some(2),
            rarity: None,
        }]
    );
    let life = snapshot.compute("Life", ALL)?;
    let rows: Vec<_> = life
        .rows
        .iter()
        .map(|row| {
            (
                row.category,
                row.name.as_str(),
                row.impact,
                row.rarity.as_deref(),
            )
        })
        .collect();
    // 10 Strength gives 5 life.
    assert_eq!(
        rows,
        [
            (ComparePowerCategory::Tree, "Bonus", 5.0, None),
            (
                ComparePowerCategory::Item,
                "Loop, Gold Ring, Ring 1",
                30.0,
                Some("UNIQUE")
            )
        ]
    );
    let none = ComparePowerCategories {
        tree: false,
        items: false,
        ..ALL
    };
    assert_eq!(snapshot.compute("Life", none)?.rows, []);
    Ok(())
}

#[test]
fn an_item_of_the_same_name_is_not_a_change() -> TestResult {
    let mut state = loaded(&build_xml(10, "1", &items_xml(&ring("Band", 20))))?;
    state.add_compared_build(&build_xml(10, "1", &items_xml(&ring("Band", 50))), "Other")?;
    let report = state.compare_power_snapshot(0)?.compute("Life", ALL)?;
    assert_eq!(report.rows, []);
    Ok(())
}
