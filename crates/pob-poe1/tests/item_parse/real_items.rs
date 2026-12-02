//! Real items from a `pobb.in` build and the `pob-core` smoke fixture.

use pob_core::build_xml::BuildDocument;
use pob_poe1::item::{ItemInfluence, ItemRarity, ParseOptions, ParsedItem, SocketColor};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ITEMS_XML: &str = include_str!("../fixtures/pobbin_items.xml");
const SMOKE_XML: &str = include_str!("../../../pob-core/tests/fixtures/poe1_smoke.xml");

fn parse_all(xml: &str) -> Result<Vec<ParsedItem>, Box<dyn std::error::Error>> {
    let doc = BuildDocument::parse(xml)?;
    Ok(doc
        .items
        .iter()
        .map(|raw| ParsedItem::from_raw_item(raw, &ParseOptions::default()))
        .collect())
}

#[test]
fn parses_all_38_real_items() -> TestResult {
    let items = parse_all(ITEMS_XML)?;
    assert_eq!(items.len(), 38);
    for (i, item) in items.iter().enumerate() {
        let id = i + 1;
        assert!(item.unique_id.is_some(), "item {id} unique id");
        assert!(item.item_level.is_some(), "item {id} item level");
        assert!(item.base_name.is_some(), "item {id} base");
        assert!(!item.name.is_empty() && item.name != "?", "item {id} name");
        assert_eq!(
            item.rarity.name_is_base(),
            item.title.is_none(),
            "item {id}"
        );
        let mod_count = item.implicit_mods.len() + item.enchants.len() + item.explicit_mods.len();
        assert!(mod_count > 0, "item {id} has mods");
        // Property lines must not leak into the mod lists.
        let leaked = item
            .implicit_mods
            .iter()
            .chain(&item.enchants)
            .chain(&item.explicit_mods)
            .any(|line| line.text.starts_with("Unique ID") || line.text.starts_with("Item Level"));
        assert!(!leaked, "item {id} leaked a property line");
    }
    Ok(())
}

#[test]
fn real_rare_helmet_fields() -> TestResult {
    let items = parse_all(ITEMS_XML)?;
    let item = &items[0];
    assert_eq!(item.rarity, ItemRarity::Rare);
    assert_eq!(item.title.as_deref(), Some("Ghoul Horn"));
    assert_eq!(item.base_name.as_deref(), Some("Lich's Circlet"));
    assert_eq!(item.name, "Ghoul Horn, Lich's Circlet");
    assert_eq!(item.energy_shield_base, Some(382));
    assert_eq!(item.energy_shield_base_percentile, Some(1.0));
    assert_eq!(item.item_level, Some(86));
    assert_eq!(item.quality, Some(20));
    assert_eq!(item.level_req, Some(84));
    assert_eq!(
        item.influences,
        [ItemInfluence::Hunter, ItemInfluence::Crusader]
    );
    assert_eq!(item.sockets.len(), 1);
    assert_eq!(
        item.sockets[0].sockets,
        [
            SocketColor::W,
            SocketColor::A,
            SocketColor::W,
            SocketColor::R
        ]
    );
    assert_eq!(item.implicit_mods.len(), 0);
    assert_eq!(item.explicit_mods.len(), 7);
    assert_eq!(item.explicit_mods[0].text, "+60 to Intelligence");
    let last = &item.explicit_mods[6];
    assert!(last.tags.crafted);
    assert_eq!(last.text, "+13 to all Attributes");
    assert_eq!(item.mod_ranges.len(), 7);
    Ok(())
}

#[test]
fn real_unique_boots_fields() -> TestResult {
    let items = parse_all(ITEMS_XML)?;
    let item = &items[1];
    assert_eq!(item.rarity, ItemRarity::Unique);
    assert_eq!(item.title.as_deref(), Some("March of the Legion"));
    assert_eq!(item.base_name.as_deref(), Some("Legion Boots"));
    assert_eq!(item.armour_base, Some(543));
    assert_eq!(item.armour_base_percentile, Some(0.1267));
    assert_eq!(item.energy_shield_base, Some(113));
    assert_eq!(item.quality, Some(29));
    assert_eq!(item.sockets[0].sockets.len(), 4);
    Ok(())
}

#[test]
fn real_items_cover_flags_and_sections() -> TestResult {
    let items = parse_all(ITEMS_XML)?;
    let fractured = items
        .iter()
        .flat_map(|i| &i.explicit_mods)
        .filter(|l| l.tags.fractured)
        .count();
    assert!(fractured >= 4, "fractured lines: {fractured}");
    assert!(items.iter().any(|i| i.corrupted));
    assert!(items.iter().any(|i| !i.implicit_mods.is_empty()));
    assert!(
        items
            .iter()
            .flat_map(|i| &i.explicit_mods)
            .any(|l| l.tags.mutated)
    );
    // the implicit count line counts the leading crafted lines (enchants) and implicit together.
    let weapon = items
        .iter()
        .find(|i| i.name.contains("Eternal Sword"))
        .map(|i| (i.enchants.len(), i.implicit_mods.len()));
    assert_eq!(weapon, Some((2, 2)));
    Ok(())
}

#[test]
fn parses_smoke_fixture_items() -> TestResult {
    let items = parse_all(SMOKE_XML)?;
    assert_ne!(items.len(), 0);
    for item in &items {
        assert_ne!(item.name.len(), 0);
    }
    Ok(())
}
