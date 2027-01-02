//! Tests for item states (corrupted, mirrored, split), invitations, idols, gem sockets, and
//! quality above 20%.

use pob_core::Game;
use serde_json::{Value, json};

use super::super::{PriceCheck, PriceItemKind};
use super::{TestResult, check_text, check_with, on};

#[test]
fn invitations_search_by_type_only_and_unidentified_idols_drop_item_level() -> TestResult {
    let rare_inv = "Item Class: Misc Map Items\nRarity: Rare\nDire Trial\n\
                    Maven's Invitation: The Feared\n--------\nItem Level: 85\n--------\n\
                    Monsters have 20% increased Attack Speed\n\
                    Monsters have 30% increased Life";
    let unid_inv = "Item Class: Misc Map Items\nRarity: Rare\n\
                    Maven's Invitation: The Feared\n--------\nItem Level: 85\n--------\n\
                    Unidentified";
    let magic_inv = "Item Class: Misc Map Items\nRarity: Magic\n\
                     Fleet Screaming Invitation of Bloodlines\n--------\nItem Level: 85\n--------\n\
                     Monsters have 20% increased Attack Speed";
    let magic_maven_inv = "Item Class: Misc Map Items\nRarity: Magic\n\
                           Fleet Maven's Invitation: The Feared of Miring\n--------\n\
                           Item Level: 85\n--------\n\
                           Monsters have 20% increased Attack Speed";
    for (text, expected_type) in [
        (rare_inv, "Maven's Invitation: The Feared"),
        (unid_inv, "Maven's Invitation: The Feared"),
        (magic_inv, "Screaming Invitation"),
        (magic_maven_inv, "Maven's Invitation: The Feared"),
    ] {
        let check = check_text(Game::Poe1, text)?;
        assert_eq!(check.kind, PriceItemKind::Named);
        assert!(on(&check).is_empty(), "{:?}", check.filters);
        assert_eq!(
            check.query(),
            json!({
                "status": { "option": "securable" },
                "stats": [{ "type": "and", "filters": [] }],
                "type": expected_type,
            })
        );
    }

    let idol = "Item Class: Idols\nRarity: Rare\nMinor Idol\n--------\n\
                Item Level: 85\n--------\nUnidentified";
    let check = check_text(Game::Poe1, idol)?;
    assert_eq!(on(&check), ["Not corrupted"]);
    assert_eq!(
        check.query()["filters"]["misc_filters"]["filters"]["ilvl"],
        Value::Null
    );
    Ok(())
}

#[test]
fn poe2_gem_sockets_from_three_and_quality_above_twenty_start_on() -> TestResult {
    let gem = |sockets: &str| {
        format!(
            "Item Class: Skill Gems\nRarity: Gem\nSpark\n--------\nSpell\nLevel: 20\n\
             Quality: +20% (augmented)\n--------\nSockets: {sockets}"
        )
    };
    let two = check_text(Game::Poe2, &gem("G G"))?;
    assert!(!on(&two).contains(&"Sockets"));
    for sockets in ["G G G", "G G G G G"] {
        let check = check_text(Game::Poe2, &gem(sockets))?;
        assert!(on(&check).contains(&"Sockets"), "{sockets}");
    }

    for (game, class, rarity, names, expected_on) in [
        (Game::Poe1, "Body Armours", "Normal", "Vaal Regalia", true),
        (
            Game::Poe2,
            "Body Armours",
            "Normal",
            "Soldier Cuirass",
            true,
        ),
        (Game::Poe1, "Utility Flasks", "Magic", "Quartz Flask", true),
        (
            Game::Poe2,
            "Life Flasks",
            "Magic",
            "Ultimate Life Flask",
            true,
        ),
        (Game::Poe1, "Tinctures", "Magic", "Prismatic Tincture", true),
        (
            Game::Poe1,
            "Body Armours",
            "Rare",
            "Gale Shell\nVaal Regalia",
            false,
        ),
    ] {
        let text = format!(
            "Item Class: {class}\nRarity: {rarity}\n{names}\n--------\n\
             Quality: +28% (augmented)\n--------\nItem Level: 82\n--------\n+50 to maximum Life"
        );
        let check = check_text(game, &text)?;
        assert_eq!(
            on(&check).contains(&"Quality"),
            expected_on,
            "{game} {class} {rarity}"
        );
    }
    Ok(())
}

