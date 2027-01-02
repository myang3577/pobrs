use pob_core::Game;
use serde_json::json;

use super::item_tests::{line, parse_item};
use super::{ListedModKind, ListedRarity};

#[test]
fn reads_legacy_plain_text_mod_lines_for_all_lists() -> Result<(), &'static str> {
    let legacy = json!({
        "rarity": "Rare",
        "name": "Old Relic",
        "typeLine": "Opal Ring",
        "enchantMods": ["Allocates [Beef]"],
        "scourgeMods": ["-10% to Fire Resistance"],
        "implicitMods": ["20% increased Elemental Damage"],
        "fracturedMods": ["+90 to maximum Life"],
        "explicitMods": ["+30 to [Strength|Strength]"],
        "mutatedMods": ["10% increased Attack Speed"],
        "desecratedMods": ["+20 to maximum Life"],
        "craftedMods": ["+15% to Fire and Cold Resistances"]
    });
    let item = parse_item(Game::Poe1, &legacy)?;
    let summary: Vec<(ListedModKind, &str)> = item
        .mods
        .iter()
        .map(|entry| (entry.kind, entry.text.as_str()))
        .collect();
    assert_eq!(
        summary,
        vec![
            (ListedModKind::Enchant, "Allocates Beef"),
            (ListedModKind::Scourge, "-10% to Fire Resistance"),
            (ListedModKind::Implicit, "20% increased Elemental Damage"),
            (ListedModKind::Fractured, "+90 to maximum Life"),
            (ListedModKind::Explicit, "+30 to Strength"),
            (ListedModKind::Mutated, "10% increased Attack Speed"),
            (ListedModKind::Desecrated, "+20 to maximum Life"),
            (ListedModKind::Crafted, "+15% to Fire and Cold Resistances"),
        ]
    );
    assert!(
        item.mods
            .iter()
            .all(|entry| entry.tier.is_none() && entry.range.is_none() && entry.stat.is_none())
    );
    Ok(())
}

#[test]
fn reads_gem_currency_and_placeholder_properties() -> Result<(), &'static str> {
    let gem = json!({
        "name": "",
        "typeLine": "Grace",
        "frameType": 4,
        "ilvl": 0,
        "properties": [
            { "name": "Aura, Spell, AoE", "values": [], "displayMode": 0 },
            { "name": "Level", "values": [["21 (Max)", 0]], "displayMode": 0 },
            { "name": "[Quality]", "values": [["+23%", 1]], "displayMode": 0 },
            { "name": "Stored Experience: {0}", "values": [["1,500", 0]], "displayMode": 3 }
        ],
        "additionalProperties": [
            { "name": "Experience", "values": [["1/1", 0]], "displayMode": 2 }
        ],
        "explicitMods": ["You and nearby allies gain 2575 additional Evasion Rating"]
    });
    let item = parse_item(Game::Poe1, &gem)?;
    assert_eq!(item.rarity, ListedRarity::Gem);
    assert_eq!(item.name, None);
    assert_eq!(item.base, "Grace");
    assert_eq!(item.item_level, None);
    assert_eq!(
        item.properties,
        vec![
            line("Aura, Spell, AoE", "", false),
            line("Level", "21 (Max)", false),
            line("Quality", "+23%", true),
            line("Stored Experience: 1,500", "", false),
            line("Experience", "1/1", false),
        ]
    );

    let flask = json!({
        "typeLine": "Ultimate Life Flask",
        "frameType": 1,
        "properties": [{
            "name": "Recovers {0} [Life] over {1} Seconds",
            "values": [["1200", 1], ["3.00", 0]],
            "displayMode": 3
        }]
    });
    let flask = parse_item(Game::Poe2, &flask)?;
    assert_eq!(flask.rarity, ListedRarity::Magic);
    assert_eq!(
        flask.properties,
        vec![line("Recovers 1200 Life over 3.00 Seconds", "", true)]
    );

    assert_eq!(
        parse_item(
            Game::Poe2,
            &json!({ "typeLine": "Divine Orb", "frameType": 5 })
        )?
        .rarity,
        ListedRarity::Currency
    );
    assert_eq!(
        parse_item(
            Game::Poe1,
            &json!({ "name": "Mageblood", "typeLine": "Heavy Belt", "frameType": 9 })
        )?
        .rarity,
        ListedRarity::Unique
    );
    assert_eq!(
        parse_item(
            Game::Poe1,
            &json!({ "typeLine": "House of Mirrors", "frameType": 6 })
        )?
        .rarity,
        ListedRarity::Other
    );
    Ok(())
}

#[test]
fn reads_states_influences_and_tolerates_unknown_shapes() -> Result<(), &'static str> {
    let poe1 = json!({
        "typeLine": "Astral Plate",
        "identified": false,
        "corrupted": true,
        "duplicated": true,
        "split": true,
        "fractured": true,
        "synthesised": true,
        "influences": { "shaper": true, "elder": true },
        "searing": true,
        "tangled": true
    });
    assert_eq!(
        parse_item(Game::Poe1, &poe1)?.states,
        vec![
            "Unidentified",
            "Corrupted",
            "Mirrored",
            "Split",
            "Fractured Item",
            "Synthesised Item",
            "Shaper Item",
            "Elder Item",
            "Searing Exarch Item",
            "Eater of Worlds Item",
        ]
    );

    let poe2 = json!({
        "typeLine": "Obliterator Bow",
        "corrupted": true,
        "doubleCorrupted": true,
        "mirrored": true,
        "sanctified": true
    });
    assert_eq!(
        parse_item(Game::Poe2, &poe2)?.states,
        vec!["Twice Corrupted", "Mirrored", "Sanctified"]
    );

    // Unknown or mismatched JSON shapes must never drop the listing.
    let malformed = json!({
        "frameType": "unexpected",
        "ilvl": "not a number",
        "properties": [42, { "name": "Armour", "values": ["bad"] }],
        "requirements": "not a list",
        "sockets": "none",
        "explicitMods": [null, 123, { "flags": "bad", "mods": "bad" }],
        "extended": { "dps": "high" }
    });
    let item = parse_item(Game::Poe1, &malformed)?;
    assert_eq!(item.rarity, ListedRarity::Normal);
    assert_eq!(item.damage, None);
    assert_eq!(item.mods, Vec::new());
    Ok(())
}
