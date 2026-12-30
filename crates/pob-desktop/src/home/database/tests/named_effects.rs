//! Effects and reminders on a unique card.

use super::*;

pub(super) fn add_passive(
    tree: &mut pob_data_gen::tree::PassiveTreeData,
) -> Result<(), serde_json::Error> {
    let node = serde_json::from_value(json!({
        "id": 6, "name": "Vigilance", "kind": "notable", "ascendancy_name": null,
        "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
        "out_edges": [], "in_edges": [], "grant_passive_points": 0,
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "stats": ["Modifiers to Chance to Suppress Spell Damage instead apply to \
            Chance to Dodge Spell Hits at 50% of their value"]
    }))?;
    tree.nodes.push(node);
    Ok(())
}

pub(super) fn add_reminders(data: &mut GameDataBundle) -> Result<(), serde_json::Error> {
    data.stat_descriptions = serde_json::from_value(json!({
        "scopes": {"stat_descriptions": {"parent": null, "stat_index": {}, "descriptions": [
            {"stats": ["fortify"], "variants": [{"limits": [[1, 1]], "text": "Melee Hits Fortify",
                "transforms": [], "gem_quality": false, "reminder_ids": ["Fortify"]}]}
        ]}},
        "value_names": {},
        "reminder_texts": {"Fortify": {"text": "(Fortify reduces damage from hits)"}}
    }))?;
    Ok(())
}

#[gpui::test]
fn changing_the_variant_changes_the_reminder_and_the_passive_link(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_named_effects", cx) else {
        return;
    };
    test.cx.simulate_resize(size(px(1000.), px(900.)));
    test.search("named belt");
    let reminder = "database-item-explicit-0-note-0";
    let passive = "database-listed-0-0";
    assert!(test.cx.debug_bounds(reminder).is_some());
    assert!(test.cx.debug_bounds(passive).is_none());
    click(test.cx, "item-variant-0");
    test.cx.simulate_keystrokes("up enter");
    settle(test.cx);
    assert!(test.cx.debug_bounds(reminder).is_none());
    click(test.cx, passive);
    assert_eq!(
        test.selected(),
        Some((DatabaseCategory::Passives, "6".to_owned()))
    );
    let card = test.cx.debug_bounds("database-card");
    let pane = test.cx.debug_bounds("database-details");
    assert!(
        card.zip(pane)
            .is_some_and(|(card, pane)| card.right() <= pane.right())
    );
    click(test.cx, "database-back");
    assert!(test.cx.debug_bounds(passive).is_some());
}
