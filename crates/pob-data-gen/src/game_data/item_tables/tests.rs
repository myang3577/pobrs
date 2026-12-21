use std::collections::BTreeMap;
use std::error::Error;

use pob_core::Game;
use serde_json::{Value, json};

use super::affixes::{Pools, SourceMod, item_affixes};
use super::craft_sources::{CraftInputs, craft_sources};
use super::melee_skills::{display_mods, melee_skills};
use super::planner_order::planner_mod_order;
use crate::game_data::GemDef;

type TestResult = Result<(), Box<dyn Error>>;

/// A rollable prefix with the fields of `changes`.
fn source_mod(changes: &Value) -> Result<SourceMod, serde_json::Error> {
    let mut module = json!({
        "type": "Prefix", "affix": "Hale", "lines": ["+1 to maximum Life"], "statOrder": [10],
        "level": 1, "group": "Life", "weightKey": ["default"], "weightVal": [1],
    });
    if let (Some(module), Some(changes)) = (module.as_object_mut(), changes.as_object()) {
        module.extend(changes.clone());
    }
    serde_json::from_value(module)
}

fn pools(entries: &[(&str, &str, Value)]) -> Result<Pools, serde_json::Error> {
    let mut pools = Pools::new();
    for (pool, id, changes) in entries {
        pools
            .entry((*pool).to_owned())
            .or_default()
            .insert((*id).to_owned(), source_mod(changes)?);
    }
    Ok(pools)
}

const POE1_POOLS: [&str; 18] = [
    "ModExplicit",
    "ModJewel",
    "ModJewelAbyss",
    "ModJewelCluster",
    "ModFlask",
    "ModTincture",
    "ModGraft",
    "ModJewelCharm",
    "ModCorrupted",
    "ModItemExclusive",
    "ModScourge",
    "ModEldritch",
    "ModVeiled",
    "BeastCraft",
    "ModDelve",
    "ModNecropolis",
    "ModSynthesis",
    "ModItem",
];

fn with_empty_pools(mut pools: Pools, names: &[&str]) -> Pools {
    for name in names {
        pools.entry((*name).to_owned()).or_default();
    }
    pools
}

fn poe1_inputs() -> Result<CraftInputs, toml::de::Error> {
    Ok(CraftInputs {
        essences: BTreeMap::new(),
        drop_only: Some(toml::from_str("delve = {}\nincursion = {}")?),
        emotions: BTreeMap::new(),
    })
}

/// The `(id, source)` of each affix.
fn ids_and_sources(affixes: &[Value]) -> Vec<(String, String)> {
    affixes
        .iter()
        .map(|affix| {
            let text = |key: &str| affix[key].as_str().unwrap_or_default().to_owned();
            (text("id"), text("source"))
        })
        .collect()
}

#[test]
fn poe1_pool_affixes_follow_the_upstream_source_rules() -> TestResult {
    let pools = with_empty_pools(
        pools(&[
            ("ModExplicit", "Life1", json!({})),
            ("ModExplicit", "Unrolled1", json!({ "weightVal": [0] })),
            (
                "ModExplicit",
                "Elevated1",
                json!({ "affix": "Elevated Hale", "weightVal": [0] }),
            ),
            ("ModJewel", "Life1", json!({})),
            ("ModJewel", "Delve1", json!({ "affix": "Subterranean" })),
            (
                "ModJewel",
                "JewelCorruption1",
                json!({ "type": "Corrupted" }),
            ),
            (
                "ModJewelAbyss",
                "AbyssCorruption1",
                json!({ "type": "Corrupted", "weightKey": ["abyss"] }),
            ),
            (
                "ModJewelCluster",
                "ClusterCorruption1",
                json!({ "type": "Corrupted" }),
            ),
            ("ModFlask", "NoText1", json!({ "lines": [] })),
            ("ModFlask", "Unique1", json!({ "type": "Unique" })),
        ])?,
        &POE1_POOLS,
    );
    let master = [source_mod(
        &json!({ "weightKey": [], "weightVal": [], "types": { "Ring": true, "Belt": false } }),
    )?];
    let sources = craft_sources(Game::Poe1, &pools, &poe1_inputs()?)?;
    let affixes = item_affixes(Game::Poe1, &pools, &master, &sources)?;
    let pairs = |list: &[(&str, &str)]| -> Vec<(String, String)> {
        list.iter()
            .map(|(id, source)| ((*id).to_owned(), (*source).to_owned()))
            .collect()
    };
    assert_eq!(
        ids_and_sources(&affixes),
        pairs(&[
            ("Elevated1", "explicit"),
            ("Life1", "explicit"),
            ("master_1", "master"),
            ("Delve1", "fossil"),
            ("JewelCorruption1", "corrupted"),
            ("jewel:Life1", "jewel"),
            ("AbyssCorruption1", "corrupted"),
        ])
    );
    assert_eq!(affixes[2]["allowed_types"], json!(["Ring"]));
    assert_eq!(affixes[6]["weight_keys"], json!(["abyss_jewel"]));
    // Lua writes integral numbers without a fraction.
    assert_eq!(serde_json::to_string(&affixes[1]["stat_order"])?, "[10]");
    Ok(())
}