#[test]
fn corrupted_magic_jewels_and_corrupted_or_mirrored_bases_keep_their_state() -> TestResult {
    for (game, class, base) in [
        (Game::Poe1, "Jewels", "Crimson Jewel"),
        (Game::Poe1, "Abyss Jewels", "Searching Eye Jewel"),
        (Game::Poe2, "Jewels", "Sapphire"),
    ] {
        let corrupted = format!(
            "Item Class: {class}\nRarity: Magic\n{base}\n--------\nItem Level: 80\n--------\n\
             +12 to Intelligence\n--------\nCorrupted"
        );
        let check = check_text(game, &corrupted)?;
        assert!(on(&check).contains(&"Corrupted"), "{game} {class}");
        assert_eq!(
            check.query()["filters"]["misc_filters"]["filters"]["corrupted"],
            json!({ "option": "true" }),
            "{game} {class}"
        );

        // Uncorrupted magic jewels keep Not corrupted off.
        let uncorrupted = format!(
            "Item Class: {class}\nRarity: Magic\n{base}\n--------\nItem Level: 80\n--------\n\
             +12 to Intelligence"
        );
        let check = check_text(game, &uncorrupted)?;
        assert!(!on(&check).contains(&"Not corrupted"), "{game} {class}");
    }

    for game in [Game::Poe1, Game::Poe2] {
        for (rarity, extra, state) in [
            ("Normal", "", "Corrupted"),
            ("Rare", "Unidentified\n--------\n", "Corrupted"),
            ("Normal", "", "Mirrored"),
            ("Rare", "Unidentified\n--------\n", "Mirrored"),
        ] {
            let text = format!(
                "Item Class: Rings\nRarity: {rarity}\nRuby Ring\n--------\nItem Level: 84\n\
                 --------\n{extra}{state}"
            );
            let check = check_text(game, &text)?;
            assert!(on(&check).contains(&state), "{game} {rarity} {state}");
        }
    }
    Ok(())
}

#[test]
fn non_mirrored_items_and_unsplit_bases_leave_out_mirrored_and_split() -> TestResult {
    fn misc_of(game: Game, text: &str) -> Result<Value, Box<dyn std::error::Error>> {
        Ok(check_text(game, text)?.query()["filters"]["misc_filters"]["filters"].clone())
    }
    for game in [Game::Poe1, Game::Poe2] {
        let normal = "Item Class: Rings\nRarity: Normal\nRuby Ring\n--------\nItem Level: 84";
        let misc = misc_of(game, normal)?;
        assert_eq!(misc["mirrored"], json!({ "option": "false" }), "{game}");
        assert_eq!(
            misc["split"],
            if game == Game::Poe1 {
                json!({ "option": "false" })
            } else {
                Value::Null
            },
            "{game}"
        );

        let rare = "Item Class: Rings\nRarity: Rare\nGale Loop\nRuby Ring\n--------\n\
                    Item Level: 84\n--------\n+50 to maximum Life";
        let misc = misc_of(game, rare)?;
        assert_eq!(misc["mirrored"], json!({ "option": "false" }), "{game}");
        assert_eq!(misc["split"], Value::Null, "{game}");

        let mirrored = format!("{rare}\n--------\nMirrored");
        assert_eq!(misc_of(game, &mirrored)?["mirrored"], Value::Null, "{game}");
    }

    let split_base = "Item Class: Rings\nRarity: Normal\nRuby Ring\n--------\nItem Level: 84\n\
                      --------\nSplit";
    assert_eq!(misc_of(Game::Poe1, split_base)?["split"], Value::Null);

    // Base item search of an unsplit PoE 1 ring leaves out split bases.
    let craftable = "Item Class: Rings\nRarity: Magic\nRuby Ring\n--------\nItem Level: 84\n\
                     --------\n+50 to maximum Life";
    let base = check_with(Game::Poe1, craftable, PriceCheck::of_base)?.ok_or("no base")?;
    assert_eq!(
        base.query()["filters"]["misc_filters"]["filters"]["split"],
        json!({ "option": "false" })
    );
    Ok(())
}

#[test]
fn blueprints_logbooks_and_contracts_filter_corrupted_and_split() -> TestResult {
    let blueprint = "Item Class: Blueprints\nRarity: Normal\nBlueprint: Bunker\n--------\n\
                     Area Level: 83\nWings Revealed: 1/4\n--------\nItem Level: 83";
    let mut check = check_text(Game::Poe1, blueprint)?;
    assert!(on(&check).contains(&"Not corrupted"));
    let misc = &check.query()["filters"]["misc_filters"]["filters"];
    assert_eq!(misc["corrupted"], json!({ "option": "false" }));
    assert_eq!(misc["split"], json!({ "option": "false" }));
    assert_eq!(misc["mirrored"], json!({ "option": "false" }));
    // The user can switch Not corrupted off.
    let filter = check
        .filters
        .iter_mut()
        .find(|filter| filter.text == "Not corrupted")
        .ok_or("no Not corrupted")?;
    assert!(filter.is_fact);
    filter.on = false;
    assert_eq!(
        check.query()["filters"]["misc_filters"]["filters"]["corrupted"],
        Value::Null
    );

    let split_bp = format!("{blueprint}\n--------\nSplit");
    let check = check_text(Game::Poe1, &split_bp)?;
    assert_eq!(
        check.query()["filters"]["misc_filters"]["filters"]["split"],
        Value::Null
    );

    let logbook = "Item Class: Expedition Logbooks\nRarity: Normal\nExpedition Logbook\n--------\n\
                   Area Level: 83\n--------\nItem Level: 83";
    let contract = "Item Class: Contracts\nRarity: Normal\nContract: Bunker\n--------\n\
                    Area Level: 83\nRequires Lockpicking (Level 5)\n--------\nItem Level: 83";
    for text in [logbook, contract] {
        let check = check_text(Game::Poe1, text)?;
        assert!(on(&check).contains(&"Not corrupted"), "{text}");
        assert_eq!(
            check.query()["filters"]["misc_filters"]["filters"]["corrupted"],
            json!({ "option": "false" }),
            "{text}"
        );
    }
    Ok(())
}
