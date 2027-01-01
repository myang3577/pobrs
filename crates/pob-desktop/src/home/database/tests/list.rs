//! The list of the entries and its groups.

use std::sync::Arc;

use pob_session::database::{DatabaseEntry, EntryArt};

use super::*;
use crate::assets::row_icon::RowIcon;
use crate::home::database::catalog::Row;
use crate::home::database::list::{ListRow, grouped};

/// The titles with their counts, and the names of the entries.
fn texts(rows: &[ListRow]) -> Vec<String> {
    let text = |row: &ListRow| match row {
        ListRow::Title(title, count) => format!("{title}: {count}"),
        ListRow::Entry(row) => row.entry.name.clone(),
    };
    rows.iter().map(text).collect()
}

#[gpui::test]
fn the_base_items_show_in_groups_and_the_keys_skip_the_titles(cx: &mut TestAppContext) {
    let Some(test) = open_page("database_groups", cx) else {
        return;
    };
    let key = |name: &str| Some((DatabaseCategory::Bases, format!(", {name}")));
    click(test.cx, "database-category-Bases");
    let all = [
        "Belt: 2",
        "Leather Belt",
        "Linen Belt",
        "Helmet: 1",
        "Iron Hat",
        "Jewel (Cluster): 1",
        "Large Cluster Jewel",
    ];
    let shown = test
        .page
        .read_with(test.cx, |page, _| texts(&page.rows.borrow()));
    assert_eq!(shown, all);
    assert_eq!(test.selected(), key("Leather Belt"));
    test.cx.simulate_keystrokes("down down");
    settle(test.cx);
    assert_eq!(test.selected(), key("Iron Hat"));
    click(test.cx, "database-title-0");
    assert_eq!(test.selected(), key("Iron Hat"));
}

/// A base item with the name `name` in the group `group`.
fn base(name: &str, group: &str) -> Arc<Row> {
    Arc::new(Row {
        entry: DatabaseEntry {
            key: name.to_owned(),
            name: name.to_owned(),
            detail: String::new(),
            group: Some(group.to_owned()),
            level: None,
            filters: Vec::new(),
            lines: Vec::new(),
            legacy_lines: Vec::new(),
            art: EntryArt::None,
        },
        icon: RowIcon::None,
        color: None,
    })
}

#[test]
fn the_group_with_the_best_match_comes_first() {
    let matches = vec![
        base("Chain Belt", "Belt"),
        base("Chain Boots", "Boots"),
        base("Leather Belt", "Belt"),
    ];
    assert_eq!(
        texts(&grouped(matches)),
        [
            "Belt: 2",
            "Chain Belt",
            "Leather Belt",
            "Boots: 1",
            "Chain Boots"
        ]
    );
}