#[test]
fn poe1_craft_sources_restrict_and_rename_their_modifiers() -> TestResult {
    let pools = with_empty_pools(
        pools(&[
            ("ModExplicit", "Essence1", json!({ "type": null })),
            ("ModExplicit", "Incursion1", json!({})),
            (
                "ModEldritch",
                "Eldritch1",
                json!({ "type": "Exarch", "group": "LifePinnaclePresence" }),
            ),
            (
                "ModNecropolis",
                "Necro1",
                json!({ "weightKey": ["necropolis_ring"] }),
            ),
        ])?,
        &POE1_POOLS,
    );
    let inputs = CraftInputs {
        essences: serde_json::from_value(json!({
            "Metadata/Items/Currency/EssenceGreed1": {
                "name": "Whispering Essence of Greed",
                "mods": { "Ring": "Essence1", "Amulet": "Essence1", "Belt": "Missing1" },
            },
        }))?,
        drop_only: Some(toml::from_str(
            "delve = {}\nincursion = { Incursion1 = [\"Gloves\"] }",
        )?),
        emotions: BTreeMap::new(),
    };
    let sources = craft_sources(Game::Poe1, &pools, &inputs)?;
    let affixes = item_affixes(Game::Poe1, &pools, &[], &sources)?;
    let by_id = |id: &str| affixes.iter().find(|affix| affix["id"] == id).cloned();
    let essence = by_id("EssenceGreed1:Essence1").ok_or("no essence affix")?;
    assert_eq!(essence["affix_type"], "suffix");
    assert_eq!(essence["affix_name"], "Whispering Essence of Greed");
    assert_eq!(essence["allowed_types"], json!(["Amulet", "Ring"]));
    assert_eq!(essence["weight_keys"], json!([]));
    let eldritch = by_id("Eldritch1").ok_or("no eldritch affix")?;
    assert_eq!(
        (&eldritch["group"], &eldritch["source"]),
        (&json!("Life"), &json!("eldritch"))
    );
    let necropolis = by_id("Necro1").ok_or("no necropolis affix")?;
    assert_eq!(necropolis["weight_keys"], json!(["ring"]));
    let incursion = by_id("incursion:Incursion1").ok_or("no incursion affix")?;
    assert_eq!(incursion["allowed_types"], json!(["Gloves"]));

    let unknown = CraftInputs {
        drop_only: Some(toml::from_str(
            "delve = { Unknown1 = [\"Ring\"] }\nincursion = {}",
        )?),
        ..inputs
    };
    assert!(craft_sources(Game::Poe1, &pools, &unknown).is_err());
    Ok(())
}

