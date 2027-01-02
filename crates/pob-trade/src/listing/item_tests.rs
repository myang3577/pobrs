use pob_core::Game;
use serde_json::{Value, json};

use super::{
    ListedDamage, ListedItem, ListedLine, ListedMod, ListedModKind, ListedRarity, parse_listing,
};

pub(super) fn parse_item(game: Game, item: &Value) -> Result<ListedItem, &'static str> {
    let entry = json!({ "id": "listing", "item": item });
    parse_listing(game, &entry)
        .map(|listing| listing.item)
        .ok_or("listing dropped")
}

pub(super) fn line(label: &str, value: &str, is_augmented: bool) -> ListedLine {
    ListedLine {
        label: label.to_owned(),
        value: value.to_owned(),
        is_augmented,
    }
}

fn listed_mod(
    kind: ListedModKind,
    text: &str,
    tier: Option<&str>,
    range: Option<&str>,
    stat: Option<&str>,
) -> ListedMod {
    ListedMod {
        kind,
        text: text.to_owned(),
        tier: tier.map(str::to_owned),
        range: range.map(str::to_owned),
        stat: stat.map(str::to_owned),
    }
}

#[test]
fn reads_poe1_rare_ring_with_tiers_ranges_and_states() -> Result<(), &'static str> {
    let ring = json!({
        "name": "Sol Grip",
        "typeLine": "Two-Stone Ring",
        "rarity": "Rare",
        "ilvl": 85,
        "identified": true,
        "corrupted": true,
        "frameType": 2,
        "requirements": [{ "name": "Level", "values": [["60", 0]], "displayMode": 0 }],
        "implicitMods": [{
            "description": "+15% to Fire and Lightning Resistances",
            "domain": "implicit",
            "hash": "stat.implicit.stat_3441501978",
            "mods": [{ "magnitudes": [{ "min": "12", "max": "16" }] }]
        }],
        "explicitMods": [
            {
                "description": "+93 to maximum Life",
                "domain": "explicit",
                "hash": "stat.explicit.stat_3299347043",
                "mods": [{ "name": "Rotund", "tier": "P2", "magnitudes": [{ "min": "85", "max": "99" }] }]
            },
            {
                "description": "Adds 1 to 14 Lightning Damage to Attacks",
                "domain": "explicit",
                "hash": "stat.explicit.stat_1754445556",
                "mods": [{
                    "name": "Buzzing",
                    "tier": "P8",
                    "magnitudes": [{ "min": "1", "max": "1" }, { "min": "14", "max": "15" }]
                }]
            }
        ]
    });
    let item = parse_item(Game::Poe1, &ring)?;
    assert_eq!(item.rarity, ListedRarity::Rare);
    assert_eq!(item.name.as_deref(), Some("Sol Grip"));
    assert_eq!(item.base, "Two-Stone Ring");
    assert_eq!(item.item_level, Some(85));
    assert_eq!(item.damage, None);
    assert_eq!(item.sockets, None);
    assert_eq!(item.requirements, vec![line("Level", "60", false)]);
    assert_eq!(
        item.mods,
        vec![
            listed_mod(
                ListedModKind::Implicit,
                "+15% to Fire and Lightning Resistances",
                None,
                Some("12\u{2013}16"),
                Some("implicit.stat_3441501978"),
            ),
            listed_mod(
                ListedModKind::Explicit,
                "+93 to maximum Life",
                Some("P2"),
                Some("85\u{2013}99"),
                Some("explicit.stat_3299347043"),
            ),
            listed_mod(
                ListedModKind::Explicit,
                "Adds 1 to 14 Lightning Damage to Attacks",
                Some("P8"),
                Some("1, 14\u{2013}15"),
                Some("explicit.stat_1754445556"),
            ),
        ]
    );
    assert_eq!(item.states, vec!["Corrupted"]);
    Ok(())
}

