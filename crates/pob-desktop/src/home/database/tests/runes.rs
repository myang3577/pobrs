//! The legacy runes, and the modifiers that a rune unlocks.

use super::*;

/// Adds a unique item with its legacy rune, the rune that creates it, and a rune that unlocks a
/// prefix and a suffix.
pub(super) fn add_to(data: &mut GameDataBundle) -> Result<(), serde_json::Error> {
    let rune = |id: &str, name: &str, line: &str| {
        json!({"base_id": id, "name": name, "slots": [{"slot": "gloves", "kind": "Rune",
            "lines": [line], "bonded": [], "can_socket_in_unique_items": true,
            "can_socket_in_jewellery": false, "can_socket_in_chakra_slots": false,
            "req_level": 0, "limit": null, "limit_id": null}]})
    };
    let creates = "When socketed into a Unique Kalguuran or Ezomyte item, destroys the item to \
        create a Rune imbued with that item's power";
    for rune in [
        rune("Aldur", "Aldur's Legacy", creates),
        rune("Hunt", "Kolr's Hunt", "Can roll Marksman modifiers"),
        rune("Northpaw", "Legacy of Northpaw", "+5 to Strength"),
    ] {
        data.runes.push(serde_json::from_value(rune)?);
    }
    for (id, affix_type, line) in [
        ("Speed", "prefix", "15% increased Projectile Speed"),
        (
            "Pierce",
            "suffix",
            "+30% Surpassing chance to Pierce a target",
        ),
    ] {
        let affix = json!({"id": id, "affix_type": affix_type, "source": "rune_influenced",
            "affix_name": "", "lines": [line], "level": 45, "group": id, "mod_tags": [],
            "weight_keys": ["marksman", "default"], "weight_vals": [1, 0]});
        data.item_affixes.push(serde_json::from_value(affix)?);
    }
    let gloves = item_base("Suede Bracers", "Gloves", &["gloves", "default"]);
    data.bases.push(serde_json::from_value(gloves)?);
    let northpaw = json!({"name": "Northpaw", "base_name": "Suede Bracers", "item_type": "Gloves",
        "raw": "Rarity: UNIQUE\nNorthpaw\nSuede Bracers\nImplicits: 0\n+5 to Strength",
        "league": null, "source": null, "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0});
    data.uniques.push(serde_json::from_value(northpaw)?);
    Ok(())
}

/// Opens the list of the runes.
fn open_runes<'a>(label: &str, cx: &'a mut TestAppContext) -> Option<PageTest<'a>> {
    let mut test = open_overview(label, cx)?;
    test.switch_game(Game::Poe2);
    click(test.cx, "rail-item-database");
    click(test.cx, "database-all-Runes");
    Some(test)
}

#[gpui::test]
fn aldurs_legacy_opens_a_legacy_rune_which_opens_its_unique(cx: &mut TestAppContext) {
    let Some(mut test) = open_runes("database_legacy_runes", cx) else {
        return;
    };
    let rune = |key: &str| Some((DatabaseCategory::Runes, key.to_owned()));
    let unique = Some((
        DatabaseCategory::Uniques,
        "Northpaw, Suede Bracers".to_owned(),
    ));
    test.search("aldur");
    assert_eq!(test.selected(), rune("Aldur"));
    let listed = "database-listed-0-0";
    click(test.cx, listed);
    assert_eq!(test.selected(), rune("Northpaw"));
    // The second section has the link back to the rune that creates this one.
    click(test.cx, "database-link-0");
    assert_eq!(test.selected(), rune("Aldur"));
    click(test.cx, listed);
    click(test.cx, "database-section-1");
    click(test.cx, "database-link-0");
    assert_eq!(test.selected(), unique);
    click(test.cx, listed);
    assert_eq!(test.selected(), rune("Northpaw"));
}

#[gpui::test]
fn a_rune_shows_the_prefixes_that_it_unlocks_beside_the_suffixes(cx: &mut TestAppContext) {
    let Some(mut test) = open_runes("database_rune_modifiers", cx) else {
        return;
    };
    test.cx.simulate_resize(size(px(1440.), px(900.)));
    test.search("projectile speed");
    let hunt = Some((DatabaseCategory::Runes, "Hunt".to_owned()));
    assert_eq!(test.selected(), hunt);
    assert!(affix_titles(test.cx).is_some_and(|(prefixes, suffixes)| {
        prefixes.top() == suffixes.top() && prefixes.right() < suffixes.left()
    }));
    // The PoE 2 data has no weights, so there are no odds to look for.
    assert!(test.cx.debug_bounds("database-want-0-0").is_none());
}
