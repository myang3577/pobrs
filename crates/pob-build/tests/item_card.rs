//! The computed content of item cards: weapon and armor values, requirements, and rolled lines.

use std::sync::Arc;

use pob_build::{CardCharacter, GameData, ItemReader, PassiveTrees};
use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_core::item::card::ItemCard;
use pob_core::item::requirements::RequirementPart;
use pob_data_gen::game_data::GameDataBundle;
use serde_json::{Value, json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The character that has the items.
const CHARACTER: CardCharacter = CardCharacter {
    level: 90,
    ruthless: false,
};

fn weapon(damage: (f64, f64), attack_rate: f64, range: f64) -> Value {
    json!({ "phys_min": damage.0, "phys_max": damage.1, "fire_min": 0, "fire_max": 0,
        "cold_min": 0, "cold_max": 0, "lightning_min": 0, "lightning_max": 0, "chaos_min": 0,
        "chaos_max": 0, "crit_chance_base": 5, "attack_rate_base": attack_rate, "range": range,
        "reload_time_base": null })
}

fn energy_shield(min: f64, max: f64, block: f64) -> Value {
    json!({ "armour_min": 0, "armour_max": 0, "evasion_min": 0, "evasion_max": 0,
        "energy_shield_min": min, "energy_shield_max": max, "ward_min": 0, "ward_max": 0,
        "block_chance": block, "movement_penalty": 3 })
}

fn base(name: &str, item_type: &str, level: u32, attributes: [u32; 3]) -> Value {
    json!({ "name": name, "item_type": item_type, "req_level": level, "req_str": attributes[0],
        "req_dex": attributes[1], "req_int": attributes[2], "hidden": false, "granted_skills_have_no_reservation": false, "tags": [],
        "implicit_mod_types": [] })
}

fn with(mut base: Value, key: &str, stats: Value) -> Value {
    base[key] = stats;
    base
}

fn card(game: Game, tables: Value, text: &str) -> Result<ItemCard, Box<dyn std::error::Error>> {
    let mut tables = tables;
    tables["game"] = json!(game);
    tables["upstream_commit"] = json!("t");
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(tables))?;
    let tree = pob_fixtures::desktop_tree(game)?;
    let constants = pob_fixtures::constants(game)?;
    let mod_parser = pob_build::GameModParser::from_tree(&data, &tree, &constants);
    let game_data = GameData {
        game,
        tree,
        trees: PassiveTrees::default(),
        data,
        constants,
        display: pob_fixtures::display(game)?,
        keywords: Arc::new(pob_fixtures::keywords(game)?),
        mod_parser,
    };
    let item = RawItem {
        id: 1,
        text: text.to_owned(),
        ..RawItem::default()
    };
    ItemReader::new(game, Some(&game_data))
        .card(&item, &game_data, CHARACTER)
        .ok_or_else(|| "no card".into())
}

/// The requirements of `card` as a character without a build sees them.
fn requirements(card: &ItemCard) -> Vec<String> {
    card.requirements
        .parts(None)
        .iter()
        .map(RequirementPart::shown)
        .collect()
}

fn properties(card: &ItemCard) -> Vec<String> {
    card.properties
        .iter()
        .map(|entry| format!("{}: {}", entry.label, entry.value))
        .collect()
}

