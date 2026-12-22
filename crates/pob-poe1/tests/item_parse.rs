//! Integration tests for the `PoE` 1 item parser. Ported from `TestItemParse_spec.lua` and
//! `TestItemTools_spec.lua`.

mod item_parse {
    mod bases;
    mod magnitudes;
    mod mod_lines;
    mod properties;
    mod real_items;
    mod stages;
    mod tools;
}

#[path = "common/parser.rs"]
mod common_parser;

use pob_core::build_xml::RawItem;
use pob_poe1::item::{ItemBase, ItemBases, ParsedItem};
use pob_poe1::mod_parser::ModParser;

fn parser() -> &'static ModParser {
    common_parser::shipped_parser()
}

fn parse_raw(text: &str) -> ParsedItem {
    ParsedItem::parse(text, parser())
}

fn parse_raw_with(text: &str, options: &ItemBases) -> ParsedItem {
    ParsedItem::parse_with(text, options, parser())
}

fn parse_from_raw_item(raw: &RawItem, options: &ItemBases) -> ParsedItem {
    ParsedItem::from_raw_item(raw, options, parser())
}

/// Builds a rare item text around `body`, like the upstream `raw` helper.
fn raw(body: &str, base: &str) -> String {
    format!("Rarity: Rare\nName\n{base}\n{body}")
}

/// Parses a rare item with the `Plate Vest` base line.
fn parse(body: &str) -> ParsedItem {
    parse_raw(&raw(body, "Plate Vest"))
}

/// Base table with the bases used by the base-dependent tests.
fn sample_bases() -> ItemBases {
    let mut bases = ItemBases::new();
    let base = |name: &str, item_type: &str| ItemBase {
        name: name.to_owned(),
        item_type: item_type.to_owned(),
        has_quality: item_type != "Jewel",
        ..ItemBase::default()
    };
    for name in [
        "Two-Toned Boots (Armour/Energy Shield)",
        "Two-Toned Boots (Armour/Evasion)",
        "Two-Toned Boots (Evasion/Energy Shield)",
    ] {
        bases.insert(base(name, "Boots"));
    }
    bases.insert(ItemBase {
        req_str: 20,
        req_dex: 10,
        req_int: 10,
        req_level: 5,
        socket_limit: Some(6),
        ..base("Plate Vest", "Body Armour")
    });
    for name in ["Iron Gauntlets", "Quartz Wand", "Carved Wand"] {
        bases.insert(base(name, "Other"));
    }
    bases.insert(base("Cobalt Jewel", "Jewel"));
    bases
}
