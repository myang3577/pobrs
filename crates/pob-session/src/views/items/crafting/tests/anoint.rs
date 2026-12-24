use pob_build::AnointRankEntry;
use pob_data_gen::tree::{NodeKind, TreeNode};

use crate::views::DeltaDirection;
use crate::views::items::crafting::anoint::{
    AnointOption, MAX_ANOINT_RESULTS, anoint_button_count, anoint_button_label, anoint_notables,
    apply_label, delta_badge, filter_notables, format_relative_delta, format_signed_delta,
    ranks_anoints,
};

fn node(id: u32, kind: NodeKind, name: &str, recipe: &[&str]) -> TreeNode {
    let mut node: TreeNode = serde_json::from_value(serde_json::json!({
        "id": id,
        "name": name,
        "kind": "normal",
        "ascendancy_name": null,
        "class_start_index": null,
        "group_id": null,
        "orbit": null,
        "orbit_index": null,
        "stats": [],
        "out_edges": [],
        "in_edges": [],
        "grant_passive_points": 0,
        "mastery_effect_ids": [],
        "unlock_nodes": [],
        "free_allocate": false,
    }))
    .unwrap_or_else(|error| unreachable!("{error}"));
    node.kind = kind;
    node.recipe = recipe.iter().map(|oil| (*oil).to_owned()).collect();
    node
}

#[test]
fn lists_non_ascendancy_notables_by_name() {
    let mut ascendant = node(2, NodeKind::Notable, "Unstoppable", &[]);
    ascendant.ascendancy_name = Some("Juggernaut".to_owned());
    let nodes = [
        node(1, NodeKind::Notable, "Zephyr", &[]),
        ascendant,
        node(3, NodeKind::Keystone, "Resolute Technique", &[]),
        node(4, NodeKind::Notable, "Beef", &[]),
    ];
    let names: Vec<String> = anoint_notables(&nodes)
        .into_iter()
        .map(|option| option.name)
        .collect();
    assert_eq!(names, ["Beef", "Zephyr"]);
}

#[test]
fn prefers_notables_with_a_recipe_when_the_tree_has_recipes() {
    let nodes = [
        node(1, NodeKind::Notable, "Anointable Notable", &["ClearOil"]),
        node(2, NodeKind::Notable, "Cluster Only Notable", &[]),
    ];
    let names: Vec<String> = anoint_notables(&nodes)
        .into_iter()
        .map(|option| option.name)
        .collect();
    assert_eq!(names, ["Anointable Notable"]);
}

fn option(name: &str, stats: &[&str], recipe: &[&str]) -> AnointOption {
    AnointOption {
        id: 1,
        name: name.to_owned(),
        stats: stats.iter().map(|stat| (*stat).to_owned()).collect(),
        recipe: recipe.iter().map(|oil| (*oil).to_owned()).collect(),
    }
}

#[test]
fn finds_notables_by_name_stat_or_oil_and_lists_25_at_most() {
    let notables = [
        option(
            "Whispers of Doom",
            &["You can apply an additional Curse"],
            &["Golden Oil"],
        ),
        option("Heart of Ice", &["+10% to Cold Resistance"], &["Azure Oil"]),
    ];
    let names = |query: &str| -> Vec<&str> {
        filter_notables(&notables, query)
            .into_iter()
            .map(|option| option.name.as_str())
            .collect()
    };
    assert_eq!(names("curse"), ["Whispers of Doom"]);
    assert_eq!(names(" AZURE "), ["Heart of Ice"]);
    assert_eq!(names("(curse|cold) -name:heart"), ["Whispers of Doom"]);
    assert_eq!(names("oil:azure"), ["Heart of Ice"]);
    assert_eq!(names("").len(), 2);
    let many: Vec<AnointOption> = (0..30)
        .map(|at| option(&format!("N{at}"), &[], &[]))
        .collect();
    assert_eq!(filter_notables(&many, "").len(), MAX_ANOINT_RESULTS);
}

#[test]
fn names_the_buttons_after_the_anoint_slot_and_the_choice() {
    assert_eq!(anoint_button_label(0), "Anoint...");
    assert_eq!(anoint_button_label(1), "Anoint 2...");
    assert_eq!(anoint_button_count(2, 0), 1);
    assert_eq!(anoint_button_count(2, 1), 2);
    assert_eq!(anoint_button_count(1, 1), 1);
    assert_eq!(
        apply_label(Some("Heart of Ice"), Some("Beef")),
        "Anoint Heart of Ice"
    );
    assert_eq!(apply_label(None, Some("Beef")), "Remove Beef");
    assert_eq!(apply_label(None, None), "No anoint");
}

#[test]
fn ranks_only_the_equipped_amulet() {
    assert!(ranks_anoints(Some("Amulet")));
    assert!(!ranks_anoints(Some("Ring 1")));
    assert!(!ranks_anoints(None));
}

#[test]
fn formats_stat_changes_as_compact_signed_badges() {
    assert_eq!(format_signed_delta(1234.0), "+1.2k");
    assert_eq!(format_signed_delta(-12.0), "-12");
    assert_eq!(format_signed_delta(0.04), "0");
    assert_eq!(format_signed_delta(2.5e6), "+2.5M");
    assert_eq!(format_signed_delta(f64::NAN), "—");
    assert_eq!(format_relative_delta(0.045), "+4.5%");
    assert_eq!(format_relative_delta(-0.0001), "0.0%");
    let entry = AnointRankEntry {
        node_id: 1,
        name: "Heart of Ice".to_owned(),
        stats: Vec::new(),
        recipe: Vec::new(),
        delta: 1500.0,
        relative_delta: Some(0.1),
    };
    assert_eq!(
        delta_badge(&entry),
        (DeltaDirection::Positive, "+1.5k (+10.0%)".to_owned())
    );
}