#[test]
fn reads_poe1_weapon_with_dps_sockets_and_two_mods_on_one_line() -> Result<(), &'static str> {
    let bow = json!({
        "name": "Vengeance Song",
        "typeLine": "Harbinger Bow",
        "rarity": "Rare",
        "ilvl": 85,
        "identified": true,
        "frameType": 2,
        "sockets": [
            { "group": 0, "sColour": "G" },
            { "group": 0, "sColour": "G" },
            { "group": 0, "sColour": "W" },
            { "group": 0, "sColour": "W" },
            { "group": 1, "sColour": "W" }
        ],
        "properties": [
            { "name": "Bow", "values": [], "displayMode": 0 },
            { "name": "Physical Damage", "values": [["141-375", 1]], "displayMode": 0 },
            { "name": "Elemental Damage", "values": [["35-554", 6]], "displayMode": 0 },
            { "name": "Attacks per Second", "values": [["1.20", 0]], "displayMode": 0 }
        ],
        "requirements": [
            { "name": "Level", "values": [["68", 0]], "displayMode": 0 },
            { "name": "Dex", "values": [["212", 0]], "displayMode": 1 }
        ],
        "explicitMods": [
            {
                "description": "137% increased Physical Damage",
                "domain": "explicit",
                "hash": "stat.explicit.stat_1509134228",
                "mods": [
                    { "name": "Mercenary's", "tier": "P5", "magnitudes": [{ "min": "35", "max": "44" }] },
                    { "name": "Vicious", "tier": "P5", "magnitudes": [{ "min": "85", "max": "109" }] }
                ]
            },
            {
                "description": "Adds 35 to 554 Lightning Damage",
                "domain": "explicit",
                "hash": "stat.explicit.stat_3336890334",
                "mods": [{
                    "name": "Vapourising",
                    "tier": "P1",
                    "magnitudes": [{ "min": "28", "max": "38" }, { "min": "549", "max": "638" }]
                }]
            },
            {
                "description": "+2 to Level of Socketed Bow Gems",
                "domain": "explicit",
                "hash": "stat.explicit.stat_2027269580",
                "mods": [{ "name": "Sharpshooter's", "tier": "P1", "magnitudes": [{ "min": "2", "max": "2" }] }]
            }
        ],
        "extended": { "dps": 665.4, "pdps": 312, "edps": 353.4 }
    });
    let item = parse_item(Game::Poe1, &bow)?;
    assert_eq!(item.sockets.as_deref(), Some("G-G-W-W W"));
    assert_eq!(
        item.damage,
        Some(ListedDamage {
            total: 665.4,
            physical: 312.0,
            elemental: 353.4,
        })
    );
    assert_eq!(
        item.properties,
        vec![
            line("Bow", "", false),
            line("Physical Damage", "141-375", true),
            line("Elemental Damage", "35-554", true),
            line("Attacks per Second", "1.20", false),
        ]
    );
    assert_eq!(item.mods[0].tier.as_deref(), Some("P5 + P5"));
    assert_eq!(item.mods[0].range, None);
    assert_eq!(
        item.mods[1].range.as_deref(),
        Some("28\u{2013}38, 549\u{2013}638")
    );
    assert_eq!(item.mods[2].tier.as_deref(), Some("P1"));
    assert_eq!(item.mods[2].range, None);
    Ok(())
}

#[test]
fn reads_poe2_weapon_properties_sockets_and_dps() -> Result<(), &'static str> {
    let bow = json!({
        "name": "Corpse Thirst",
        "typeLine": "Obliterator Bow",
        "rarity": "Rare",
        "ilvl": 82,
        "identified": true,
        "fractured": true,
        "frameType": 2,
        "sockets": [{ "group": 0, "type": "rune" }, { "group": 1, "type": "rune" }],
        "properties": [
            { "name": "[Bow]", "values": [], "displayMode": 0 },
            { "name": "[Physical] Damage", "values": [["150-278", 1]], "displayMode": 0 },
            { "name": "Fire Damage", "values": [["22-37", 4]], "displayMode": 0 },
            { "name": "[Critical|Critical Hit] Chance", "values": [["5.00%", 0]], "displayMode": 0 }
        ],
        "requirements": [
            { "name": "Level", "values": [["78", 0]], "displayMode": 0 },
            { "name": "[Dexterity|Dex]", "values": [["163", 0]], "displayMode": 1 }
        ],
        "extended": { "dps": 374.4, "pdps": 334.1, "edps": 40.3 }
    });
    let item = parse_item(Game::Poe2, &bow)?;
    assert_eq!(item.sockets.as_deref(), Some("S S"));
    assert_eq!(
        item.damage,
        Some(ListedDamage {
            total: 374.4,
            physical: 334.1,
            elemental: 40.3,
        })
    );
    assert_eq!(
        item.properties,
        vec![
            line("Bow", "", false),
            line("Physical Damage", "150-278", true),
            line("Fire Damage", "22-37", true),
            line("Critical Hit Chance", "5.00%", false),
        ]
    );
    assert_eq!(
        item.requirements,
        vec![line("Level", "78", false), line("Dex", "163", false)]
    );
    assert_eq!(item.states, vec!["Fractured Item"]);
    Ok(())
}