#[test]
fn poe1_weapon_card_shows_local_values_and_rolls() -> TestResult {
    let sword = base("Corsair Sword", "One Handed Sword", 58, [81, 117, 0]);
    let bases = json!([with(sword, "weapon", weapon((20.0, 80.0), 1.55, 11.0))]);
    let card = card(
        Game::Poe1,
        json!({ "bases": bases }),
        "Rarity: RARE\nDoom Edge\nCorsair Sword\nQuality: 20\nImplicits: 0\n\
         {range:1}Adds (5-10) to (15-20) Physical Damage\n50% increased Physical Damage\n\
         10% increased Attack Speed\n20% increased Critical Strike Chance\n\
         25% reduced Attribute Requirements\n{crafted}+0 to maximum Life\n\
         {fractured}{disabled}+20 to Strength\nBathes in moonlight",
    )?;
    assert_eq!(
        properties(&card),
        [
            "Physical Damage: 54-180 (200.1 DPS)",
            "Critical Strike Chance: 6.00%",
            "Attacks per Second: 1.71",
            "Weapon Range: 1.1 metres",
        ]
    );
    assert!(!card.properties[3].modified);
    assert_eq!(requirements(&card), ["Level 58", "60 Str", "87 Dex"]);
    let first = &card.lines[0];
    assert_eq!(first.text, "Adds 10 to 20 Physical Damage");
    assert_eq!(first.source, Some(5));
    assert_eq!(first.range_text, "Adds (5-10) to (15-20) Physical Damage");
    assert!(
        card.lines
            .iter()
            .all(|line| line.text != "+0 to maximum Life")
    );
    let marks: Vec<_> = card
        .lines
        .iter()
        .filter(|line| line.disabled || !line.supported)
        .map(|line| (line.text.as_str(), line.disabled, line.supported))
        .collect();
    assert_eq!(
        marks,
        [
            ("+20 to Strength", true, true),
            ("Bathes in moonlight", false, false),
        ]
    );
    Ok(())
}

#[test]
fn poe1_shield_and_jewel_cards_read_their_own_lines() -> TestResult {
    let shield = with(
        base("Titanium Spirit Shield", "Shield", 68, [0, 0, 159]),
        "armour",
        energy_shield(67.0, 77.0, 25.0),
    );
    let tables = json!({ "bases": [shield, base("Cobalt Jewel", "Jewel", 0, [0; 3])] });
    let shield = card(
        Game::Poe1,
        tables.clone(),
        "Rarity: RARE\nDoom Ward\nTitanium Spirit Shield\nEnergyShieldBasePercentile: 1\n\
         Quality: 20\nImplicits: 0\n100% increased Energy Shield\n+5% Chance to Block",
    )?;
    assert_eq!(
        properties(&shield),
        ["Chance to Block: 30%", "Energy Shield: 185"]
    );
    let jewel = card(
        Game::Poe1,
        tables,
        "Rarity: UNIQUE\nFragile Bloom\nCobalt Jewel\nRadius: Large\nImplicits: 0\n\
         Dexterity from Passives in Radius is Transformed to Strength\n\
         Commissioned 2000 coins to commemorate Cadiro",
    )?;
    assert_eq!(jewel.properties, []);
    assert!(jewel.lines.iter().all(|line| line.supported));
    Ok(())
}

#[test]
fn poe2_cards_show_local_values_and_the_level_of_runes() -> TestResult {
    let bow = with(
        base("Gemini Bow", "Bow", 78, [0, 163, 0]),
        "weapon",
        weapon((39.0, 72.0), 1.15, 120.0),
    );
    let rune = json!({ "name": "Desert Rune", "base_id": "", "slots": [{ "slot": "weapon", "kind": "Rune",
        "lines": ["Adds 5 to 15 Fire Damage"], "bonded": [], "can_socket_in_unique_items": true,
        "can_socket_in_jewellery": true, "can_socket_in_chakra_slots": true, "req_level": 80 }] });
    let tables = json!({ "bases": [bow], "runes": [rune] });
    let bow = card(
        Game::Poe2,
        tables.clone(),
        "Rarity: RARE\nDoom Core\nGemini Bow\nSockets: S\nRune: Desert Rune\nLevelReq: 60\n\
         Implicits: 0\n120% increased Physical Damage\n+10% to Fire Resistance",
    )?;
    assert_eq!(
        properties(&bow),
        [
            "Physical Damage: 86-158 (140.3 DPS)",
            "Fire Damage: 5-15",
            "Elemental DPS: 11.5",
            "Total DPS: 151.8",
            "Critical Hit Chance: 5.00%",
            "Attacks per Second: 1.15",
        ]
    );
    // A rare item keeps the level of its text, and a rune can raise it.
    assert_eq!(requirements(&bow), ["Level 80", "163 Dex"]);
    let lines: Vec<_> = bow.lines.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(
        lines,
        [
            "Adds 5 to 15 Fire Damage",
            "120% increased Physical Damage",
            "+10% to Fire Resistance",
        ]
    );
    // The rune tables give the rune line. It stands for the rune line of the text, if any.
    let sources: Vec<_> = bow.lines.iter().map(|line| line.source).collect();
    assert_eq!(sources, [None, Some(7), Some(8)]);
    let saved = card(
        Game::Poe2,
        tables,
        "Rarity: RARE\nDoom Core\nGemini Bow\nSockets: S\nRune: Desert Rune\nLevelReq: 60\n\
         Implicits: 1\n{rune}Adds 5 to 15 Fire Damage\n120% increased Physical Damage",
    )?;
    let sources: Vec<_> = saved.lines.iter().map(|line| line.source).collect();
    assert_eq!(sources, [Some(7), Some(8)]);
    Ok(())
}

