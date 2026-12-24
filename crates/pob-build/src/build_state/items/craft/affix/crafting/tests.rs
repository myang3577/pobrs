//! Items go to the crafting engine and back without a change of their affixes and rolls.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_craft::Crafting;
use pob_craft::item::{Influence, ItemMod, ModKind, Rarity};
use pob_craft::pool::{AffixId, Slot};
use pob_data_gen::crafting::{CraftingData, mod_id};
use serde_json::{Value, from_value, json};

use crate::build_state::items::craft::tests::affix::{load_affix_data, poe1_affixes, poe1_bases};
use crate::build_state::items::craft::tests::sources::{affix, base, weights};
use crate::build_state::items::craft::tests::{TestResult, craft_build, set_bundle_fields};
use crate::{
    BuildState, GameData, crafted_mod_lines, crafted_roll_count, read_crafted_item,
    write_crafted_item,
};

const RING: &str = "Rarity: RARE\nDoom Loop\nDiamond Ring\nCrafted: true\nShaper Item\n\
                    Item Level: 84\nQuality: 20\nImplicits: 0\n\
                    {fractured}{range:0.25}+(70-79) to maximum Life\n\
                    {range:1}+(13-17) to Strength\n5% increased Quantity of Gold";

fn state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = craft_build(Game::Poe1, RING)?;
    load_affix_data(&mut state, Game::Poe1, poe1_bases(), poe1_affixes())?;
    Ok(state)
}

/// The crafting engine for the bases and affixes of `game_data`, with a family for each group.
fn crafting(game_data: &GameData) -> Result<Crafting, Box<dyn std::error::Error>> {
    let data = &game_data.data;
    let mods: BTreeMap<&str, Value> = data
        .item_affixes
        .iter()
        .map(|affix| (mod_id(&affix.id), json!({"families": [affix.group]})))
        .collect();
    let limits = |min: u8, max: u8| json!({"min_mods": min, "max_mods": max, "max_prefixes": max / 2, "max_suffixes": max / 2});
    let rules: CraftingData = from_value(json!({
        "game": game_data.game, "client_build": 1, "mods": mods, "currencies": [], "essences": [],
        "rarities": {"magic": limits(1, 2), "rare": limits(4, 6)},
    }))?;
    Ok(Crafting::new(
        rules,
        &data.bases,
        &data.item_types,
        &data.item_affixes,
    )?)
}

#[test]
fn an_item_keeps_its_affixes_and_rolls() -> TestResult {
    let state = state()?;
    let game_data = state.game_data(Game::Poe1).ok_or("no game data")?;
    let crafting = crafting(game_data)?;
    let read = read_crafted_item(&crafting, game_data, RING)?;
    assert_eq!(read.item.rarity, Rarity::Rare);
    assert_eq!(read.item.item_level, 84);
    assert_eq!(read.item.influences, [Influence::Shaper]);
    let kinds: Vec<_> = read
        .item
        .mods
        .iter()
        .map(|item_mod| (item_mod.slot(), item_mod.is_fractured()))
        .collect();
    assert_eq!(kinds, [(Slot::Prefix, true), (Slot::Suffix, false)]);
    assert_eq!(read.rolls, [[0.25], [1.0]]);
    assert_eq!(read.unmatched, ["5% increased Quantity of Gold"]);

    let life = read.item.mods[0].affix().ok_or("no modifier")?;
    assert_eq!(
        crafted_mod_lines(game_data, life, &[1.0]),
        ["+79 to maximum Life"]
    );
    assert_eq!(
        crafted_mod_lines(game_data, life, &[0.0]),
        ["+70 to maximum Life"]
    );

    let text = write_crafted_item(game_data, RING, &read)?;
    assert!(text.contains("Quality: 20"), "{text}");
    assert!(text.contains("Doom Loop"), "{text}");
    assert_eq!(read_crafted_item(&crafting, game_data, &text)?, read);
    Ok(())
}

