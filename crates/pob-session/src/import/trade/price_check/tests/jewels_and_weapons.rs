//! Tests for jewels, grafts, caster and minion weapons, relics, cluster jewels, and cannons.

use pob_core::Game;
use serde_json::{Value, json};

use super::super::PriceCheck;
use super::{TestResult, check_text, check_with, on};

#[test]
fn jewels_abyss_jewels_and_grafts_keep_explicit_mods_with_totals() -> TestResult {
    let poe1_jewel = "Item Class: Jewels\nRarity: Rare\nGale Shard\nCrimson Jewel\n--------\n\
                      Item Level: 82\n--------\n7% increased maximum Life\n\
                      +9% to all Elemental Resistances";
    let check = check_text(Game::Poe1, poe1_jewel)?;
    assert_eq!(
        on(&check),
        [
            "Total elemental resistance",
            "7% increased maximum Life",
            "Not corrupted"
        ]
    );

    let abyss = "Item Class: Abyss Jewels\nRarity: Rare\nGale Eye\nSearching Eye Jewel\n--------\n\
                 Item Level: 82\n--------\n+38 to maximum Life\n\
                 +12% to Global Critical Strike Multiplier";
    let check = check_text(Game::Poe1, abyss)?;
    assert_eq!(
        on(&check),
        [
            "Total life",
            "+12% to Global Critical Strike Multiplier",
            "Not corrupted"
        ]
    );

    let graft = "Item Class: Grafts\nRarity: Rare\nGale Graft\nAegis Tulgraft\n--------\n\
                 Item Level: 82\n--------\n+5% to all Elemental Resistances (implicit)\n--------\n\
                 Skills used by this Graft have 20% increased Area of Effect";
    let check = check_text(Game::Poe1, graft)?;
    assert_eq!(
        on(&check),
        [
            "Total elemental resistance",
            "Skills used by this Graft have 20% increased Area of Effect",
            "Not corrupted"
        ]
    );

    let poe2_jewel = "Item Class: Jewels\nRarity: Rare\nGale Shard\nSapphire\n--------\n\
                      Item Level: 80\n--------\n+12 to Intelligence\n\
                      15% increased maximum Energy Shield\n15% increased Spell Damage";
    let check = check_text(Game::Poe2, poe2_jewel)?;
    assert_eq!(
        on(&check),
        [
            "Total intelligence",
            "15% increased maximum Energy Shield",
            "15% increased Spell Damage",
            "Not corrupted",
            "No quality"
        ]
    );
    Ok(())
}

#[test]
fn poe1_caster_weapons_keep_explicit_mods_and_drop_total_dps() -> TestResult {
    for (class, base) in [
        ("Wands", "Imbued Wand"),
        ("Sceptres", "Void Sceptre"),
        ("Staves", "Eclipse Staff"),
        ("Rune Daggers", "Demon Dagger"),
        ("Daggers", "Gutting Knife"),
    ] {
        let caster = format!(
            "Item Class: {class}\nRarity: Rare\nDoom Bite\n{base}\n--------\n\
             Physical Damage: 30-55\nAttacks per Second: 1.50\n--------\nItem Level: 84\n\
             --------\n+1 to Level of all Spell Skill Gems\n78% increased Spell Damage\n\
             25% increased Cast Speed"
        );
        let check = check_text(Game::Poe1, &caster)?;
        assert_eq!(
            on(&check),
            [
                "+1 to Level of all Spell Skill Gems",
                "78% increased Spell Damage",
                "25% increased Cast Speed",
                "Not corrupted"
            ],
            "{class}"
        );
    }

    // With a local attack damage mod, a wand, staff, or dagger stays an attack weapon.
    for (class, base) in [
        ("Wands", "Imbued Wand"),
        ("Staves", "Eclipse Staff"),
        ("Daggers", "Gutting Knife"),
    ] {
        let attack = format!(
            "Item Class: {class}\nRarity: Rare\nDoom Bite\n{base}\n--------\n\
             Physical Damage: 30-55\nElemental Damage: 60-120 (fire)\n\
             Attacks per Second: 1.50\n--------\nItem Level: 84\n--------\n\
             Adds 60 to 120 Fire Damage\n25% increased Cast Speed"
        );
        let check = check_text(Game::Poe1, &attack)?;
        assert_eq!(on(&check), ["Total DPS", "Not corrupted"], "{class}");
    }
    Ok(())
}

