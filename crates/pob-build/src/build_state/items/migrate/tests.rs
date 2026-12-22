//! What a pasted item takes from the equipped item of its slot.

use pob_core::Game;
use serde_json::{Value, json};

use super::super::controls::tests::poe2_rune_data;
use crate::BuildState;
use crate::tests::edit::state_with;
use crate::tests::game_data;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn base(name: &str, item_type: &str, tags: &[&str]) -> Value {
    json!({"name": name, "item_type": item_type, "sub_type": null, "tags": tags,
           "implicit_mod_types": [], "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
           "hidden": false, "granted_skills_have_no_reservation": false})
}

fn staff_base() -> Value {
    let mut staff = base("Eclipse Staff", "Staff", &["staff", "twohand", "default"]);
    staff["weapon"] = json!({"phys_min": 10, "phys_max": 20, "fire_min": 0, "fire_max": 0,
        "cold_min": 0, "cold_max": 0, "lightning_min": 0, "lightning_max": 0, "chaos_min": 0,
        "chaos_max": 0, "crit_chance_base": 5.0, "attack_rate_base": 1.2, "range": 13,
        "reload_time_base": null});
    staff
}

/// A `PoE` 1 build that wears `items`, each as `(slot, text)`.
fn poe1_state(items: &[(&str, &str)]) -> Result<BuildState, Box<dyn std::error::Error>> {
    let (texts, slots): (String, String) = items
        .iter()
        .enumerate()
        .map(|(index, (slot, text))| {
            let id = index + 1;
            (
                format!("<Item id=\"{id}\">{text}</Item>"),
                format!("<Slot name=\"{slot}\" itemId=\"{id}\"/>"),
            )
        })
        .unzip();
    let mut state = state_with(&format!(
        "<PathOfBuilding><Build level=\"90\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree>\
         <Items activeItemSet=\"1\">{texts}<ItemSet id=\"1\">{slots}</ItemSet></Items></PathOfBuilding>"
    ))?;
    let mut game_data = game_data(Game::Poe1)?;
    game_data.data.bases = serde_json::from_value(json!([
        base("Amber Amulet", "Amulet", &["amulet", "default"]),
        base("Iron Hat", "Helmet", &["helmet", "armour", "default"]),
        base(
            "Plate Vest",
            "Body Armour",
            &["body_armour", "armour", "default"]
        ),
        staff_base(),
    ]))?;
    // The base index is built when the data is read.
    game_data.data = serde_json::from_str(&serde_json::to_string(&game_data.data)?)?;
    state.load_game_data(game_data);
    Ok(state)
}

const ANOINTED: &str = "Rarity: RARE\nOld Charm\nAmber Amulet\nImplicits: 1\n{enchant}Allocates Heavy Buffer\n+20 to Strength";
const ELDRITCH: &str = "Rarity: RARE\nOld Hat\nIron Hat\nSearing Exarch Item\nEater of Worlds Item\n\
                        Implicits: 2\n10% increased Fire Damage\n+5% to Cold Resistance\n+30 to maximum Life";

#[test]
fn a_new_amulet_takes_the_anoint_of_the_worn_one() -> TestResult {
    let state = poe1_state(&[("Amulet", ANOINTED)])?;
    let text = state.migrated_item_text(
        "Rarity: RARE\nNew Charm\nAmber Amulet\nImplicits: 0\n+30 to maximum Life",
    )?;
    assert_eq!(
        text,
        "Rarity: RARE\nNew Charm\nAmber Amulet\nImplicits: 1\n{enchant}Allocates Heavy Buffer\n+30 to maximum Life"
    );
    // An amulet with its own anoint keeps it.
    let own = "Rarity: RARE\nNew Charm\nAmber Amulet\nImplicits: 1\n{enchant}Allocates Juggernaut\n+30 to maximum Life";
    assert_eq!(state.migrated_item_text(own)?, own);
    Ok(())
}

