//! In-game and advanced copy text: separators, `Implicits:` headers, and `{ ... }` groups.

use std::error::Error;

use pob_core::Game;
use pob_poe1::item::{ItemModLine, ParsedItem};

use super::{
    TestResult, anoint, apply, assert_anoint, craft_build, craft_build_with_bases, raw, tag,
};
use crate::{BuildState, item_craft_state};

#[test]
fn poe1_ingame_copied_item_keeps_implicits_header_before_separator() -> TestResult {
    let mut state = craft_build_with_bases(
        Game::Poe1,
        "Rarity: RARE\nIron Beads\nGold Amulet\nItem Level: 60\n--------\n+30 to maximum Life",
    )?;
    apply(&mut state, |p| {
        p.anoint = Some(anoint(Some("Heavy Buffer")));
        p.add_mod = Some(tag("explicit", "+15 to Strength"));
    })?;
    let updated = raw(&state)?;
    assert!(
        updated
            .text
            .contains("Item Level: 60\nImplicits: 1\n--------\n")
    );
    let parser = pob_poe1::mod_parser::ModParser::empty();
    let parsed = ParsedItem::parse(&updated.text, &parser);
    assert_eq!((parsed.enchants.len(), parsed.explicit_mods.len()), (1, 2));
    assert!(
        !parsed
            .explicit_mods
            .iter()
            .any(|m| m.text.contains("Implicits"))
    );
    assert_anoint(&state, true)?;
    let meta = item_craft_state(Game::Poe1, updated);
    assert_eq!(
        meta.anoints.first().map(String::as_str),
        Some("Heavy Buffer")
    );
    let str_idx = meta
        .mods
        .iter()
        .position(|m| m.text == "+15 to Strength")
        .ok_or("missing strength mod")?;
    apply(&mut state, |p| {
        p.anoint = Some(anoint(None));
        p.remove_mod_index = Some(str_idx);
    })?;
    let after = raw(&state)?;
    assert!(
        after
            .text
            .contains("Item Level: 60\nImplicits: 0\n--------\n")
    );
    let parsed_after = ParsedItem::parse(&after.text, &parser);
    assert!(parsed_after.enchants.is_empty() && parsed_after.implicit_mods.is_empty());
    assert_eq!(parsed_after.explicit_mods.len(), 1);
    assert_eq!(parsed_after.explicit_mods[0].text, "+30 to maximum Life");
    Ok(())
}

/// A rare amulet with an implicit group and a hybrid explicit group.
const ADVANCED_AMULET: &str = "Rarity: RARE\nIron Beads\nGold Amulet\nImplicits: 1\n\
    { Implicit Modifier - Life }\n+20 to maximum Life (implicit)\n\
    { Prefix Modifier \"Virile\" - Life }\n+75 to maximum Life\n";

fn texts(lines: &[ItemModLine]) -> Vec<&str> {
    lines.iter().map(|line| line.text.as_str()).collect()
}

/// Adds an explicit `+10 to Dexterity`. Returns the parsed item and the new line.
fn add_dexterity(state: &mut BuildState) -> Result<(ParsedItem, ItemModLine), Box<dyn Error>> {
    apply(state, |p| {
        p.add_mod = Some(tag("explicit", "+10 to Dexterity"));
    })?;
    let item = raw(state)?;
    let meta = item_craft_state(Game::Poe1, item);
    assert!(meta.mods.contains(&tag("explicit", "+10 to Dexterity")));
    assert!(item.text.contains("Implicits: 1"));
    let parser = pob_poe1::mod_parser::ModParser::empty();
    let parsed = ParsedItem::parse(&item.text, &parser);
    let dex = parsed
        .explicit_mods
        .iter()
        .find(|line| line.text == "+10 to Dexterity")
        .cloned()
        .ok_or("missing dexterity mod")?;
    let tags = &dex.tags;
    assert!(!tags.crafted && !tags.fractured && !tags.implicit && tags.tags.is_empty());
    Ok((parsed, dex))
}

