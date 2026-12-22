//! Bonded lines of an item without socketed augments.

use pob_core::build_xml::{BuildDocument, ModRange, RawItem};
use pob_poe2::calc::build_planner_item_text;
use serde_json::json;

use super::bonded_tree;
use super::charms_and_runes::{energy_shield_armor, plain_base, rune_data};
use crate::common::{builders::num, standard_constants};
use crate::{calculate_build, item_card, parse_item};

#[test]
fn an_item_without_augments_has_no_bonded_lines_with_saved_rolls() -> Result<(), String> {
    let bases = json!([plain_base("Fine Belt", "Belt", &["belt"])]);
    let data = serde_json::from_value(rune_data(&bases, &[])).map_err(|err| err.to_string())?;
    // Upstream skips a `Bonded:` rune line when it parses the item, and only the rebuild of the
    // lines of socketed augments adds it again (`Item.lua:1193-1197`).
    let raw = RawItem {
        text: "Rarity: RARE\nTest Belt\nFine Belt\nImplicits: 3\n\
            {enchant}{rune}53% increased Energy Shield Recharge Rate\n\
            {enchant}{rune}Bonded: Gain additional Stun Threshold equal to 89% of maximum Energy Shield\n\
            Has 2 Charm Slots\n\
            +(10-20) to maximum Life"
            .to_owned(),
        mod_ranges: vec![ModRange { id: 3, range: 0.5 }],
        ..RawItem::default()
    };
    let text = build_planner_item_text(&raw, &data, crate::shipped_parser());
    assert!(
        text.contains("53% increased Energy Shield Recharge Rate"),
        "{text}"
    );
    assert!(!text.contains("Bonded"), "{text}");
    Ok(())
}

#[test]
fn an_item_without_sockets_drops_its_bonded_rune_lines() -> Result<(), String> {
    let rune = json!({
        "name": "Lesser Body Rune",
        "slots": [{
            "slot": "armour", "kind": "Rune", "lines": [], "bonded": ["+20 to maximum Life"],
            "can_socket_in_unique_items": true, "can_socket_in_jewellery": false,
            "can_socket_in_chakra_slots": false, "req_level": 1
        }]
    });
    let mut base = plain_base("Rusted Cuirass", "Body Armour", &["armour"]);
    base["armour"] = energy_shield_armor();
    let data = serde_json::from_value(rune_data(&json!([base]), &[rune]))
        .map_err(|err| err.to_string())?;
    let tree = bonded_tree()?;
    let constants = standard_constants()?;
    let life = |item: &str| {
        let xml = format!(
            r#"<PathOfBuilding2><Build level="1" className="Sorceress"/>
          <Tree activeSpec="1"><Spec classId="7" nodes="2"/></Tree>
          <Items activeItemSet="1"><Item id="1">{item}</Item>
          <ItemSet id="1"><Slot name="Body Armour" itemId="1"/></ItemSet></Items></PathOfBuilding2>"#
        );
        let doc = BuildDocument::parse(&xml).map_err(|err| err.to_string())?;
        let out = calculate_build(&doc, &tree, &data, &constants)
            .map_err(|err| err.to_string())?
            .output;
        num(&out, "Life")
    };
    let plain = "Rarity: NORMAL\nRusted Cuirass";
    let socketed = format!("{plain}\nSockets: S\nRune: Lesser Body Rune");
    // Upstream drops a `Bonded:` rune line at parse and adds it back only from the augment of a
    // socket (`Item.lua:1193-1197`, `Item.lua:2387-2428`).
    let unsocketed = format!("{plain}\n{{rune}}Bonded: +20 to maximum Life");
    assert_eq!(life(&socketed)?, life(plain)? + 20.0);
    assert_eq!(life(&unsocketed)?, life(plain)?);

    assert_eq!(parse_item(&unsocketed).bonded_lines, []);
    let raw = RawItem {
        text: unsocketed,
        ..RawItem::default()
    };
    let card = item_card(&raw, &data, &constants, 1);
    assert!(
        card.lines.iter().all(|line| !line.text.contains("Bonded")),
        "{:?}",
        card.lines
    );
    Ok(())
}