#[test]
fn a_line_with_a_value_out_of_its_range_stays_as_it_is() -> TestResult {
    let state = state()?;
    let game_data = state.game_data(Game::Poe1).ok_or("no game data")?;
    let crafting = crafting(game_data)?;
    let text = RING.replace("{range:1}+(13-17) to Strength", "+99 to Strength");
    let read = read_crafted_item(&crafting, game_data, &text)?;
    assert_eq!(read.item.mods.len(), 1);
    assert_eq!(
        read.unmatched,
        ["+99 to Strength", "5% increased Quantity of Gold"]
    );
    let written = write_crafted_item(game_data, &text, &read)?;
    assert!(written.contains("\n+99 to Strength"), "{written}");
    assert_eq!(read_crafted_item(&crafting, game_data, &written)?, read);
    Ok(())
}

#[test]
fn a_removed_influence_leaves_the_text() -> TestResult {
    let state = state()?;
    let game_data = state.game_data(Game::Poe1).ok_or("no game data")?;
    let crafting = crafting(game_data)?;
    let mut read = read_crafted_item(&crafting, game_data, RING)?;
    read.item.add_influence(Influence::Elder);
    let both = write_crafted_item(game_data, RING, &read)?;
    assert!(
        both.contains("Shaper Item") && both.contains("Elder Item"),
        "{both}"
    );
    read.item.influences = vec![Influence::Elder];
    let one = write_crafted_item(game_data, &both, &read)?;
    assert!(
        !one.contains("Shaper Item") && one.contains("Elder Item"),
        "{one}"
    );
    read.item.influences.clear();
    let none = write_crafted_item(game_data, &one, &read)?;
    assert!(!none.contains("Elder Item"), "{none}");
    assert_eq!(read_crafted_item(&crafting, game_data, &none)?, read);

    // The influence of an eldritch modifier stays.
    let text = RING.replace("Shaper Item", "Shaper Item\nSearing Exarch Item");
    let read = read_crafted_item(&crafting, game_data, &none)?;
    let eldritch = write_crafted_item(game_data, &text, &read)?;
    assert!(eldritch.contains("Searing Exarch Item"), "{eldritch}");
    assert!(!eldritch.contains("Shaper Item"), "{eldritch}");
    Ok(())
}

#[test]
fn a_crafted_result_replaces_the_affixes_of_the_item() -> TestResult {
    let state = state()?;
    let game_data = state.game_data(Game::Poe1).ok_or("no game data")?;
    let crafting = crafting(game_data)?;
    let normal = "Rarity: NORMAL\nDiamond Ring\nItem Level: 84\nImplicits: 0";
    let mut read = read_crafted_item(&crafting, game_data, normal)?;
    assert_eq!(read.item.mods, []);
    let bench = *crafting
        .affixes_with_mod_id("master_1")
        .first()
        .ok_or("no bench craft")?;
    assert_eq!(crafted_roll_count(game_data, bench), 1);
    assert_eq!(crafted_roll_count(game_data, AffixId(u32::MAX)), 0);
    read.item.rarity = Rarity::Rare;
    read.item.item_level = 70;
    read.item.corrupted = true;
    read.item.add_influence(Influence::Elder);
    read.item.mods.push(ItemMod::Known {
        affix: bench,
        slot: Slot::Prefix,
        kind: ModKind::Crafted,
        fractured: false,
    });
    read.rolls.push(vec![0.75]);
    let text = write_crafted_item(game_data, normal, &read)?;
    assert!(
        text.starts_with("Rarity: RARE\nCrafted Diamond Ring\nDiamond Ring"),
        "{text}"
    );
    assert_eq!(read_crafted_item(&crafting, game_data, &text)?, read);

    read.item
        .mods
        .push(ItemMod::Unrevealed { slot: Slot::Suffix });
    assert!(write_crafted_item(game_data, normal, &read).is_err());
    let unique = "Rarity: UNIQUE\nSome Ring\nDiamond Ring\nImplicits: 0";
    assert!(read_crafted_item(&crafting, game_data, unique).is_err());
    Ok(())
}

const GLOVES: &str = "Rarity: RARE\nDoom Grip\nIron Gauntlets\nSearing Exarch Item\n\
                      Item Level: 84\nImplicits: 1\n\
                      {tags:attack}{exarch}{range:0.25}(8-10)% increased Attack Speed";