#[test]
fn poe2_caster_and_minion_weapons_and_foci_keep_explicit_mods_with_totals() -> TestResult {
    let sceptre = "Item Class: Sceptres\nRarity: Rare\nDoom Call\nRattling Sceptre\n--------\n\
                   Spirit: 185 (augmented)\n--------\nItem Level: 82\n--------\n\
                   +4 to Level of all Minion Skills\n\
                   Allies in your Presence deal 40% increased Damage";
    let check = check_text(Game::Poe2, sceptre)?;
    assert_eq!(
        on(&check),
        [
            "Spirit",
            "+4 to Level of all Minion Skills",
            "Allies in your Presence deal 40% increased Damage",
            "Not corrupted"
        ]
    );

    let focus = "Item Class: Foci\nRarity: Rare\nDoom Ward\nCrystal Focus\n--------\n\
                 Energy Shield: 260 (augmented)\n--------\nItem Level: 82\n--------\n\
                 +2 to Level of all Spell Skills\n75% increased Spell Damage";
    let check = check_text(Game::Poe2, focus)?;
    assert_eq!(
        on(&check),
        [
            "Energy shield",
            "+2 to Level of all Spell Skills",
            "75% increased Spell Damage",
            "Not corrupted"
        ]
    );

    let wand = "Item Class: Wands\nRarity: Rare\nDoom Bite\nWithered Wand\n--------\n\
                Item Level: 82\n--------\n+25 to Intelligence\n\
                +4 to Level of all Chaos Spell Skills\n95% increased Spell Damage";
    let check = check_text(Game::Poe2, wand)?;
    assert_eq!(
        on(&check),
        [
            "Total intelligence",
            "+4 to Level of all Chaos Spell Skills",
            "95% increased Spell Damage",
            "Not corrupted"
        ]
    );

    // A PoE 2 dagger stays an attack weapon.
    let dagger = "Item Class: Daggers\nRarity: Rare\nDoom Edge\nGlass Shank\n--------\n\
                  Physical Damage: 30-55\nAttacks per Second: 1.50\n--------\nItem Level: 80\n\
                  --------\n+25 to Intelligence\n25% increased Cast Speed";
    let check = check_text(Game::Poe2, dagger)?;
    assert_eq!(
        on(&check),
        ["Total DPS", "Total intelligence", "Not corrupted"]
    );
    Ok(())
}

#[test]
fn poe2_relics_search_by_base_and_leave_out_mods_in_base_search() -> TestResult {
    for class in ["Relics", "Small Relics"] {
        let text = format!(
            "Item Class: {class}\nRarity: Magic\nUrn Relic of Honour\n--------\n\
             Item Level: 80\n--------\n{{ Suffix Modifier \"of Honour\" (Tier: 1) }}\n\
             12(10-12)% increased maximum Honour"
        );
        let stats = check_text(Game::Poe2, &text)?;
        assert_eq!(stats.query()["type"], "Urn Relic", "{class}");
        assert_eq!(
            stats.query()["filters"]["type_filters"]["filters"]["category"]["option"],
            "sanctum.relic",
            "{class}"
        );
        assert_eq!(
            on(&stats),
            ["12% increased maximum Honour", "Not corrupted"],
            "{class}"
        );

        let base = check_with(Game::Poe2, &text, PriceCheck::of_base)?.ok_or("no base")?;
        assert_eq!(base.query()["type"], "Urn Relic", "{class}");
        assert_eq!(on(&base), ["Magic", "Not corrupted"], "{class}");
    }

    // PoE 1 relics still search by category in Stats.
    let poe1_relic = "Item Class: Relics\nRarity: Magic\nUrn Relic\n--------\n\
                      Item Level: 80\n--------\n8% increased Resolve Aegis";
    let check = check_text(Game::Poe1, poe1_relic)?;
    assert_eq!(check.query()["type"], Value::Null);
    Ok(())
}

