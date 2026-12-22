use pob_core::Game;

use super::ItemArtRarity;
use super::art::{flanking_badges, item_header_art_keys, item_type_icon, poe2_item_type_icon};

const POE2_ICONS: &[&str] = &[
    "runicitemsheaderrareleft",
    "runicitemsheaderraremiddle",
    "runicitemsheaderrareright",
    "veileditemsymbol",
    "vaalitemicon",
    "fractureditemsymbol",
];

fn any_icon(_: &str) -> bool {
    true
}

fn poe2_icon(key: &str) -> bool {
    POE2_ICONS.contains(&key)
}

fn markers(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn owned(left: &str, right: &str) -> (Option<String>, Option<String>) {
    (Some(left.to_owned()), Some(right.to_owned()))
}

#[test]
fn maps_item_header_keys_and_heights() {
    let rare = item_header_art_keys(Game::Poe1, ItemArtRarity::Rare, false, any_icon);
    assert_eq!(
        (rare.left.as_str(), rare.height),
        ("itemsheaderrareleft", 54.0)
    );
    assert_eq!(rare.separator, "itemsseparatorrare");
    let magic = item_header_art_keys(Game::Poe1, ItemArtRarity::Magic, false, any_icon);
    assert!((magic.height - 38.0).abs() < f32::EPSILON);
    let normal = item_header_art_keys(Game::Poe1, ItemArtRarity::Normal, false, any_icon);
    assert_eq!(normal.middle, "itemsheaderwhitemiddle");
    let runic = item_header_art_keys(Game::Poe2, ItemArtRarity::Rare, true, poe2_icon);
    assert_eq!(
        (runic.left.as_str(), runic.height),
        ("runicitemsheaderrareleft", 58.0)
    );
    let no_runic_art = item_header_art_keys(Game::Poe2, ItemArtRarity::Unique, true, poe2_icon);
    assert_eq!(no_runic_art.right, "itemsheaderuniqueright");
}

#[test]
fn orders_poe1_badges_by_upstream_priority() {
    assert_eq!(
        flanking_badges(
            Game::Poe1,
            &markers(&["Fractured", "Searing Exarch", "Eater of Worlds"]),
            any_icon
        ),
        owned("exarchicon", "eatericon")
    );
    assert_eq!(
        flanking_badges(
            Game::Poe1,
            &markers(&["Synthesised", "Elder", "Shaper", "Fractured"]),
            any_icon
        ),
        owned("fracturedicon", "shapericon")
    );
    assert_eq!(
        flanking_badges(Game::Poe1, &markers(&["Synthesised"]), any_icon),
        owned("synthesisicon", "synthesisicon")
    );
    assert_eq!(
        flanking_badges(Game::Poe1, &markers(&["Shaper"]), |_| false),
        (None, None)
    );
}

#[test]
fn shows_only_desecrated_and_mutated_badges_in_poe2() {
    assert_eq!(
        flanking_badges(Game::Poe2, &markers(&["Fractured", "Corrupted"]), poe2_icon),
        (None, None)
    );
    assert_eq!(
        flanking_badges(Game::Poe2, &markers(&["Mutated", "Desecrated"]), poe2_icon),
        owned("veileditemsymbol", "vaalitemicon")
    );
}

#[test]
fn maps_item_types_to_poe1_icons() {
    assert_eq!(item_type_icon("Amulet", false), Some("icon_amulet"));
    assert_eq!(item_type_icon("Tincture", false), Some("icon_flask"));
    assert_eq!(
        item_type_icon("One Handed Sword", true),
        Some("icon_weapon")
    );
    assert_eq!(item_type_icon("Bow", true), Some("icon_bow"));
    assert_eq!(item_type_icon("Graft", false), None);
}

#[test]
fn maps_poe2_item_types_to_exported_icons() {
    for (item_type, weapon, icon) in [
        ("Focus", false, "icon_shield"),
        ("Ring", false, "icon_ring"),
        ("Charm", false, "icon_flask"),
        ("Trap", true, "icon_weapon"),
        ("Bow", true, "icon_bow"),
        ("Quiver", false, "icon_quiver"),
        ("Jewel", false, "icon_jewel"),
        ("Sceptre", false, "icon_weapon"),
        ("Wand", true, "icon_weapon"),
    ] {
        assert_eq!(poe2_item_type_icon(item_type, weapon), Some(icon));
    }
}
