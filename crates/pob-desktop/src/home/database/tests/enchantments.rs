//! The enchantments of a cluster jewel.

use pob_session::database::{DEFAULT_ITEM_LEVEL, OpenSlot};
use serde_json::Value;

use super::*;

const SPEED: &str = "Added Small Passive Skills also grant: 3% increased Attack Speed";

/// A cluster jewel, a modifier that a fire jewel does not have, and one that adds a notable.
pub(super) fn jewel_data() -> (Value, [Value; 2]) {
    let mut jewel = item_base("Large Cluster Jewel", "Jewel", &["jewel", "default"]);
    jewel["sub_type"] = json!("Cluster");
    let affix = |id: &str, affix_type: &str, line: &str, keys: Value, weights: Value| {
        json!({"id": id, "affix_type": affix_type, "source": "cluster_jewel", "affix_name": id,
            "lines": [line], "level": 1, "group": id, "mod_tags": [],
            "weight_keys": keys, "weight_vals": weights})
    };
    let attack = "affliction_attack_damage_";
    let speed = affix(
        "Speed",
        "suffix",
        SPEED,
        json!([attack, "default"]),
        json!([250, 0]),
    );
    let brute = affix(
        "Notable",
        "prefix",
        "1 Added Passive Skill is Brute",
        json!([attack, "default"]),
        json!([300, 100]),
    );
    (jewel, [speed, brute])
}

/// The enchantment that shows, and the weight of all modifiers. `None` for the weight when the
/// odds do not show.
fn shown(test: &mut PageTest<'_>) -> Option<(String, Option<u32>)> {
    let has_panel = test.cx.debug_bounds("database-odds").is_some();
    let name = test.shown_variant()?;
    test.page.read_with(test.cx, |page, _| {
        let view = page.entry()?;
        let odds = view.odds.as_ref().filter(|_| has_panel);
        let total = odds.map(|odds| odds.choices.odds(&view.sections).total);
        Some((name, total))
    })
}

/// Checks the enchantment that shows and the weight of all modifiers, as in [`shown`].
#[track_caller]
fn assert_shown(test: &mut PageTest<'_>, name: &str, total: Option<u32>) {
    assert_eq!(shown(test), Some((name.to_owned(), total)));
}

/// Opens the modifiers of the cluster jewel.
fn open_jewel<'a>(label: &str, cx: &'a mut TestAppContext) -> Option<PageTest<'a>> {
    let test = open_overview(label, cx)?;
    test.cx.simulate_resize(size(px(1440.), px(900.)));
    settle(test.cx);
    click(test.cx, "database-filter-Modifiers-Jewel");
    Some(test)
}

/// Chooses the enchantment that `search` finds in the drop-down.
fn choose(test: &mut PageTest<'_>, search: &str) {
    click(test.cx, "item-variant-0");
    test.cx.simulate_input(search);
    settle(test.cx);
    test.cx.simulate_keystrokes("enter");
    settle(test.cx);
}

#[gpui::test]
fn an_enchantment_shows_its_odds(cx: &mut TestAppContext) {
    let Some(mut test) = open_jewel("database_enchantment", cx) else {
        return;
    };
    assert_shown(&mut test, "Any", None);
    choose(&mut test, "attack damage -while");
    assert_shown(&mut test, "Attack Damage", Some(550));
    let odds = |test: &PageTest<'_>| {
        test.page.read_with(test.cx, |page, _| {
            let view = page.entry()?;
            let choices = &view.odds.as_ref()?.choices;
            let open = view.open_affixes.len();
            Some((choices.counts(), choices.slot, choices.item_level, open))
        })
    };
    click(test.cx, "database-want-0-0");
    click(test.cx, "database-affix-0-0");
    click(test.cx, "database-slot-Prefix");
    let level = DEFAULT_ITEM_LEVEL;
    assert_eq!(odds(&test), Some(((1, 0), OpenSlot::Prefix, level, 1)));
    // The modifiers have other positions, and the room on the item is the same.
    choose(&mut test, "fire damage");
    assert_shown(&mut test, "Fire Damage", Some(100));
    assert_eq!(odds(&test), Some(((0, 0), OpenSlot::Prefix, level, 0)));
    choose(&mut test, "any");
    assert_shown(&mut test, "Any", None);
}

#[gpui::test]
fn the_chosen_enchantment_stays_after_the_search(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_enchantment_search", cx) else {
        return;
    };
    test.search("increased fire damage");
    click(test.cx, "database-category-Modifiers");
    assert_shown(&mut test, "Fire Damage", Some(100));
    // The next letters of a search can find another enchantment of the same jewel.
    test.search("increased cold damage");
    assert_shown(&mut test, "Cold Damage", Some(100));
    choose(&mut test, "attack damage -while");
    test.search("");
    assert_shown(&mut test, "Attack Damage", Some(550));
}

#[gpui::test]
fn a_link_and_back_keep_the_enchantment(cx: &mut TestAppContext) {
    let Some(mut test) = open_jewel("database_enchantment_link", cx) else {
        return;
    };
    // The links are below the odds and the affixes.
    test.cx.simulate_resize(size(px(1440.), px(1200.)));
    choose(&mut test, "attack damage -while");
    click(test.cx, "database-link-0");
    let category = |test: &PageTest<'_>| test.selected().map(|(category, _)| category);
    assert_eq!(category(&test), Some(DatabaseCategory::Bases));
    assert_shown(&mut test, "Attack Damage", None);
    click(test.cx, "header-back");
    assert_eq!(category(&test), Some(DatabaseCategory::Modifiers));
    assert_shown(&mut test, "Attack Damage", Some(550));
    // The notable that a modifier adds opens from its tiers.
    click(test.cx, "database-affix-0-0");
    assert!(test.linked().contains(&"Brute".to_owned()));
    click(test.cx, "database-passive");
    assert_eq!(category(&test), Some(DatabaseCategory::Passives));
}
