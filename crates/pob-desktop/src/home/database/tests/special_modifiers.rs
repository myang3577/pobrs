//! The enchantments and the Synthesis implicits.

use std::collections::BTreeMap;

use super::*;

/// Gives the belts enough enchantments for a search, a helmet the enchantments of a skill, and the
/// game a Synthesis implicit with two tiers.
pub(super) fn add_to(data: &mut GameDataBundle) -> Result<(), serde_json::Error> {
    let belt = (1..=60).map(|number| format!("+{number} to Armour while Fortified"));
    let source = |lines: Vec<String>| BTreeMap::from([("ENDGAME".to_owned(), lines)]);
    let enchantments = &mut data.enchantments;
    let by_type = &mut enchantments.by_type;
    by_type.insert("Belt".to_owned(), source(belt.collect()));
    for skill in ["Arc", "Zap"] {
        let lines = source(vec![format!("40% increased {skill} Damage")]);
        enchantments.helmet.insert(skill.to_owned(), lines);
    }
    let helmet = item_base("Iron Hat", "Helmet", &["helmet", "default"]);
    data.bases.push(serde_json::from_value(helmet)?);
    for (level, value) in [(1, 10), (15, 12)] {
        let affix = json!({"id": format!("Synthesis{level}"), "affix_type": "synthesis",
            "source": "synthesis", "affix_name": "", "group": "Accuracy", "mod_tags": [],
            "lines": [format!("{value}% increased Global Accuracy Rating")], "level": level,
            "weight_keys": [], "weight_vals": []});
        data.item_affixes.push(serde_json::from_value(affix)?);
    }
    Ok(())
}

#[gpui::test]
fn a_long_section_has_its_own_search(cx: &mut TestAppContext) {
    let Some(test) = open_overview("database_enchantments", cx) else {
        return;
    };
    click(test.cx, "database-filter-Modifiers-Belt");
    let last = "database-modifier-1-59";
    // The enchantments are behind their title, as the other origins are.
    assert!(test.cx.debug_bounds(last).is_none());
    click(test.cx, "database-section-1");
    assert!(test.cx.debug_bounds(last).is_some());
    click(test.cx, "database-section-search-1");
    test.cx.simulate_input("+60 armour");
    settle(test.cx);
    assert!(test.cx.debug_bounds(last).is_some());
    assert!(test.cx.debug_bounds("database-modifier-1-0").is_none());
    test.cx.simulate_input(" nothing");
    settle(test.cx);
    assert!(test.cx.debug_bounds(last).is_none());
}

#[gpui::test]
fn a_legacy_section_is_closed_at_first(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_legacy", cx) else {
        return;
    };
    test.search("iron hat");
    let skill = "database-affix-0-0";
    assert!(test.cx.debug_bounds("database-section-0").is_some());
    assert!(test.cx.debug_bounds(skill).is_none());
    click(test.cx, "database-section-0");
    click(test.cx, skill);
    assert_eq!(test.open_affixes(), 1);
    click(test.cx, "database-affix-0-1");
    assert_eq!(test.open_affixes(), 2);
    // A short section needs no search.
    let search = test.cx.debug_bounds("database-section-search-0");
    assert!(search.is_none());
}

#[gpui::test]
fn the_synthesis_implicits_show_their_tiers(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_synthesis", cx) else {
        return;
    };
    // Only the lower tier has the number.
    test.search("10% accuracy");
    let implicits = "Synthesis implicits".to_owned();
    assert_eq!(
        test.selected(),
        Some((DatabaseCategory::Modifiers, implicits))
    );
    click(test.cx, "database-affix-0-0");
    assert_eq!(test.open_affixes(), 1);
}
