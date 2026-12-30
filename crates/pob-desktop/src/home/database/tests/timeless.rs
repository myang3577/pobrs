//! What a Timeless Jewel does to passives.

use pob_data_gen::game_data::{LegionData, LegionNodeDef};

use super::*;

/// The text of a jewel with one conqueror.
pub(super) const VANITY: &str = "Limited to: 1 Historic\n\
    Bathed in the blood of (100-8000) sacrificed in the name of Doryani";

/// The keystone of the jewel and a long list of notables.
pub(super) fn legion() -> LegionData {
    let node = |id: String, name: String, line: &str| LegionNodeDef {
        id,
        name,
        stat_lines: vec![line.to_owned()],
        sorted_stats: Vec::new(),
        stats: Vec::new(),
    };
    let keystone = node(
        "vaal_keystone_3".to_owned(),
        "Corrupted Soul".to_owned(),
        "Gain Life as Extra Energy Shield",
    );
    let notables = (1..=9).map(|index| {
        let name = format!("Ritual {index}");
        node(format!("vaal_notable_{index}"), name, "Curse Effect")
    });
    LegionData {
        nodes: std::iter::once(keystone).chain(notables).collect(),
        ..LegionData::default()
    }
}

#[gpui::test]
fn the_keystones_of_a_jewel_are_open_and_its_long_lists_are_closed(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_timeless", cx) else {
        return;
    };
    test.search("corrupted soul");
    assert_eq!(
        test.selected().map(|(_, key)| key).as_deref(),
        Some("Glorious Vanity, Linen Belt")
    );
    let sections = |test: &PageTest<'_>| {
        test.page.read_with(test.cx, |page, _| {
            let DetailsState::Ready(view) = &page.details.state else {
                return Vec::new();
            };
            let sections = view.sections.iter().enumerate();
            sections
                .map(|(index, section)| {
                    (section.title.clone(), view.open_sections.contains(&index))
                })
                .filter(|(title, _)| title == "Keystones" || title == "New notables")
                .collect()
        })
    };
    let expected = |notables| {
        [
            ("Keystones".to_owned(), true),
            ("New notables".to_owned(), notables),
        ]
    };
    assert_eq!(sections(&test), expected(false));
    let index = test.page.read_with(test.cx, |page, _| {
        let DetailsState::Ready(view) = &page.details.state else {
            return None;
        };
        let mut sections = view.sections.iter();
        sections.position(|section| section.title == "New notables")
    });
    let button = match index {
        Some(1) => "database-section-1",
        Some(2) => "database-section-2",
        _ => "database-section-3",
    };
    click(test.cx, button);
    assert_eq!(sections(&test), expected(true));
}
