use serde_json::json;

use super::*;

fn entry(item: &Value) -> Value {
    json!({
        "id": "abc",
        "listing": {
            "indexed": "2026-12-08T22:31:05Z",
            "price": { "amount": 2, "currency": "divine", "type": "~price" },
            "whisper": "@seller Hi, I would like to buy your item",
            "account": { "name": "seller" },
        },
        "item": item,
    })
}

#[test]
fn writes_poe1_item_text_with_properties_mods_and_influences() -> Result<(), &'static str> {
    let item = json!({
        "rarity": "Rare",
        "name": "Doom Shell",
        "typeLine": "Astral Plate",
        "ilvl": 84,
        "properties": [
            { "name": "[Quality]", "values": [["+20%", 1]] },
            { "name": "Armour", "values": [["1200", 1]] },
            { "name": "Body Armours", "values": [] },
        ],
        "sockets": [{ "sColour": "R" }, { "sColour": "G" }],
        "enchantMods": [{ "description": "+1 to Level of Socketed Gems", "flags": {} }],
        "implicitMods": ["+10% to all Elemental Resistances"],
        "explicitMods": [
            { "description": "+90 to maximum [Life]", "flags": { "fractured": true, "crafted": false } },
        ],
        "influences": { "shaper": true, "warlord": true },
        "searing": true,
        "duplicated": true,
        "corrupted": true,
        "pseudoMods": [{ "description": "Sum: 178.5", "domain": "pseudo" }],
    });
    let listing = parse_listing(Game::Poe1, &entry(&item)).ok_or("no listing")?;
    assert_eq!(
        listing.item_text,
        "Rarity: Rare\nDoom Shell\nAstral Plate\nQuality: +20%\nArmour: 1200\nBody Armours\n\
         Item Level: 84\nSockets: R-G\nImplicits: 2\n{enchant}+1 to Level of Socketed Gems\n\
         +10% to all Elemental Resistances\n{fractured}+90 to maximum Life\nShaper Item\n\
         Warlord Item\nSearing Exarch Item\nMirrored\nCorrupted"
    );
    assert_eq!(listing.id, "abc");
    assert_eq!(listing.seller, "seller");
    assert!((listing.weight - 178.5).abs() < f64::EPSILON);
    let price = listing.price.ok_or("no price")?;
    assert_eq!((price.amount, price.currency.as_str()), (2.0, "divine"));
    assert_eq!(listing.listed_at.as_deref(), Some("2026-12-08T22:31:05Z"));
    Ok(())
}

#[test]
fn writes_poe2_item_text_with_the_properties_the_parser_reads() -> Result<(), &'static str> {
    let item = json!({
        "rarity": "Magic",
        "name": "",
        "typeLine": "Glowing Expert Hooded Mask of the Fox",
        "ilvl": 80,
        "properties": [
            { "name": "[Quality]", "values": [["+20%", 1]] },
            { "name": "[Evasion|Evasion Rating]", "values": [["300", 1]] },
            { "name": "[EnergyShield|Energy Shield]", "values": [["90", 1]] },
        ],
        "requirements": [{ "name": "Level", "values": [["65", 0]] }],
        "sockets": [{ "type": "rune" }, { "type": "rune" }],
        "runeMods": [{ "description": "+10% to Fire Resistance", "flags": {} }],
        "explicitMods": [{ "description": "+20 to Dexterity", "flags": {} }],
        "doubleCorrupted": true,
        "corrupted": true,
    });
    let listing = parse_listing(Game::Poe2, &entry(&item)).ok_or("no listing")?;
    assert_eq!(
        listing.item_text,
        "Rarity: Magic\nGlowing Expert Hooded Mask of the Fox\nEvasion: 300\nEnergy Shield: 90\n\
         Item Level: 80\nQuality: 20\nSockets: S S\nLevelReq: 65\nImplicits: 1\n\
         {enchant}{rune}+10% to Fire Resistance\n+20 to Dexterity\nTwice Corrupted"
    );
    Ok(())
}

#[test]
fn reads_weighted_sums_from_current_and_legacy_pseudo_mods() {
    let weight_of = |pseudo: Value| {
        let item = json!({ "rarity": "Rare", "name": "A", "typeLine": "B", "pseudoMods": pseudo });
        parse_listing(Game::Poe1, &entry(&item)).map(|listing| listing.weight)
    };
    let current =
        json!([{ "description": "Sum: 178", "domain": "pseudo", "hash": "stat.statgroup.0" }]);
    assert_eq!(weight_of(current), Some(178.0));
    assert_eq!(weight_of(json!(["Sum: 42"])), Some(42.0));
    assert_eq!(weight_of(json!([])), Some(0.0));
}

#[test]
fn reads_the_numbers_of_an_item() {
    let gem = json!({
        "frameType": 4,
        "ilvl": 0,
        "properties": [
            { "name": "Aura, Spell", "values": [] },
            { "name": "Level", "values": [["21 (Max)", 0]] },
            { "name": "[Quality]", "values": [["+23%", 1]] },
        ],
    });
    let expected = ListingNumbers {
        gem_level: Some(21),
        quality: Some(23),
        ..ListingNumbers::default()
    };
    assert_eq!(numbers(&gem), expected);
    let stack = json!({ "frameType": 5, "ilvl": 83, "stackSize": 12 });
    let expected = ListingNumbers {
        item_level: Some(83),
        stack_size: Some(12),
        ..ListingNumbers::default()
    };
    assert_eq!(numbers(&stack), expected);
}