fn flask(life: f64, duration: f64, charges: (f64, f64), buff: &[&str]) -> Value {
    json!({ "life": life, "mana": 0, "duration": duration, "charges_used": charges.0,
        "charges_max": charges.1, "buff": buff })
}

fn usage(card: &ItemCard) -> Vec<&str> {
    card.usage.iter().map(|line| line.text.as_str()).collect()
}

#[test]
fn poe1_flask_and_tincture_cards_show_what_they_do_when_used() -> TestResult {
    let life = with(
        base("Divine Life Flask", "Flask", 60, [0; 3]),
        "flask",
        flask(1000.0, 4.0, (15.0, 45.0), &[]),
    );
    let ruby = with(
        base("Ruby Flask", "Flask", 18, [0; 3]),
        "flask",
        flask(0.0, 4.0, (30.0, 60.0), &["+40% to Fire Resistance"]),
    );
    let tincture = with(
        base("Ashbark Tincture", "Tincture", 1, [0; 3]),
        "tincture",
        json!({ "mana_burn": 0.6, "cooldown": 7 }),
    );
    let tables = json!({ "bases": [life, ruby, tincture] });
    let life = card(
        Game::Poe1,
        tables.clone(),
        "Rarity: MAGIC\nDivine Life Flask\nQuality: 20\n40% increased Life Recovered\n\
         25% reduced Charges per use\n+10 to Maximum Charges",
    )?;
    // 1000 * 1.2 quality * 1.4 recovered; floor(15 * 0.75) charges per use.
    assert_eq!(
        usage(&life),
        [
            "Recovers 1,680 Life over 4.00 Seconds",
            "Consumes 11 of 55 Charges on use"
        ]
    );
    let ruby = card(
        Game::Poe1,
        tables.clone(),
        "Rarity: NORMAL\nRuby Flask\nQuality: 20",
    )?;
    assert_eq!(
        usage(&ruby),
        [
            "Lasts 4.80 Seconds",
            "Consumes 30 of 60 Charges on use",
            "+40% to Fire Resistance"
        ]
    );
    assert!(ruby.usage[0].modified && !ruby.usage[1].modified);
    let tincture = card(Game::Poe1, tables, "Rarity: NORMAL\nAshbark Tincture")?;
    // Upstream adds 0.01 to the burn interval and divides by `1 + more / 100` of a product of 1.
    assert_eq!(
        usage(&tincture),
        [
            "Inflicts Mana Burn every 0.60 Seconds",
            "7.00 Second Cooldown When Deactivated"
        ]
    );
    Ok(())
}

#[test]
fn poe2_flask_and_charm_cards_show_what_they_do_when_used() -> TestResult {
    let life = with(
        base("Ultimate Life Flask", "Flask", 50, [0; 3]),
        "flask",
        flask(500.0, 3.0, (10.0, 75.0), &[]),
    );
    let charm = with(
        base("Thawing Charm", "Charm", 1, [0; 3]),
        "charm",
        flask(0.0, 3.0, (20.0, 40.0), &[]),
    );
    let tables = json!({ "bases": [life, charm] });
    let life = card(
        Game::Poe2,
        tables.clone(),
        "Rarity: MAGIC\nUltimate Life Flask\n30% increased Life Recovered",
    )?;
    assert_eq!(
        usage(&life),
        [
            "Recovers 650 Life over 3.00 Seconds",
            "Consumes 10 of 75 Charges on use"
        ]
    );
    let charm = card(
        Game::Poe2,
        tables,
        "Rarity: NORMAL\nThawing Charm\nQuality: 10",
    )?;
    assert_eq!(
        usage(&charm),
        ["Lasts 3.30 Seconds", "Consumes 20 of 40 Charges on use"]
    );
    Ok(())
}
