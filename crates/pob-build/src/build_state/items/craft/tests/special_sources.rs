//! Rune-influenced and Bloodmarked modifiers, and the corruption modifiers of Scourge and Glimpse
//! of Chaos.

use pob_core::Game;
use serde_json::json;

use super::affix::load_affix_data;
use super::sources::{add, affix, base, ids, sources, types, weights};
use super::{TestResult, craft_build, raw};
use crate::{AffixSource, BuildState};

/// The names of the Glimpse of Chaos modifiers.
const CHAOS: &str = "ABCDEFGHI";

/// A build with one item of `text`, whose base and modifiers are for a helmet.
fn helmet(game: Game, text: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut affixes: Vec<_> = CHAOS
        .chars()
        .map(|name| {
            let (id, line) = (format!("Chaos{name}"), format!("Gains stat {name}"));
            affix(
                &id,
                "glimpse_of_chaos",
                "corrupted",
                &line,
                &types(&["Helmet"]),
            )
        })
        .collect();
    for (id, affix_type) in [
        ("Up1", "scourge_upside"),
        ("Up2", "scourge_upside"),
        ("Up3", "scourge_upside"),
        ("Down1", "scourge_downside"),
        ("Down2", "scourge_downside"),
        ("Down3", "scourge_downside"),
    ] {
        let line = format!("{id} is the text");
        affixes.push(affix(id, "scourge", affix_type, &line, &weights("helmet")));
    }
    affixes.push(affix(
        "Vaal",
        "corrupted",
        "corrupted",
        "Culling Strike",
        &weights("helmet"),
    ));
    let mut state = craft_build(game, text)?;
    let bases = json!([base("Vaal Mask", "Helmet", None, &["helmet", "default"])]);
    load_affix_data(&mut state, game, bases, json!(affixes))?;
    Ok(state)
}

const RARE: &str = "Rarity: RARE\nDoom Veil\nVaal Mask\nImplicits: 1\n+3 to Strength";

#[test]
fn rune_influenced_modifiers_fit_the_item_type_of_the_influence() -> TestResult {
    let mut weapon = base("Broadhead", "Spear", None, &["spear", "weapon", "default"]);
    weapon["weapon"] = json!({"phys_min": 1, "phys_max": 2, "fire_min": 0, "fire_max": 0,
        "cold_min": 0, "cold_max": 0, "lightning_min": 0, "lightning_max": 0, "chaos_min": 0,
        "chaos_max": 0, "crit_chance_base": 5, "attack_rate_base": 1.5, "range": 11});
    let bases = json!([
        weapon,
        base("Grasping Ring", "Ring", None, &["ring", "default"]),
        base("Iron Boots", "Boots", None, &["boots", "default"]),
        base("Iron Cuffs", "Gloves", None, &["gloves", "default"]),
        base("Iron Crown", "Helmet", None, &["helmet", "default"]),
        base(
            "Iron Coat",
            "Body Armour",
            None,
            &["body_armour", "default"]
        ),
        base("Bone Wand", "Wand", None, &["wand", "default"]),
    ]);
    let tags = [
        "chronomancy",
        "marksman",
        "decay",
        "berserking",
        "destruction",
        "soul",
    ];
    let affixes = tags.map(|tag| affix(tag, "rune_influenced", "prefix", tag, &weights(tag)));
    let implicit = "{implicit}This item gains bonuses from Socketed Items as though it was Gloves";
    for (base, lines, expected) in [
        ("Iron Boots", "", &["chronomancy"][..]),
        ("Iron Cuffs", "", &["decay", "marksman"]),
        ("Iron Crown", "", &["berserking"]),
        ("Iron Coat", "", &["soul"]),
        ("Broadhead", "", &["destruction"]),
        ("Bone Wand", "", &["destruction"]),
        ("Grasping Ring", "", &[]),
        ("Grasping Ring", implicit, &["decay", "marksman"]),
    ] {
        let text = format!("Rarity: RARE\nDoom\n{base}\nImplicits: 1\n{lines}");
        let mut state = craft_build(Game::Poe2, &text)?;
        load_affix_data(&mut state, Game::Poe2, bases.clone(), json!(affixes))?;
        let mut found = ids(&state, AffixSource::RuneInfluenced)?;
        found.sort();
        assert_eq!(found, expected, "{base} {lines}");
        // The explicit pool does not list them.
        assert_eq!(ids(&state, AffixSource::Explicit)?, [""; 0]);
    }
    Ok(())
}

#[test]
fn a_rune_influenced_modifier_is_an_explicit_prefix_or_suffix() -> TestResult {
    let mut state = craft_build(Game::Poe2, "Rarity: RARE\nDoom\nIron Boots\nImplicits: 0")?;
    let bases = json!([base("Iron Boots", "Boots", None, &["boots", "default"])]);
    let affixes = json!([affix(
        "Time",
        "rune_influenced",
        "suffix",
        "+5 to Spirit",
        &weights("chronomancy")
    )]);
    load_affix_data(&mut state, Game::Poe2, bases, affixes)?;
    assert_eq!(sources(&state)?, [AffixSource::RuneInfluenced]);
    add(&mut state, "Time")?;
    let text = &raw(&state)?.text;
    assert!(
        text.ends_with("Implicits: 0\n{tags:attack}{suffix}+5 to Spirit"),
        "{text}"
    );
    Ok(())
}

