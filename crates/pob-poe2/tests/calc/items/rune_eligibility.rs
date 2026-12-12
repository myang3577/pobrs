//! Runes and soul cores that the socket selector offers for an item (`GetValidRunesForItem`).

use pob_data_gen::game_data::GameDataBundle;
use pob_poe2::calc::compatible_runes;
use pob_poe2::item::parse_item;
use serde_json::{Value, json};

use super::charms_and_runes::{
    character_rune_build, energy_shield_armour, eval_character_runes, fire, plain_base, rune_data,
};

fn rune(name: &str, slot: &str, kind: &str, unique: bool, jewellery: bool) -> Value {
    json!({
        "name": name,
        "slots": [{ "bonded": [], "slot": slot, "kind": kind, "lines": [],
                    "can_socket_in_unique_items": unique, "can_socket_in_jewellery": jewellery, "can_socket_in_chakra_slots": true, "req_level": 1 }]
    })
}

fn eligibility_data() -> Result<GameDataBundle, String> {
    let mut robe = plain_base("Silk Robe", "Body Armour", &["armour"]);
    robe["armour"] = energy_shield_armour();
    let bases = json!([
        robe,
        plain_base("Gold Ring", "Ring", &["ring"]),
        plain_base("Heavy Belt", "Belt", &["belt"]),
    ]);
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

#[test]
fn both_kind_restrictions_keep_soul_cores() -> Result<(), String> {
    let data = eligibility_data()?;
    let offered = offered(
        &data,
        "Rarity: Rare\nDoom Shell\nSilk Robe\nSockets: S\n\
         Only Runes can be Socketed in this item\n\
         Only Soul Cores can be Socketed in this item",
    );
    assert_eq!(offered, ["Armour Core"]);
    Ok(())
}

#[test]
fn jewellery_with_a_type_override_still_needs_jewellery_runes() -> Result<(), String> {
    let data = eligibility_data()?;
    // The override makes the belt an armour helmet, but `Iron Rune` and `Unique Rune` do not
    // allow jewellery.
    let offered = offered(
        &data,
        "Rarity: Rare\nDoom Strap\nHeavy Belt\nSockets: S\n\
         This item gains bonuses from Socketed Items as though it was a Helmet",
    );
    assert_eq!(offered, ["Armour Core", "Helmet Core", "Helmet Rune"]);
    Ok(())
}

#[test]
fn later_type_override_replaces_an_earlier_one() -> Result<(), String> {
    let data = eligibility_data()?;
    let offered = offered(
        &data,
        "Rarity: Rare\nDoom Shell\nSilk Robe\nSockets: S\n\
         This item gains bonuses from Socketed Items as though it was a Ring\n\
         This item gains bonuses from Socketed Items as though it was a Helmet",
    );
    assert_eq!(
        offered,
        [
            "Iron Rune",
            "Unique Rune",
            "Armour Core",
            "Helmet Core",
            "Helmet Rune"
        ]
    );
    Ok(())
}

#[test]
fn disabled_restriction_and_type_lines_are_ignored() -> Result<(), String> {
    let data = eligibility_data()?;
    let plain = offered(&data, "Rarity: Rare\nDoom Shell\nSilk Robe\nSockets: S");
    for line in [
        "Only Soul Cores can be Socketed in this item",
        "Only Runes can be Socketed in this item",
        "This item gains bonuses from Socketed Items as though it was a Helmet",
        "This item gains bonuses from Socketed Soul Cores as though it was also a Helmet",
    ] {
        let text = format!("Rarity: Rare\nDoom Shell\nSilk Robe\nSockets: S\n{{disabled}}{line}");
        assert_eq!(offered(&data, &text), plain, "{line}");
    }
    Ok(())
}

#[test]
fn runes_on_the_character_need_the_modifier_and_a_slot_of_their_type() -> Result<(), String> {
    let slot_mods = |slot: &str, line: &str, chakra: bool| {
        json!({ "bonded": ["+100% to Fire Resistance"], "slot": slot, "kind": "Rune",
            "lines": [line], "can_socket_in_unique_items": true, "can_socket_in_jewellery": true,
            "can_socket_in_chakra_slots": chakra, "req_level": 1 })
    };
    let fire_line = "+10% to Fire Resistance";
    let runes = [
        json!({ "name": "Armour Rune", "slots": [slot_mods("weapon", "+50% to Fire Resistance", true),
            slot_mods("armour", fire_line, true)] }),
        json!({ "name": "Boots Rune", "slots": [slot_mods("boots", fire_line, true)] }),
        json!({ "name": "Item Rune", "slots": [slot_mods("armour", fire_line, false)] }),
    ];
    let resist = |slots: &[(&str, &str)], custom: &str| {
        let slots = slots
            .iter()
            .map(|(slot, rune)| format!("<RuneSlot slotName=\"{slot}\" runeName=\"{rune}\"/>"))
            .collect::<Vec<_>>()
            .concat();
        eval_character_runes("Rarity: NORMAL\nWithered Wand", &runes, &slots, custom)
            .and_then(|out| fire(&out))
    };
    let tattoo = "Can tattoo Runes onto your body, gaining";
    let empty = resist(&[], tattoo)?;
    let armour = [
        ("Helmet Rune #1", "Armour Rune"),
        ("Body Armour Rune #2", "Armour Rune"),
    ];
    assert_eq!(resist(&armour, "")?, empty);
    assert_eq!(resist(&armour, tattoo)?, empty + 20.0);
    assert_eq!(
        resist(&[("Boots Rune #1", "Boots Rune")], tattoo)?,
        empty + 10.0
    );
    for (slot, rune) in [
        ("Gloves Rune #1", "Boots Rune"),
        ("Gloves Rune #1", "Item Rune"),
        ("Gloves Rune #1", "None"),
        ("Boots Rune #2", "Boots Rune"),
    ] {
        assert_eq!(resist(&[(slot, rune)], tattoo)?, empty, "{slot} {rune}");
    }
    Ok(())
}

#[test]
fn augment_limit_counts_equipped_and_character_runes_together() -> Result<(), String> {
    let limited = |name, slot| {
        let mut definition = rune(name, slot, "Rune", true, true);
        definition["slots"][0]["limit"] = json!(1);
        definition["slots"][0]["limit_id"] = json!("AncientAugment");
        definition
    };
    let runes = [
        limited("Weapon Rune", "caster"),
        limited("Armour Rune", "armour"),
    ];
    let item = "Rarity: NORMAL\nWithered Wand\nSockets: S\nRune: Weapon Rune";
    let slots = r#"<RuneSlot slotName="Helmet Rune #1" runeName="Armour Rune"/>"#;
    let warning = "You are exceeding augment limit with: Armour Rune, Weapon Rune";
    let hidden = character_rune_build(item, &runes, slots, "")?;
    assert!(!hidden.warnings.iter().any(|line| line == warning));
    let active = character_rune_build(
        item,
        &runes,
        slots,
        "Can tattoo Runes onto your body, gaining",
    )?;
    assert!(active.warnings.iter().any(|line| line == warning));
    Ok(())
}