/// A state with `text` and one base with the tag `tag`, whose affixes are `rows` of id, table,
/// kind, and line.
fn one_base(
    game: Game,
    text: &str,
    (base, tag): (Value, &str),
    rows: &[[&str; 4]],
) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = craft_build(game, text)?;
    let affixes: Vec<Value> = rows
        .iter()
        .map(|[id, source, kind, line]| affix(id, source, kind, line, &weights(tag)))
        .collect();
    load_affix_data(&mut state, game, json!([base]), json!(affixes))?;
    Ok(state)
}

fn affix_id(crafting: &Crafting, id: &str) -> Result<AffixId, String> {
    let ids = crafting.affixes_with_mod_id(id);
    ids.first().copied().ok_or_else(|| format!("no {id}"))
}

#[test]
fn implicit_modifiers_go_to_the_engine_and_back() -> TestResult {
    let gloves = base("Iron Gauntlets", "Gloves", None, &["gloves", "default"]);
    let rows = [
        [
            "ExarchLow",
            "eldritch",
            "exarch",
            "(5-7)% increased Attack Speed",
        ],
        [
            "ExarchHigh",
            "eldritch",
            "exarch",
            "(8-10)% increased Attack Speed",
        ],
        ["Eater", "eldritch", "eater", "+(3-5) to Dexterity"],
        ["Vaal", "corrupted", "corrupted", "Culling Strike"],
    ];
    let state = one_base(Game::Poe1, GLOVES, (gloves, "gloves"), &rows)?;
    let game_data = state.game_data(Game::Poe1).ok_or("no game data")?;
    let crafting = crafting(game_data)?;
    let mut read = read_crafted_item(&crafting, game_data, GLOVES)?;
    let exarch = affix_id(&crafting, "ExarchHigh")?;
    assert_eq!(read.item.implicits, [exarch]);
    let rolled = "{exarch}{range:0.25}(8-10)% increased Attack Speed";
    let same = write_crafted_item(game_data, GLOVES, &read)?;
    assert_eq!(same.matches("Attack Speed").count(), 1, "{same}");
    assert!(same.contains(rolled), "{same}");

    read.item.add_implicit(affix_id(&crafting, "Eater")?);
    let both = write_crafted_item(game_data, GLOVES, &read)?;
    assert!(both.contains(rolled), "{both}");
    assert!(both.contains("Eater of Worlds Item"), "{both}");
    assert_eq!(read_crafted_item(&crafting, game_data, &both)?, read);

    // A corruption replaces both of them.
    read.item.implicits = vec![affix_id(&crafting, "Vaal")?];
    read.item.corrupted = true;
    let corrupted = write_crafted_item(game_data, &both, &read)?;
    for part in ["{exarch}", "{eater}", "Exarch Item", "Worlds Item"] {
        assert!(!corrupted.contains(part), "{part} in {corrupted}");
    }
    assert_eq!(read_crafted_item(&crafting, game_data, &corrupted)?, read);
    Ok(())
}

#[test]
fn the_text_keeps_how_a_modifier_came_to_the_item() -> TestResult {
    let ruby = base("Ruby", "Jewel", None, &["jewel", "default"]);
    let text = "Rarity: RARE\nDoom Eye\nRuby\nItem Level: 84\nImplicits: 0";
    let rows = [
        ["Emotion", "emotion", "prefix", "+7 to Strength"],
        ["Life", "jewel", "prefix", "+8 to maximum Life"],
        ["Bone", "desecrated", "suffix", "+9 to Dexterity"],
        ["Cold", "jewel", "suffix", "+6% to Cold Resistance"],
    ];
    let state = one_base(Game::Poe2, text, (ruby, "jewel"), &rows)?;
    let game_data = state.game_data(Game::Poe2).ok_or("no game data")?;
    let crafting = crafting(game_data)?;
    let known = |id, slot, kind, fractured| -> Result<ItemMod, String> {
        Ok(ItemMod::Known {
            affix: affix_id(&crafting, id)?,
            slot,
            kind,
            fractured,
        })
    };
    let mut read = read_crafted_item(&crafting, game_data, text)?;
    read.item.mods = vec![
        known("Emotion", Slot::Prefix, ModKind::Crafted, true)?,
        known("Life", Slot::Prefix, ModKind::Desecrated, false)?,
        known("Bone", Slot::Suffix, ModKind::Desecrated, false)?,
        known("Cold", Slot::Suffix, ModKind::Rolled, true)?,
    ];
    read.rolls = vec![vec![0.5]; 4];
    let written = write_crafted_item(game_data, text, &read)?;
    assert!(
        written.contains("{desecrated}{range:0.5}+8 to maximum Life"),
        "{written}"
    );
    assert_eq!(
        read_crafted_item(&crafting, game_data, &written)?.item,
        read.item
    );
    Ok(())
}