fn poe2_weapon_mods_json() -> Value {
    json!({
        "typeLine": "Obliterator Bow",
        "frameType": 2,
        "runeMods": [{
            "description": "36% increased [Physical] Damage",
            "domain": "rune",
            "hash": "stat.rune.stat_1509134228"
        }],
        "implicitMods": [{
            "description": "Bow [Rain] Skills fire 50% increased number of [Projectile|Projectiles]",
            "domain": "implicit",
            "hash": "stat.implicit.stat_625824234",
            "mods": [{ "magnitudes": [{ "min": "50", "max": "50" }] }]
        }],
        "explicitMods": [
            {
                "description": "Adds 22 to 37 [Fire|Fire] Damage",
                "flags": { "fractured": true },
                "domain": "fractured",
                "hash": "stat.fractured.stat_709508406",
                "mods": [{
                    "name": "Flaming",
                    "tier": "P6",
                    "magnitudes": [{ "min": "1", "max": "3" }, { "min": "55", "max": "60" }]
                }]
            },
            {
                "description": "206% increased [Physical] Damage",
                "domain": "explicit",
                "hash": "stat.explicit.stat_1509134228",
                "mods": [
                    { "name": "Mercenary's", "tier": "P5", "magnitudes": [{ "min": "35", "max": "44" }] },
                    { "name": "Tyrannical", "tier": "P2", "magnitudes": [{ "min": "155", "max": "169" }] }
                ]
            },
            {
                "description": "12% increased [Attack] Speed",
                "flags": { "desecrated": true },
                "domain": "desecrated",
                "hash": "stat.desecrated.stat_210067635",
                "mods": [{ "name": "of Mastery", "tier": "S3", "magnitudes": [{ "min": "11", "max": "13" }] }]
            },
            {
                "description": "+31% to [Resistances|Cold Resistance]",
                "flags": { "crafted": true },
                "domain": "crafted",
                "hash": "stat.crafted.stat_4220027924",
                "mods": [{ "name": "of the Polar Bear", "tier": "S3", "magnitudes": [{ "min": "31", "max": "35" }] }]
            }
        ]
    })
}

#[test]
fn reads_poe2_weapon_mods_two_tiers_and_desecrated_flag() -> Result<(), &'static str> {
    let item = parse_item(Game::Poe2, &poe2_weapon_mods_json())?;
    assert_eq!(
        item.mods,
        vec![
            listed_mod(
                ListedModKind::Rune,
                "36% increased Physical Damage",
                None,
                None,
                Some("rune.stat_1509134228"),
            ),
            listed_mod(
                ListedModKind::Implicit,
                "Bow Rain Skills fire 50% increased number of Projectiles",
                None,
                None,
                Some("implicit.stat_625824234"),
            ),
            listed_mod(
                ListedModKind::Fractured,
                "Adds 22 to 37 Fire Damage",
                Some("P6"),
                Some("1\u{2013}3, 55\u{2013}60"),
                Some("fractured.stat_709508406"),
            ),
            listed_mod(
                ListedModKind::Explicit,
                "206% increased Physical Damage",
                Some("P5 + P2"),
                None,
                Some("explicit.stat_1509134228"),
            ),
            listed_mod(
                ListedModKind::Desecrated,
                "12% increased Attack Speed",
                Some("S3"),
                Some("11\u{2013}13"),
                Some("desecrated.stat_210067635"),
            ),
            listed_mod(
                ListedModKind::Crafted,
                "+31% to Cold Resistance",
                Some("S3"),
                Some("31\u{2013}35"),
                Some("crafted.stat_4220027924"),
            ),
        ]
    );
    Ok(())
}

#[test]
fn reads_poe2_rare_amulet_with_decimal_range_and_desecrated_life() -> Result<(), &'static str> {
    let amulet = json!({
        "name": "Vengeance Beads",
        "typeLine": "Lapis Amulet",
        "rarity": "Rare",
        "ilvl": 77,
        "identified": true,
        "frameType": 2,
        "properties": [{ "name": "Amulet", "values": [], "displayMode": 0 }],
        "requirements": [{ "name": "Level", "values": [["60", 0]], "displayMode": 0 }],
        "implicitMods": [{
            "description": "+15 to [Intelligence|Intelligence]",
            "domain": "implicit",
            "hash": "stat.implicit.stat_328541901",
            "mods": [{ "magnitudes": [{ "min": "10", "max": "15" }] }]
        }],
        "explicitMods": [
            {
                "description": "12.3 Life Regeneration per second",
                "domain": "explicit",
                "hash": "stat.explicit.stat_3325883026",
                "mods": [{ "name": "of the Troll", "tier": "S5", "magnitudes": [{ "min": "9.1", "max": "13" }] }]
            },
            {
                "description": "+69 to maximum Life",
                "flags": { "desecrated": true },
                "domain": "desecrated",
                "hash": "stat.desecrated.stat_3299347043",
                "mods": [{ "name": "Stout", "tier": "P5", "magnitudes": [{ "min": "60", "max": "79" }] }]
            }
        ]
    });
    let item = parse_item(Game::Poe2, &amulet)?;
    assert_eq!(item.rarity, ListedRarity::Rare);
    assert_eq!(item.name.as_deref(), Some("Vengeance Beads"));
    assert_eq!(item.base, "Lapis Amulet");
    assert_eq!(item.mods[0].text, "+15 to Intelligence");
    assert_eq!(item.mods[1].range.as_deref(), Some("9.1\u{2013}13"));
    assert_eq!(item.mods[2].kind, ListedModKind::Desecrated);
    assert_eq!(
        item.mods[2].stat.as_deref(),
        Some("desecrated.stat_3299347043")
    );
    Ok(())
}
