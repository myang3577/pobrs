use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::{Files, changed_tables, render_table};

fn report(old: Value, new: Value) -> String {
    let files = |value| Files::from_values(BTreeMap::from([("data", value)]));
    let mut out = String::new();
    for (name, changes) in &changed_tables(&files(old), &files(new)) {
        render_table(&mut out, name, changes);
    }
    out
}

#[test]
fn rows_compare_by_id_and_levels_join() {
    let level = |damage: i32| json!({"damage": damage, "level": 1});
    let old = json!({
        "game": "poe2",
        "upstream_commit": "a",
        "gems": [{"id": "Old", "name": "Old Gem"}, {"id": "Arc", "name": "Ark"}],
        "skills": [{"id": "Arc", "levels": [level(1), level(2)], "stat_order": [1]}],
    });
    let new = json!({
        "game": "poe2",
        "upstream_commit": "b",
        "gems": [{"id": "Arc", "name": "Arc"}, {"id": "New", "name": "New Gem"}],
        "skills": [{"id": "Arc", "levels": [level(3), level(4)], "stat_order": [2]}],
    });
    assert_eq!(
        report(old, new),
        "\n### `data/gems`: 1 added, 1 removed, 1 changed\n\n\
         - Added: New (New Gem)\n- Removed: Old (Old Gem)\n\
         - Changed: Arc\n  - `name`: \"Ark\" → \"Arc\"\n\
         \n### `data/skills`: 0 added, 0 removed, 1 changed\n\n\
         - Changed: Arc\n  - `levels[].damage`: 1 → 3 (and 1 more)\n"
    );
}

#[test]
fn a_new_order_number_alone_is_not_a_change() {
    let table = |order: i32| json!({"item_affixes": [{"id": "A", "stat_order": [order]}]});
    assert_eq!(report(table(1), table(2)), "");
}

#[test]
fn a_text_list_shows_only_the_entries_that_differ() {
    let table = |tags: &[&str]| json!({"gems": [{"id": "A", "tags": tags}]});
    assert_eq!(
        report(table(&["area", "trap"]), table(&["area", "spell"])),
        "\n### `data/gems`: 0 added, 0 removed, 1 changed\n\n\
         - Changed: A\n  - `tags`: − \"trap\", + \"spell\"\n"
    );
}

#[test]
fn rows_with_the_same_name_stay_apart() {
    let old = json!({"rares": [{"name": "Ring", "raw": "a"}, {"name": "Ring", "raw": "b"}]});
    let new = json!({"rares": [{"name": "Ring", "raw": "a"}, {"name": "Ring", "raw": "c"}]});
    assert_eq!(
        report(old, new),
        "\n### `data/rares`: 0 added, 0 removed, 1 changed\n\n\
         - Changed: Ring #2\n  - `raw`: \"b\" → \"c\"\n"
    );
}

#[test]
fn a_change_late_in_a_long_value_is_visible() {
    let text = |end: &str| json!({"gems": [{"id": "A", "text": "x".repeat(200) + end}]});
    let out = report(text("old"), text("new"));
    assert!(
        out.contains("xxold\" → …") && out.contains("xxnew\""),
        "{out}"
    );

    let raw = |line: &str| json!({"uniques": [{"name": "U", "raw": format!("U\nRing\n{line}")}]});
    let out = report(raw("Old line"), raw("New line"));
    assert!(
        out.ends_with("  - `raw`: − \"Old line\", + \"New line\"\n"),
        "{out}"
    );

    let life = |last: u32| {
        let mut values = vec![1000; 60];
        values[59] = last;
        json!({"monster_tables": {"life": values}})
    };
    let out = report(life(1000), life(2000));
    assert!(
        out.ends_with("- Changed: life\n  - `[]`: 1000 → 2000\n"),
        "{out}"
    );
}

#[test]
fn entries_of_a_list_stay_apart() {
    let rune = |lines: [&str; 2]| {
        let slots: Vec<_> = lines.iter().map(|line| json!({"lines": [line]})).collect();
        json!({"runes": [{"id": "A", "slots": slots}]})
    };
    let out = report(rune(["a", "b"]), rune(["c", "d"]));
    assert!(out.contains("`slots[0].lines`: − \"a\", + \"c\""), "{out}");
    assert!(out.contains("`slots[1].lines`: − \"b\", + \"d\""), "{out}");
}

#[test]
fn a_link_between_nodes_is_a_change_and_its_order_is_not() {
    let node = |edges: &[u32]| json!({"nodes": [{"id": 1, "out_edges": edges}]});
    assert_eq!(report(node(&[2, 3]), node(&[3, 2])), "");
    let out = report(node(&[2, 3]), node(&[2, 4]));
    assert!(out.contains("`out_edges`: − \"3\", + \"4\""), "{out}");
}

#[test]
fn a_new_foulborn_modifier_does_not_rename_others() {
    let rows = |originals: &[&str]| {
        let rows: Vec<_> = originals
            .iter()
            .map(|line| json!({"unique": "U", "original": [line], "mutated": ["m"]}))
            .collect();
        json!({"foulborn": rows})
    };
    assert_eq!(
        report(rows(&["a", "c"]), rows(&["a", "b", "c"])),
        "\n### `data/foulborn`: 1 added, 0 removed, 0 changed\n\n- Added: U: [\"b\"]\n"
    );
}

#[test]
fn stat_descriptions_count_each_description() {
    let scope = |text: &str| {
        json!({"stat_descriptions": {"scopes": {"s": {"descriptions": [
            {"stats": ["a"], "text": text}, {"stats": ["b"], "text": text},
        ]}}}})
    };
    assert_eq!(
        report(scope("old"), scope("new")),
        "\n### `data/scopes`: 0 added, 0 removed, 2 changed\n\n"
    );
}