#[test]
fn poe2_affixes_mark_rune_influences_radius_lines_bloodmarked_and_emotions() -> TestResult {
    let pools = with_empty_pools(
        pools(&[
            (
                "ModItem",
                "Rune1",
                json!({ "weightKey": ["soul", "default"], "weightVal": [1, 0] }),
            ),
            (
                "ModJewel",
                "JewelRadiusLife1",
                json!({ "nodeType": 2, "lines": ["1% increased Life"] }),
            ),
            (
                "ModVeiled",
                "Desecrated1",
                json!({ "modTags": ["ulaman_mod"] }),
            ),
            ("ModVeiled", "Veiled1", json!({})),
            ("ModBloodmarked", "Bloodmarked1", json!({})),
        ])?,
        &[
            "ModItem",
            "ModJewel",
            "ModFlask",
            "ModCharm",
            "ModAssassinCoin",
            "ModItemExclusive",
            "ModCorrupted",
            "ModVeiled",
            "ModBloodmarked",
        ],
    );
    let inputs = CraftInputs {
        essences: BTreeMap::new(),
        drop_only: None,
        emotions: serde_json::from_value(json!({
            "Metadata/Items/Currency/DistilledIre": {
                "name": "Distilled Ire", "radiusJewel": true,
                "mods": { "Ruby": { "Prefix": "JewelRadiusLife1" } },
            },
        }))?,
    };
    let sources = craft_sources(Game::Poe2, &pools, &inputs)?;
    let affixes = item_affixes(Game::Poe2, &pools, &[], &sources)?;
    let notable = json!(["Notable Passive Skills in Radius also grant 1% increased Life"]);
    assert_eq!(affixes[0]["source"], "rune_influenced");
    assert_eq!(affixes[1]["lines"], notable);
    assert_eq!(
        ids_and_sources(&affixes)[2..],
        [
            ("Desecrated1".to_owned(), "desecrated".to_owned()),
            ("Bloodmarked1".to_owned(), "bloodmarked".to_owned()),
            (
                "DistilledIre:Ruby:JewelRadiusLife1".to_owned(),
                "emotion".to_owned()
            ),
        ]
    );
    assert_eq!(affixes[4]["lines"], notable);
    assert_eq!(affixes[4]["allowed_types"], json!(["Time-Lost Ruby"]));
    Ok(())
}

#[test]
fn planner_order_keeps_the_lowest_order_of_each_line() -> TestResult {
    let mods = pools(&[
        (
            "ModItemExclusive",
            "A",
            json!({ "lines": ["+10 to Life"], "statOrder": [7] }),
        ),
        (
            "ModItemExclusive",
            "B",
            json!({ "lines": ["+12 to Life", "+10 to Life"], "statOrder": [9, 3] }),
        ),
    ])?;
    let order = planner_mod_order(&mods["ModItemExclusive"])?;
    assert_eq!(
        order,
        json!({
            "exact": { "+10 to life": 3, "+12 to life": 9 },
            "normalised": { "+# to life": 3 },
        })
    );
    let missing = pools(&[("ModItemExclusive", "C", json!({ "statOrder": [] }))])?;
    assert!(planner_mod_order(&missing["ModItemExclusive"]).is_err());
    Ok(())
}

fn gem(id: &str, game_id: &str, effect: &str) -> Result<GemDef, serde_json::Error> {
    serde_json::from_value(json!({
        "id": id, "name": id, "game_id": game_id, "granted_effect_id": effect,
        "additional_granted_effect_ids": [], "granted_effect_display_order": [], "tags": [],
        "tag_string": "", "req_str": 0, "req_dex": 0, "req_int": 0, "natural_max_level": 20,
        "is_support": false, "is_lineage": false, "listing": "listed",
    }))
}

#[test]
fn melee_skills_resolve_gems_in_id_order() -> TestResult {
    let gems = [
        gem("Metadata/B", "Metadata/Items/Gems/Strike", "MeleeStrikeB")?,
        gem("Metadata/A", "Metadata/Items/Gems/Strike", "MeleeStrikeA")?,
    ];
    let raw = serde_json::from_value(json!({
        "One Hand Mace": { "Shield": ["Metadata/Items/Gems/Strike", "Metadata/Items/Gems/Missing"] },
    }))?;
    assert_eq!(
        serde_json::to_value(melee_skills(&gems, &raw)?)?,
        json!({ "One Hand Mace": { "Shield": ["MeleeStrikeA"] } })
    );
    assert!(melee_skills(&gems, &BTreeMap::new()).is_err());

    let display = serde_json::from_value(json!({
        "Shield": { "Grants Skill: Raise Shield": { "gameId": "Metadata/Items/Gems/Strike", "offHandOnly": true } },
    }))?;
    assert_eq!(
        serde_json::to_value(display_mods(&gems, &display)?)?,
        json!({ "Shield": { "grants skill: raise shield": { "skill_id": "MeleeStrikeA", "off_hand_only": true } } })
    );
    let missing = serde_json::from_value(json!({
        "Shield": { "Grants Skill: Parry": { "gameId": "Metadata/Items/Gems/Parry", "offHandOnly": false } },
    }))?;
    assert!(display_mods(&gems, &missing).is_err());
    Ok(())
}
