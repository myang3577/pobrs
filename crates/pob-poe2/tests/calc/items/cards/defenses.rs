//! Item-card defenses: the level bonus and the order of the scaling factors.

use pob_core::build_xml::RawItem;
use pob_poe2::calc::item_card;
use serde_json::json;

use crate::common::standard_constants;
use crate::items::augments::charms_and_runes::{energy_shield_armor, plain_base, rune_data};

#[test]
fn hand_wraps_round_down_the_level_bonus_before_quality() -> Result<(), String> {
    let gloves = |name| {
        let mut base = plain_base(name, "Gloves", &["armour", "gloves"]);
        base["armour"] = energy_shield_armor();
        base["armour"]["energy_shield_min"] = json!(0);
        base["armour"]["energy_shield_max"] = json!(0);
        base
    };
    let bases = json!([
        gloves("Fists of Stone"),
        gloves("Runeforged Fists of Stone")
    ]);
    let data = serde_json::from_value(rune_data(&bases, &[])).map_err(|err| err.to_string())?;
    let constants = standard_constants()?;
    let raw = |text: &str| RawItem {
        text: text.to_owned(),
        ..RawItem::default()
    };
    let stone = raw(
        "Rarity: NORMAL\nFists of Stone\nQuality: 20\nImplicits: 2\n\
        Has +3 to Evasion Rating per 2 player levels\n\
        Has +1 to maximum Energy Shield per 2 player levels",
    );
    let stats = |raw: &RawItem, level| {
        item_card(raw, &data, &constants, level)
            .properties
            .into_iter()
            .map(|stat| (stat.label, stat.value))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let at_17 = stats(&stone, 17);
    assert_eq!(at_17.get("Evasion Rating").map(String::as_str), Some("30"));
    assert_eq!(at_17.get("Energy Shield").map(String::as_str), Some("10"));
    assert_eq!(at_17.get("Runic Ward"), None);
    assert_eq!(
        stats(&stone, 20).get("Evasion Rating").map(String::as_str),
        Some("36")
    );

    let runeforged = raw(
        "Rarity: NORMAL\nRuneforged Fists of Stone\nQuality: 0\nImplicits: 3\n\
        Has +2 to Evasion Rating per 2 player levels\n\
        Has +1 to maximum Energy Shield per 2 player levels\n\
        Has +1 to maximum Runic Ward per 2 player levels",
    );
    let at_17 = stats(&runeforged, 17);
    assert_eq!(at_17.get("Evasion Rating").map(String::as_str), Some("17"));
    assert_eq!(at_17.get("Energy Shield").map(String::as_str), Some("8"));
    assert_eq!(at_17.get("Runic Ward").map(String::as_str), Some("8"));

    let overridden = raw(&format!("{}\nHas no Energy Shield", stone.text));
    assert_eq!(stats(&overridden, 17).get("Energy Shield"), None);
    Ok(())
}

#[test]
fn evasion_multiplies_the_increases_and_the_quality_before_the_base() -> Result<(), String> {
    let mut base = plain_base("Veiled Helmet", "Helmet", &["armour", "helmet"]);
    base["armour"] = energy_shield_armor();
    base["armour"]["armour_min"] = json!(75);
    base["armour"]["evasion_min"] = json!(75);
    base["armour"]["energy_shield_min"] = json!(0);
    let data =
        serde_json::from_value(rune_data(&json!([base]), &[])).map_err(|err| err.to_string())?;
    let constants = standard_constants()?;
    let raw = RawItem {
        text: "Rarity: NORMAL\nVeiled Helmet\nQuality: 20\n125% increased Armour and Evasion"
            .to_owned(),
        ..RawItem::default()
    };
    let stats: std::collections::BTreeMap<_, _> = item_card(&raw, &data, &constants, 1)
        .properties
        .into_iter()
        .map(|stat| (stat.label, stat.value))
        .collect();
    // Evasion is 75 * (2.25 * 1.2) = 202.49999999999997, armor is 75 * 2.25 * 1.2 = 202.5
    // (`Item.lua` `armourData`).
    assert_eq!(stats.get("Evasion Rating").map(String::as_str), Some("202"));
    assert_eq!(stats.get("Armour").map(String::as_str), Some("203"));
    Ok(())
}
