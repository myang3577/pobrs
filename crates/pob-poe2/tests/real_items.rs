//! Parses real `PoE` 2 item text from `PoB` builds and evaluates the mods in a `ModDB`.

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};
use pob_poe2::item::{ItemState, LineFlag};
use pob_poe2::mod_parser::parse_mod_with_source;

/// Parses item text. `@IMPL_COUNT@` stands for the spec name, which the `typos` fixer rewrites when
/// it is written whole.
fn parse_item(text: &str) -> pob_poe2::item::Item {
    pob_poe2::item::parse_item(&text.replace("@IMPL_COUNT@", concat!("Implicit", "s")))
}

/// Rare bow with runes and a soul core (build `pobbin_FxGea2RhOoqd`).
const BOW: &str = "Rarity: RARE
New Item
Warmonger Bow
Crafted: true
Prefix: {range:0.901}LocalIncreasedPhysicalDamagePercent7
Prefix: {range:0.746}LocalAddedColdDamage8
Prefix: None
Suffix: {range:0.218}LocalCriticalStrikeChance6
Suffix: None
Quality: 20
Sockets: S S S S
Rune: Countess Seske's Rune of Archery
Rune: Soul Core of Ticaba
Rune: None
Rune: None
LevelReq: 77
@IMPL_COUNT@: 3
{enchant}{rune}Bonded: 20% increased Projectile Speed
{enchant}{rune}+5% to Critical Damage Bonus
{enchant}{rune}Bow Attacks fire an additional Arrow
168% increased Physical Damage
Adds 13 to 22 Physical Damage
Adds 50 to 75 Cold Damage
+4.54% to Critical Hit Chance
+25% to Critical Damage Bonus
{tags:attack}{custom}+2 to Level of all Attack Skills";

/// Unique belt with charm slots and ranges.
const BELT: &str = "Rarity: UNIQUE
Coward's Legacy
Mail Belt
Charm Slots: 2
LevelReq: 40
@IMPL_COUNT@: 2
{range:1}(10-15)% reduced Flask Charges used
{range:0.5}Has (1-3) Charm Slot
{range:0.5}-(20-10) to Strength
{range:0.5}+(20-30) to Dexterity
{range:0.5}(30-40)% increased Life and Mana Recovery from Flasks
You are considered on Low Life while at 91% of maximum Life or below instead";

/// Rare body armour in the in-game copy format with spirit and sections.
const ROBE: &str = "Item Class: Body Armours
Rarity: Rare
Doom Shroud
Vile Robe
--------
Quality: +20% (augmented)
Energy Shield: 150 (augmented)
Spirit: 30
--------
Requires: Level 65, 100 (augmented) Int
--------
Sockets: S S
--------
Item Level: 82
--------
+22% to Fire Resistance (rune)
--------
+95 to maximum Life
+60 to maximum Energy Shield
30% increased Mana Regeneration Rate
+17% to Chaos Resistance
--------
Corrupted";

fn db_for(item: &pob_poe2::item::Item) -> ModDB<'static> {
    let mut db = ModDB::new();
    let source = format!("Item:{}", item.name);
    for line in item.active_lines() {
        if line.has(LineFlag::Disabled) {
            continue;
        }
        for m in parse_mod_with_source(&line.text(), &source).mods {
            db.add_mod(m);
        }
    }
    db
}

#[test]
fn bow_mods_evaluate() {
    let item = parse_item(BOW);
    assert_eq!(item.sockets, 4);
    assert_eq!(item.prefixes.len(), 3);
    assert_eq!(item.suffixes[0].range, Some(0.218));
    let db = db_for(&item);
    let cfg = EvalConfig::default();
    // Rune line + explicit line.
    assert!((db.sum(ModType::Base, &["CritMultiplier"], &cfg) - 30.0).abs() < 1e-9);
    assert!((db.sum(ModType::Inc, &["PhysicalDamage"], &cfg) - 168.0).abs() < 1e-9);
    assert!((db.sum(ModType::Base, &["PhysicalMin"], &cfg) - 13.0).abs() < 1e-9);
    assert!((db.sum(ModType::Base, &["ColdMax"], &cfg) - 75.0).abs() < 1e-9);
    assert!((db.sum(ModType::Base, &["CritChance"], &cfg) - 4.54).abs() < 1e-9);
}

#[test]
fn belt_ranges_and_charm_slots() {
    let item = parse_item(BELT);
    assert_eq!(item.charm_slots, Some(2));
    assert_eq!(item.implicit_lines.len(), 2);
    let texts: Vec<_> = item.active_lines().iter().map(|l| l.text()).collect();
    assert_eq!(texts[0], "15% reduced Flask Charges used");
    assert_eq!(texts[1], "Has 2 Charm Slot");
    assert_eq!(texts[2], "-15 to Strength");
    assert_eq!(texts[3], "+25 to Dexterity");
    let db = db_for(&item);
    let cfg = EvalConfig::default();
    assert!((db.sum(ModType::Base, &["CharmLimit"], &cfg) - 2.0).abs() < 1e-9);
    assert!((db.sum(ModType::Base, &["Str"], &cfg) + 15.0).abs() < 1e-9);
    assert!((db.sum(ModType::Base, &["Dex"], &cfg) - 25.0).abs() < 1e-9);
}

#[test]
fn in_game_robe_mods_evaluate() {
    let item = parse_item(ROBE);
    assert!(item.is(ItemState::Corrupted));
    assert_eq!(item.spirit, Some(30.0));
    assert_eq!(item.defences.energy_shield, Some(150.0));
    assert_eq!(item.requirements.level, 65);
    assert_eq!(item.requirements.intelligence, 100);
    assert_eq!(item.rune_lines.len(), 1);
    assert_eq!(item.explicit_lines.len(), 4);
    let db = db_for(&item);
    let cfg = EvalConfig::default();
    assert!((db.sum(ModType::Base, &["Life"], &cfg) - 95.0).abs() < 1e-9);
    assert!((db.sum(ModType::Base, &["EnergyShield"], &cfg) - 60.0).abs() < 1e-9);
    assert!((db.sum(ModType::Base, &["FireResist"], &cfg) - 22.0).abs() < 1e-9);
    assert!((db.sum(ModType::Inc, &["ManaRegen"], &cfg) - 30.0).abs() < 1e-9);
}