#[test]
fn trarthan_cannon_searches_by_base_and_other_crossbows_exclude_it() -> TestResult {
    let cannon = "Item Class: Crossbows\nRarity: Rare\nDoom Mortar\nTrarthan Cannon\n--------\n\
                  Physical Damage: 200-400\nAttacks per Second: 1.50\n--------\nItem Level: 82\n\
                  --------\nCannot load or fire Ammunition (implicit)\n--------\n\
                  { Prefix Modifier \"Cruel\" (Tier: 1) }\n150(140-159)% increased Physical Damage";
    let stats = check_text(Game::Poe2, cannon)?;
    assert_eq!(stats.query()["type"], "Trarthan Cannon");
    assert_eq!(stats.query()["stats"].as_array().map(Vec::len), Some(1));
    assert!(
        stats
            .filters
            .iter()
            .all(|filter| filter.text != "Base: Trarthan Cannon")
    );
    // In Base item search, a Trarthan Cannon is still a weapon and keeps tier 1/2 mods.
    let base = check_with(Game::Poe2, cannon, PriceCheck::of_base)?.ok_or("no base")?;
    assert_eq!(base.query()["type"], "Trarthan Cannon");
    assert!(on(&base).contains(&"150% increased Physical Damage"));

    let crossbow = "Item Class: Crossbows\nRarity: Rare\nDoom Bolt\nSiege Crossbow\n--------\n\
                    Physical Damage: 200-400\nAttacks per Second: 1.50\n--------\nItem Level: 82\n\
                    --------\n150% increased Physical Damage";
    let check = check_text(Game::Poe2, crossbow)?;
    assert_eq!(check.query()["type"], Value::Null);
    assert_eq!(
        check.query()["stats"][1],
        json!({
            "type": "not",
            "filters": [{ "id": "implicit.stat_3663551379" }],
        })
    );
    Ok(())
}

#[test]
fn cluster_jewel_passive_bounds_jewel_socket_and_notables() -> TestResult {
    let cluster = |base: &str, passives: u32, socket: &str, mods: &str| {
        format!(
            "Item Class: Jewels\nRarity: Rare\nFulgent Scar\n{base}\n--------\n\
             Item Level: 84\n--------\nAdds {passives} Passive Skills (enchant)\n{socket}\
             --------\n{mods}"
        )
    };
    let notable_mods = "1 Added Passive Skill is Endbringer\n\
                        Added Small Passive Skills also grant: 5% increased Mana Regeneration Rate";
    for (base, passives, expected_value) in [
        ("Small Cluster Jewel", 2, json!({ "max": 2 })),
        ("Small Cluster Jewel", 3, json!({ "min": 3 })),
        ("Medium Cluster Jewel", 4, json!({ "max": 5 })),
        ("Medium Cluster Jewel", 5, json!({ "max": 5 })),
        ("Medium Cluster Jewel", 6, json!({ "min": 6 })),
        ("Large Cluster Jewel", 8, json!({ "max": 8 })),
        ("Large Cluster Jewel", 9, json!({ "max": 9 })),
        ("Large Cluster Jewel", 10, json!({ "min": 10 })),
        ("Large Cluster Jewel", 11, json!({ "min": 11 })),
        ("Large Cluster Jewel", 12, json!({ "min": 12 })),
    ] {
        let socket = if base == "Small Cluster Jewel" {
            ""
        } else {
            "1 Added Passive Skill is a Jewel Socket (enchant)\n"
        };
        let text = cluster(base, passives, socket, notable_mods);
        let check = check_text(Game::Poe1, &text)?;
        assert_eq!(
            on(&check),
            [
                format!("Adds {passives} Passive Skills").as_str(),
                "1 Added Passive Skill is Endbringer",
                "Not corrupted"
            ],
            "{base} {passives}"
        );
        assert_eq!(
            check.query()["stats"][0]["filters"][0],
            json!({ "id": "enchant.stat_3086156145", "value": expected_value }),
            "{base} {passives}"
        );
    }

    // Without notables, the small-passive mods are the value and stay on.
    let small_mods = "Added Small Passive Skills have 35% increased effect\n\
                      Added Small Passive Skills also grant: 5% increased Mana Regeneration Rate";
    let no_notables = cluster(
        "Large Cluster Jewel",
        12,
        "1 Added Passive Skill is a Jewel Socket (enchant)\n",
        small_mods,
    );
    let check = check_text(Game::Poe1, &no_notables)?;
    assert_eq!(
        on(&check),
        [
            "Adds 12 Passive Skills",
            "Added Small Passive Skills have 35% increased effect",
            "Added Small Passive Skills also grant: 5% increased Mana Regeneration Rate",
            "Not corrupted"
        ]
    );
    // In Base item search, the constant jewel socket enchant also stays off.
    let base = check_with(Game::Poe1, &no_notables, PriceCheck::of_base)?.ok_or("no base")?;
    assert!(!on(&base).contains(&"1 Added Passive Skill is a Jewel Socket"));
    Ok(())
}