#[test]
fn a_normal_item_loses_what_its_affixes_gave() -> TestResult {
    let text = "Rarity: RARE\nDoom Loop\nDiamond Ring\nCrafted: true\nPrefix: IncreasedLife8\n\
                Suffix: None\nItem Level: 84\nLevelReq: 43\nImplicits: 0\n\
                {range:0.25}+(70-79) to maximum Life";
    let state = state()?;
    let game_data = state.game_data(Game::Poe1).ok_or("no game data")?;
    let crafting = crafting(game_data)?;
    let mut read = read_crafted_item(&crafting, game_data, text)?;
    read.item.rarity = Rarity::Normal;
    read.item.mods.clear();
    read.rolls.clear();
    let normal = write_crafted_item(game_data, text, &read)?;
    for part in ["Crafted:", "Prefix:", "Suffix:", "Life"] {
        assert!(!normal.contains(part), "{part} in {normal}");
    }
    // The base needs level 20.
    assert!(normal.contains("LevelReq: 20\n"), "{normal}");
    assert_eq!(read_crafted_item(&crafting, game_data, &normal)?, read);
    Ok(())
}

#[test]
fn an_unchanged_modifier_keeps_its_lines() -> TestResult {
    let bow = base("Thicket Bow", "Bow", None, &["bow", "default"]);
    let rows = [
        [
            "Damage",
            "explicit",
            "prefix",
            "Adds (34-47) to (72-84) Physical Damage",
        ],
        ["Dex", "explicit", "suffix", "+(13-17) to Dexterity"],
    ];
    let damage = "{crafted}{tags:physical}Adds 35 to 77 Physical Damage";
    let text = format!(
        "Rarity: RARE\nDoom Horn\nThicket Bow\nItem Level: 84\nImplicits: 0\n{damage}\n\
         +15 to Dexterity"
    );
    for game in [Game::Poe1, Game::Poe2] {
        let mut state = one_base(game, &text, (bow.clone(), "bow"), &rows)?;
        let value = json!({"scalable": true, "formats": []});
        set_bundle_fields(
            &mut state,
            game,
            &json!({"mod_scalability": {"Adds # to # Physical Damage": [value, value],
                "+# to Dexterity": [value]}}),
        )?;
        let game_data = state.game_data(game).ok_or("no game data")?;
        let crafting = crafting(game_data)?;
        let mut read = read_crafted_item(&crafting, game_data, &text)?;
        let id = read.item.mods[0].affix().ok_or("no modifier")?;
        assert_eq!(crafted_roll_count(game_data, id), 2);
        assert_eq!(
            crafted_mod_lines(game_data, id, &read.rolls[0]),
            ["Adds 35 to 77 Physical Damage"]
        );
        let same = write_crafted_item(game_data, &text, &read)?;
        assert!(same.contains(&format!("\n{damage}\n+15 to")), "{same}");

        // Only the modifier with the new value gets a new line.
        read.rolls[1] = vec![1.0];
        let other = write_crafted_item(game_data, &text, &read)?;
        assert!(other.contains(&format!("\n{damage}\n")), "{other}");
        assert!(other.contains("{range:1}+(13-17) to Dex"), "{other}");
        assert!(!other.contains("+15 to"), "{other}");
        read.rolls[0][1] = 1.0;
        let changed = write_crafted_item(game_data, &text, &read)?;
        assert!(
            changed.contains("Adds 35 to 84 Physical Damage"),
            "{changed}"
        );
        assert_eq!(
            read_crafted_item(&crafting, game_data, &changed)?.item,
            read.item
        );
    }
    Ok(())
}