#[test]
fn added_explicit_mod_does_not_inherit_crafted_or_fractured_group() -> TestResult {
    for group in [
        "{ Master Crafted Suffix Modifier \"of the Bear\" }\n+15 to Strength (crafted)",
        "{ Fractured Suffix Modifier \"of the Bear\" - Attribute }\n+15 to Strength (fractured)",
    ] {
        let text = format!("{ADVANCED_AMULET}{group}");
        let mut state = craft_build(Game::Poe1, &text)?;
        let (parsed, _) = add_dexterity(&mut state)?;
        assert_eq!(texts(&parsed.implicit_mods), ["+20 to maximum Life"]);
        assert_eq!(parsed.explicit_mods.len(), 3);
        let strength = parsed
            .explicit_mods
            .iter()
            .find(|line| line.text == "+15 to Strength")
            .ok_or("missing strength mod")?;
        assert!(strength.tags.crafted || strength.tags.fractured);

        let meta = item_craft_state(Game::Poe1, raw(&state)?);
        let index = meta
            .mods
            .iter()
            .position(|line| line.text == "+10 to Dexterity")
            .ok_or("missing dexterity metadata")?;
        apply(&mut state, |p| p.remove_mod_index = Some(index))?;
        assert_eq!(raw(&state)?.text, text);
    }
    Ok(())
}

#[test]
fn added_explicit_mod_leaves_implicit_only_group() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: NORMAL\nGold Ring\nItem Level: 60\nImplicits: 1\n--------\n\
         { Implicit Modifier - Elemental, Cold, Resistance }\n+20% to Cold Resistance (implicit)",
    )?;
    let (parsed, _) = add_dexterity(&mut state)?;
    assert_eq!(texts(&parsed.implicit_mods), ["+20% to Cold Resistance"]);
    assert_eq!(texts(&parsed.explicit_mods), ["+10 to Dexterity"]);
    Ok(())
}

#[test]
fn removing_first_hybrid_line_keeps_group_header() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: RARE\nIron Beads\nGold Amulet\nImplicits: 0\n\
         { Master Crafted Prefix Modifier \"Upgraded\" }\n+30 to maximum Life (crafted)\n\
         { Prefix Modifier \"Hybrid\" - Life, Defences }\n+20 to maximum Life\n+30 to Armour",
    )?;
    let position = |state: &BuildState, text: &str| -> Result<usize, Box<dyn Error>> {
        let meta = item_craft_state(Game::Poe1, raw(state)?);
        Ok(meta
            .mods
            .iter()
            .position(|line| line.text == text)
            .ok_or("missing mod")?)
    };
    let hybrid = position(&state, "+20 to maximum Life")?;
    apply(&mut state, |p| p.remove_mod_index = Some(hybrid))?;
    let text = &raw(&state)?.text;
    assert!(text.ends_with("{ Prefix Modifier \"Hybrid\" - Life, Defences }\n+30 to Armour"));
    let parser = pob_poe1::mod_parser::ModParser::empty();
    let parsed = ParsedItem::parse(text, &parser);
    let armor = parsed
        .explicit_mods
        .iter()
        .find(|line| line.text == "+30 to Armour")
        .ok_or("missing armour mod")?;
    assert!(!armor.tags.crafted);
    assert!(
        item_craft_state(Game::Poe1, raw(&state)?)
            .mods
            .contains(&tag("explicit", "+30 to Armour"))
    );

    let crafted = position(&state, "+30 to maximum Life")?;
    apply(&mut state, |p| p.remove_mod_index = Some(crafted))?;
    assert_eq!(
        raw(&state)?.text,
        "Rarity: RARE\nIron Beads\nGold Amulet\nImplicits: 0\n\
         { Prefix Modifier \"Hybrid\" - Life, Defences }\n+30 to Armour"
    );
    Ok(())
}
