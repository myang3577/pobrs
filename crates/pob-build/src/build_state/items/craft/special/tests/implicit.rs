//! Unit tests for `PoE` 1 Add Implicit backend queries and edits.

use pob_core::Game;
use pob_poe1::item::ParsedItem;

use super::{load_game_data, poe1_data};
use crate::build_state::items::craft::tests::{TestResult, craft_build, raw};
use crate::{AddImplicitRequest, ImplicitSourceId};

#[test]
fn poe1_add_implicit_supports_eldritch_vestigial_and_custom() -> TestResult {
    // Eldritch on influenced rare helmet.
    let mut rare = craft_build(
        Game::Poe1,
        "Rarity: RARE\nMind Crown\nHubris Circlet\nSearing Exarch Item\nEater of Worlds Item\nImplicits: 1\n+5 to Intelligence",
    )?;
    load_game_data(&mut rare, Game::Poe1, poe1_data())?;
    let opts = rare.item_implicit_options(1)?;
    let ids: Vec<_> = opts.sources.iter().map(|s| s.id).collect();
    assert_eq!(
        ids,
        [
            ImplicitSourceId::Exarch,
            ImplicitSourceId::Eater,
            ImplicitSourceId::Custom
        ]
    );
    assert_eq!(opts.sources[0].groups[0].label, "+#% to Fire Resistance");
    assert_eq!(opts.sources[0].groups[0].mods.len(), 3);
    assert_eq!(opts.sources[0].groups[0].mods[0].id, "ExarchFire1");
    assert_eq!(opts.sources[0].groups[0].mods[1].id, "ExarchFire2");
    assert_eq!(opts.sources[0].groups[0].mods[2].id, "ExarchFireUnique1");

    rare.add_item_implicit(
        1,
        &AddImplicitRequest::Exarch {
            mod_id: "ExarchFire1".to_owned(),
        },
    )?;
    rare.add_item_implicit(
        1,
        &AddImplicitRequest::Exarch {
            mod_id: "ExarchFire2".to_owned(),
        },
    )?;
    let text = &raw(&rare)?.text;
    assert!(text.contains("{tags:fire}{exarch}+(13-15)% to Fire Resistance"));
    assert!(!text.contains("+(10-12)%"));

    rare.add_item_implicit(
        1,
        &AddImplicitRequest::Custom {
            text: "+10 to all Attributes".to_owned(),
        },
    )?;
    assert!(raw(&rare)?.text.contains("{custom}+10 to all Attributes"));
    assert!(raw(&rare)?.text.contains("Implicits: 3"));

    // Vestigial on core-drop unique helmet excludes own mods and replaces implicits.
    let mut unique = craft_build(
        Game::Poe1,
        "Rarity: UNIQUE\nCrown of Eyes\nHubris Circlet\nImplicits: 1\n+5 to Intelligence",
    )?;
    load_game_data(&mut unique, Game::Poe1, poe1_data())?;
    let u_opts = unique.item_implicit_options(1)?;
    assert_eq!(u_opts.sources[0].id, ImplicitSourceId::Vestigial);
    assert_eq!(u_opts.sources[0].groups.len(), 1);
    assert_eq!(
        u_opts.sources[0].groups[0].mods[0].id,
        "DivergentHelmetOther"
    );
    unique.add_item_implicit(
        1,
        &AddImplicitRequest::Vestigial {
            mod_id: "DivergentHelmetOther".to_owned(),
        },
    )?;
    let text = &raw(&unique)?.text;
    assert!(text.contains("Implicits: 1"));
    assert!(text.contains("{tags:attribute}{vestigial}+50 to Dexterity"));
    assert!(!text.contains("+5 to Intelligence"));

    // Boss-drop unique is not eligible for Vestigial.
    let mut boss = craft_build(
        Game::Poe1,
        "Rarity: UNIQUE\nBoss Helmet\nHubris Circlet\nImplicits: 0",
    )?;
    load_game_data(&mut boss, Game::Poe1, poe1_data())?;
    let b_opts = boss.item_implicit_options(1)?;
    assert_eq!(b_opts.sources.len(), 1);
    assert_eq!(b_opts.sources[0].id, ImplicitSourceId::Custom);
    Ok(())
}

/// An advanced-copied rare helmet with a base implicit group.
const ADVANCED_EXARCH_HELMET: &str = "Rarity: RARE\nMind Crown\nHubris Circlet\n\
    Searing Exarch Item\nImplicits: 1\n\
    { Implicit Modifier - Attribute }\n+5 to Intelligence (implicit)";

#[test]
fn eldritch_implicit_replaces_in_place_on_advanced_copied_item() -> TestResult {
    let explicit = "\n--------\n{ Prefix Modifier \"Virile\" - Life }\n+75 to maximum Life";
    for suffix in ["", explicit] {
        let mut state = craft_build(Game::Poe1, &format!("{ADVANCED_EXARCH_HELMET}{suffix}"))?;
        load_game_data(&mut state, Game::Poe1, poe1_data())?;
        for mod_id in ["ExarchFire1", "ExarchFire2"] {
            state.add_item_implicit(
                1,
                &AddImplicitRequest::Exarch {
                    mod_id: mod_id.to_owned(),
                },
            )?;
            state.item_implicit_options(1)?;
        }
        let text = &raw(&state)?.text;
        assert!(text.contains("{ Modifier }\n{tags:fire}{exarch}+(13-15)% to Fire Resistance"));
        assert!(text.contains("Implicits: 2"));
        assert!(!text.contains("+(10-12)%"));
        let parser = pob_poe1::mod_parser::ModParser::empty();
        let parsed = ParsedItem::parse(text, &parser);
        let implicits: Vec<_> = parsed
            .implicit_mods
            .iter()
            .map(|line| line.text.as_str())
            .collect();
        assert_eq!(
            implicits,
            ["+5 to Intelligence", "+(13-15)% to Fire Resistance"]
        );
        let explicits: Vec<_> = parsed
            .explicit_mods
            .iter()
            .map(|line| line.text.as_str())
            .collect();
        let expected: &[&str] = if suffix.is_empty() {
            &[]
        } else {
            &["+75 to maximum Life"]
        };
        assert_eq!(explicits, expected);
    }
    Ok(())
}