#[test]
fn a_new_amulet_takes_a_saved_crafted_anoint_of_the_worn_one() -> TestResult {
    // Upstream saves an anoint as a crafted line of the implicit block.
    let worn = "Rarity: RARE\nOld Charm\nAmber Amulet\nImplicits: 2\n{crafted}Allocates Tranquility\n\
                +12 to Strength\n+20 to Dexterity";
    let state = poe1_state(&[("Amulet", worn)])?;
    let text = state.migrated_item_text(
        "Rarity: RARE\nNew Charm\nAmber Amulet\nImplicits: 1\n+15 to Strength\n+30 to maximum Life",
    )?;
    assert_eq!(
        text,
        "Rarity: RARE\nNew Charm\nAmber Amulet\nImplicits: 2\n+15 to Strength\n\
         {crafted}Allocates Tranquility\n+30 to maximum Life"
    );
    // A crafted line of the implicit block is an anoint of the new amulet too.
    let own = "Rarity: RARE\nNew Charm\nAmber Amulet\nImplicits: 1\n{crafted}Allocates Juggernaut\n+30 to maximum Life";
    assert_eq!(state.migrated_item_text(own)?, own);
    Ok(())
}

#[test]
fn a_new_weapon_takes_a_saved_crafted_enchantment_of_the_worn_one() -> TestResult {
    let worn = "Rarity: RARE\nOld Staff\nEclipse Staff\nImplicits: 1\n\
                {crafted}8% increased Explicit Lightning Modifier magnitudes\n+20 to Strength";
    let state = poe1_state(&[("Weapon 1", worn)])?;
    let text = state.migrated_item_text(
        "Rarity: RARE\nNew Staff\nEclipse Staff\nImplicits: 0\n+30 to maximum Life",
    )?;
    assert!(
        text.contains(
            "Implicits: 1\n{crafted}8% increased Explicit Lightning Modifier magnitudes\n+30 to maximum Life"
        ),
        "{text}"
    );
    // A crafted explicit modifier is not an enchantment.
    let explicit = "Rarity: RARE\nOld Staff\nEclipse Staff\nImplicits: 0\n{crafted}+20 to Strength";
    let state = poe1_state(&[("Weapon 1", explicit)])?;
    let new = "Rarity: RARE\nNew Staff\nEclipse Staff\nImplicits: 0\n+30 to maximum Life";
    assert_eq!(state.migrated_item_text(new)?, new);
    Ok(())
}

#[test]
fn new_armor_takes_the_eldritch_implicits_unless_it_has_an_influence() -> TestResult {
    let state = poe1_state(&[("Helmet", ELDRITCH)])?;
    let text = state
        .migrated_item_text("Rarity: RARE\nNew Hat\nIron Hat\nImplicits: 0\n+40 to maximum Life")?;
    for line in [
        "Searing Exarch Item",
        "Eater of Worlds Item",
        "Implicits: 2",
        "{implicit}10% increased Fire Damage",
        "{implicit}+5% to Cold Resistance",
    ] {
        assert!(text.lines().any(|text| text == line), "{line} in {text}");
    }
    let shaper = "Rarity: RARE\nNew Hat\nIron Hat\nShaper Item\nImplicits: 0\n+40 to maximum Life";
    assert_eq!(state.migrated_item_text(shaper)?, shaper);
    let corrupted = "Rarity: RARE\nNew Hat\nIron Hat\nImplicits: 0\n+40 to maximum Life\nCorrupted";
    assert_eq!(state.migrated_item_text(corrupted)?, corrupted);
    Ok(())
}

#[test]
fn a_new_body_armor_takes_the_enchantment_of_the_worn_one() -> TestResult {
    let worn = "Rarity: RARE\nOld Vest\nPlate Vest\nImplicits: 1\n{enchant}+1 to Level of Socketed Gems\n+20 to Strength";
    let state = poe1_state(&[("Body Armour", worn)])?;
    let text = state.migrated_item_text(
        "Rarity: RARE\nNew Vest\nPlate Vest\nImplicits: 0\n+30 to maximum Life",
    )?;
    assert!(
        text.contains("Implicits: 1\n{enchant}+1 to Level of Socketed Gems\n+30 to maximum Life"),
        "{text}"
    );
    Ok(())
}

