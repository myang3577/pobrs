//! Runes and soul cores that the socket selector offers for an item (`GetValidRunesForItem`).

use pob_data_gen::game_data::GameDataBundle;
use pob_poe2::calc::compatible_runes;
use pob_poe2::item::parse_item;
use serde_json::{Value, json};

use super::charms_and_runes::{energy_shield_armour, plain_base, rune_data};

fn rune(name: &str, slot: &str, kind: &str, unique: bool, jewellery: bool) -> Value {
    json!({
        "name": name,
        "slots": [{ "slot": slot, "kind": kind, "lines": [],
                    "can_socket_in_unique_items": unique, "can_socket_in_jewellery": jewellery }]
    })
}

fn eligibility_data() -> Result<GameDataBundle, String> {
    let mut robe = plain_base("Silk Robe", "Body Armour", &["armour"]);
    robe["armour"] = energy_shield_armour();
    let bases = json!([robe, plain_base("Gold Ring", "Ring", &["ring"])]);
    let runes = [
        rune("Iron Rune", "armour", "Rune", false, false),
        rune("Unique Rune", "armour", "Rune", true, false),
        rune("Armour Core", "armour", "SoulCore", true, true),
        rune("Helmet Core", "helmet", "SoulCore", true, true),
        rune("Helmet Rune", "helmet", "Rune", true, true),
        rune("Ring Rune", "ring", "Rune", false, true),
        rune("Plain Ring Rune", "ring", "Rune", true, false),
    ];
    serde_json::from_value(rune_data(&bases, &runes)).map_err(|e| e.to_string())
}

fn offered(data: &GameDataBundle, text: &str) -> Vec<String> {
    compatible_runes(&parse_item(text), data)
        .into_iter()
        .map(|rune| rune.name.clone())
        .collect()
}

#[test]
fn unique_items_take_only_runes_that_allow_them() -> Result<(), String> {
    let data = eligibility_data()?;
    let rare = offered(&data, "Rarity: Rare\nDoom Shell\nSilk Robe\nSockets: S");
    assert_eq!(rare, ["Iron Rune", "Unique Rune", "Armour Core"]);
    let unique = offered(
        &data,
        "Rarity: Unique\nRobe of Tests\nSilk Robe\nSockets: S",
    );
    assert_eq!(unique, ["Unique Rune", "Armour Core"]);
    let relic = offered(&data, "Rarity: Relic\nRobe of Tests\nSilk Robe\nSockets: S");
    assert_eq!(relic, unique);
    Ok(())
}

#[test]
fn jewellery_takes_only_runes_that_allow_it() -> Result<(), String> {
    let data = eligibility_data()?;
    let ring = offered(&data, "Rarity: Rare\nDoom Loop\nGold Ring\nSockets: S");
    assert_eq!(ring, ["Ring Rune"]);
    let unique = offered(
        &data,
        "Rarity: Unique\nLoop of Tests\nGold Ring\nSockets: S",
    );
    assert_eq!(unique, Vec::<String>::new());
    Ok(())
}

#[test]
fn runes_only_and_soul_cores_only_items_restrict_the_kind() -> Result<(), String> {
    let data = eligibility_data()?;
    let runes_only = offered(
        &data,
        "Rarity: Rare\nDoom Shell\nSilk Robe\nSockets: S\nOnly Runes can be Socketed in this item",
    );
    assert_eq!(runes_only, ["Iron Rune", "Unique Rune"]);
    let cores_only = offered(
        &data,
        "Rarity: Rare\nDoom Shell\nSilk Robe\nSockets: S\n\
         Only Soul Cores can be Socketed in this item",
    );
    assert_eq!(cores_only, ["Armour Core"]);
    Ok(())
}

#[test]
fn soul_core_types_of_an_item_add_soul_cores_only() -> Result<(), String> {
    let data = eligibility_data()?;
    let offered = offered(
        &data,
        "Rarity: Unique\nRobe of Tests\nSilk Robe\nSockets: S\n\
         This item gains bonuses from Socketed Soul Cores as though it was also a Helmet",
    );
    assert_eq!(offered, ["Unique Rune", "Armour Core", "Helmet Core"]);
    Ok(())
}
