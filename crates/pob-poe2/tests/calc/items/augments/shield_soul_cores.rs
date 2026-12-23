//! The Shield socketed Soul Core override uses the Targe export key.

use pob_core::build_xml::RawItem;
use serde_json::json;

use super::charms_and_runes::{energy_shield_armor, plain_base, rune_data};
use crate::common::standard_constants;

#[test]
fn shield_override_applies_the_targe_bonus_once_per_soul_core_slot() -> Result<(), String> {
    let mut shield = plain_base("Hardwood Targe", "Shield", &["armour", "targe"]);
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
            slot("body armour", "Hits against you have 50% reduced Critical Damage Bonus")
        ]}),
    ];
    let data = serde_json::from_value(rune_data(&json!([shield, body]), &runes))
        .map_err(|err| err.to_string())?;
    let constants = standard_constants()?;
    for (base, bonus) in [("Hardwood Targe", 50), ("Rusted Cuirass", 100)] {
        let raw = RawItem {
            text: format!(
                "Rarity: NORMAL\n{base}\nSockets: S\nRune: Soul Core of Ticaba\n\
                This item gains bonuses from Socketed Soul Cores as though it was also a Shield"
            ),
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