#[test]
fn a_new_poe2_armor_takes_the_runes_and_the_sockets_of_the_worn_one() -> TestResult {
    let mut state = BuildState::new();
    let mut game_data = poe2_rune_data()?;
    if let Some(robe) = game_data.data.bases.first_mut() {
        robe.socket_limit = Some(3);
    }
    state.load_game_data(game_data);
    state.import_build(
        "<PathOfBuilding2><Build level=\"20\" className=\"Sorceress\"/>\
         <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\nOld Shroud\nExpert Hexer's Robe\n\
         Sockets: S S\nRune: Desert Rune\nRune: Storm Rune\nImplicits: 0\n+40 to maximum Life\
         </Item><ItemSet id=\"1\"><Slot name=\"Body Armour\" itemId=\"1\"/></ItemSet></Items>\
         </PathOfBuilding2>",
    )?;
    let text = state.migrated_item_text(
        "Rarity: RARE\nNew Shroud\nExpert Hexer's Robe\nSockets: S\nImplicits: 0\n+50 to maximum Life",
    )?;
    assert!(
        text.contains("Sockets: S S\nRune: Desert Rune\nRune: Storm Rune\n"),
        "{text}"
    );
    Ok(())
}

#[test]
fn trade_listings_copy_keep_or_lose_the_anoint_and_the_eldritch_implicits() -> TestResult {
    use super::listing_text;
    use crate::trade::{TradeModsMode, TradeResultMods};

    let state = poe1_state(&[("Amulet", ANOINTED), ("Helmet", ELDRITCH)])?;
    let doc = state.active_build_ref()?;
    let game_data = state.game_data(Game::Poe1).ok_or("no game data")?;
    let mods = |anoints, added| TradeResultMods { anoints, added };
    let (copy, keep, remove) = (
        TradeModsMode::CopyCurrent,
        TradeModsMode::Keep,
        TradeModsMode::Remove,
    );
    let amulet = "Rarity: RARE\nNew Charm\nAmber Amulet\nImplicits: 1\n{enchant}Allocates Juggernaut\n+30 to maximum Life";
    let text = |text, slot, anoints, added| {
        listing_text(doc, game_data, text, Some(slot), mods(anoints, added))
    };
    // Copy replaces the anoint of the listing with the anoint of the worn amulet.
    assert_eq!(
        text(amulet, "Amulet", copy, keep),
        "Rarity: RARE\nNew Charm\nAmber Amulet\nImplicits: 1\n{enchant}Allocates Heavy Buffer\n+30 to maximum Life"
    );
    assert_eq!(text(amulet, "Amulet", keep, keep), amulet);
    assert_eq!(
        text(amulet, "Amulet", remove, keep),
        "Rarity: RARE\nNew Charm\nAmber Amulet\nImplicits: 0\n+30 to maximum Life"
    );
    let helmet = "Rarity: RARE\nNew Hat\nIron Hat\nSearing Exarch Item\nImplicits: 1\n\
                  5% increased Global Physical Damage\n+40 to maximum Life";
    assert_eq!(
        text(helmet, "Helmet", keep, remove),
        "Rarity: RARE\nNew Hat\nIron Hat\nSearing Exarch Item\nImplicits: 0\n+40 to maximum Life"
    );
    let copied = text(helmet, "Helmet", keep, copy);
    assert!(
        copied.contains(
            "Implicits: 2\n{implicit}10% increased Fire Damage\n{implicit}+5% to Cold Resistance"
        ),
        "{copied}"
    );
    assert!(!copied.contains("Global Physical Damage"), "{copied}");
    Ok(())
}