#[test]
fn a_bloodmarked_modifier_is_a_fractured_suffix() -> TestResult {
    let mut state = craft_build(Game::Poe2, "Rarity: RARE\nDoom\nIron Boots\nImplicits: 0")?;
    let bases = json!([base("Iron Boots", "Boots", None, &["boots", "default"])]);
    let affixes = json!([affix(
        "Blood",
        "bloodmarked",
        "suffix",
        "+5 to Spirit",
        &weights("boots")
    )]);
    load_affix_data(&mut state, Game::Poe2, bases, affixes)?;
    assert_eq!(sources(&state)?, [AffixSource::Bloodmarked]);
    add(&mut state, "Blood")?;
    let text = &raw(&state)?.text;
    assert!(
        text.ends_with("Implicits: 0\n{tags:attack}{suffix}{fractured}+5 to Spirit"),
        "{text}"
    );
    Ok(())
}

#[test]
fn a_bloodmarked_modifier_whose_value_is_a_name_has_a_tier_for_each_name() -> TestResult {
    let mut state = craft_build(Game::Poe2, "Rarity: RARE\nDoom\nHeavy Belt\nImplicits: 0")?;
    let bases = json!([base("Heavy Belt", "Belt", None, &["belt", "default"])]);
    let affixes = json!([affix(
        "Legacy",
        "bloodmarked",
        "suffix",
        "Legacy of (1-3)",
        &weights("belt")
    )]);
    load_affix_data(&mut state, Game::Poe2, bases, affixes)?;
    let mut game_data = state
        .game_data(Game::Poe2)
        .cloned()
        .ok_or("missing game data")?;
    let mut bundle = serde_json::to_value(&game_data.data)?;
    bundle["mod_scalability"] =
        json!({"Legacy of #": [{"scalable": false, "formats": ["mages_legacy_index"]}]});
    bundle["stat_lookups"] = json!({"mages_legacy_index": {"1": "Amethyst", "3": "Bismuth"}});
    game_data.data = serde_json::from_value(bundle)?;
    state.load_game_data(game_data);

    assert_eq!(
        ids(&state, AffixSource::Bloodmarked)?,
        ["Legacy#1", "Legacy#3"]
    );
    assert!(add(&mut state, "Legacy#2").is_err());
    add(&mut state, "Legacy#3")?;
    let text = &raw(&state)?.text;
    assert!(
        text.ends_with("{tags:attack}{suffix}{fractured}Legacy of Bismuth"),
        "{text}"
    );
    Ok(())
}

#[test]
fn scourge_modifiers_keep_the_implicits_and_have_their_own_limits() -> TestResult {
    let mut state = helmet(Game::Poe1, RARE)?;
    for id in ["Up1", "Up2", "Down1"] {
        add(&mut state, id)?;
    }
    let text = raw(&state)?.text.clone();
    for part in [
        "\nCorrupted",
        "Implicits: 4",
        "+3 to Strength",
        "{tags:attack}{scourge}Up1 is the text",
        "{tags:attack}{scourge}Down1 is the text",
    ] {
        assert!(text.contains(part), "{part} in {text}");
    }
    for id in ["Up1", "Up3", "Down2"] {
        assert!(add(&mut state, id).is_err(), "{id}");
    }

    // A corruption replaces the implicit modifier and keeps the Scourge modifiers.
    add(&mut state, "Vaal")?;
    let text = &raw(&state)?.text;
    assert!(!text.contains("+3 to Strength"), "{text}");
    assert!(text.contains("Implicits: 4"), "{text}");
    assert!(text.contains("{scourge}Down1 is the text"), "{text}");

    let mut unique = helmet(Game::Poe1, &RARE.replace("RARE", "UNIQUE"))?;
    add(&mut unique, "Down1")?;
    add(&mut unique, "Down2")?;
    assert!(add(&mut unique, "Down3").is_err());
    Ok(())
}

#[test]
fn the_helmet_decides_how_many_glimpse_of_chaos_modifiers_fit() -> TestResult {
    let title = RARE
        .replace("RARE", "UNIQUE")
        .replace("Doom Veil", "Glimpse of Chaos");
    let poe1 = format!("{title}\nCan be modified while Corrupted");
    for (game, text, expected) in [
        (Game::Poe1, RARE, 2),
        (Game::Poe2, RARE, 2),
        (Game::Poe1, poe1.as_str(), 5),
        (Game::Poe2, title.as_str(), 8),
    ] {
        let mut state = helmet(game, text)?;
        assert!(sources(&state)?.contains(&AffixSource::GlimpseOfChaos));
        let added = CHAOS
            .chars()
            .filter(|name| add(&mut state, &format!("Chaos{name}")).is_ok())
            .count();
        assert_eq!(added, expected, "{game:?} {text}");
    }
    Ok(())
}
