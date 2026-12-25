//! An item that acts as a Shield gets the augment bonuses of a tower shield.

use pob_core::build_xml::RawItem;
use serde_json::json;

use super::charms_and_runes::{energy_shield_armor, plain_base, rune_data};
use crate::common::standard_constants;

#[test]
fn an_item_that_acts_as_a_shield_gets_the_bonus_of_shields_once() -> Result<(), String> {
    let mut shield = plain_base("Hardwood Targe", "Targe", &["armour", "targe", "shield"]);
    shield["sub_type"] = json!("Armour/Evasion");
    shield["armour"] = energy_shield_armor();
    let mut body = plain_base("Rusted Cuirass", "Body Armour", &["armour"]);
    body["armour"] = energy_shield_armor();
    let slot = |kind, line| {
        json!({
            "slot": kind, "kind": "SoulCore", "lines": [line], "bonded": [],
            "can_socket_in_unique_items": true, "can_socket_in_jewellery": false,
            "can_socket_in_chakra_slots": false, "req_level": 1
        })
    };
    let runes = [
        json!({"name": "Soul Core of Ticaba", "base_id": "", "slots": [
            slot("targe", "Hits against you have 50% reduced Critical Damage Bonus"),
            slot("tower shield", "Hits against you have 50% reduced Critical Damage Bonus"),
            slot("body armour", "Hits against you have 50% reduced Critical Damage Bonus")
        ]}),
    ];
    let data = serde_json::from_value(rune_data(&json!([shield, body]), &runes))
        .map_err(|err| err.to_string())?;
    let constants = standard_constants()?;
    let also = "This item gains bonuses from Socketed Soul Cores as though it was also a Shield";
    let only = "This item gains bonuses from Socketed Items as though it was a Shield";
    for (base, line, bonus) in [
        ("Hardwood Targe", also, 50),
        ("Rusted Cuirass", also, 100),
        ("Rusted Cuirass", only, 50),
    ] {
        let raw = RawItem {
            text: format!("Rarity: NORMAL\n{base}\nSockets: S\nRune: Soul Core of Ticaba\n{line}"),
            ..RawItem::default()
        };
        let card = crate::item_card(&raw, &data, &constants, 80);
        let expected = format!("Hits against you have {bonus}% reduced Critical Damage Bonus");
        let count = card
            .lines
            .iter()
            .filter(|line| line.text == expected)
            .count();
        assert_eq!(count, 1, "{base}: {:?}", card.lines);
    }
    Ok(())
}
