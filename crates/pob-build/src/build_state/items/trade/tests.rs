//! Weighted trade searches and listing ratings with the calculations of a small build.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use pob_core::Game;
use pob_data_gen::constants::GameConstants;
use pob_fixtures::item_base;
use serde_json::{Value, json};

use super::*;
use crate::build_state::passive::cluster_tests::{CLUSTER_XML, cluster_data};
use crate::evaluate::active_spec;
use crate::tests::edit::state_with;
use crate::tests::game_data;
use crate::{BuildError, BuildState, CancelToken};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const LIFE: &str = "explicit.stat_3299347043";
const STRENGTH: &str = "explicit.stat_4080418644";
const MANA: &str = "explicit.stat_1050105434";
const PEARL: &str = "explicit.stat_4089743927|1|1";

fn helmet(life: u32) -> String {
    format!("Rarity: RARE\nOld Helm\nIron Hat\nQuality: 10\nImplicits: 0\n+{life} to maximum Life")
}

/// A level 50 Marauder with a helmet of 30 life, and the bases Iron Hat and Gold Ring.
fn build() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = state_with(&format!(
        "<PathOfBuilding><Build level=\"50\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree>\
         <Items activeItemSet=\"1\"><Item id=\"1\">{}</Item>\
         <ItemSet id=\"1\"><Slot name=\"Helmet\" itemId=\"1\"/></ItemSet></Items></PathOfBuilding>",
        helmet(30)
    ))?;
    let mut data = game_data(Game::Poe1)?;
    let mut iron_hat = item_base("Iron Hat", "Helmet", &["helmet", "armour", "default"]);
    iron_hat["armour"] = json!({
        "armour_min": 0, "armour_max": 0, "evasion_min": 0, "evasion_max": 0,
        "energy_shield_min": 0, "energy_shield_max": 0, "ward_min": 0, "ward_max": 0,
        "block_chance": 0, "movement_penalty": 0
    });
    let mut bundle = serde_json::to_value(&data.data)?;
    bundle["bases"] = json!([
        iron_hat,
        item_base("Gold Ring", "Ring", &["ring", "default"]),
        item_base("Prismatic Ring", "Ring", &["ring", "default"])
    ]);
    data.data = serde_json::from_value(bundle)?;
    state.load_game_data(data);
    Ok(state)
}

fn query_mod(trade_id: &str, text: &str, ranges: &[(&str, [f64; 2])]) -> Value {
    let ranges: BTreeMap<&str, [f64; 2]> = ranges.iter().copied().collect();
    json!({ "trade_id": trade_id, "text": text, "ranges": ranges })
}

/// Trade data with life, strength, and mana mods of helmets, a ring mod, and the life mod
/// again as a corrupted implicit with another range.
fn trade_data() -> Result<Arc<TradeData>, serde_json::Error> {
    let data = json!({
        "game": "poe1",
        "upstream_commit": "test",
        "query_mods": {
            "Explicit": {
                "1_Life": query_mod(LIFE, "+# to maximum Life", &[("Helmet", [10.0, 49.0])]),
                "2_Strength": query_mod(STRENGTH, "+# to Strength", &[("Helmet", [10.0, 20.0])]),
                "3_Mana": query_mod(MANA, "+# to maximum Mana", &[("Helmet", [10.0, 20.0])]),
                "4_Ring": query_mod("explicit.stat_1", "+# to maximum Life", &[("Ring", [10.0, 20.0])]),
            },
            "Corrupted": {
                "1_Life": query_mod(LIFE, "+# to maximum Life", &[("Helmet", [1000.0, 1000.0])]),
            },
            "PearlOfTsoatha": {
                "1_001": query_mod(PEARL, "+# to maximum Life", &[("Ring", [1.0, 1.0])]),
            },
        },
        "pseudo_stats": [],
        "stats": [],
        "wordings": [],
        "currency_names": {},
    });
    Ok(Arc::new(serde_json::from_value(data)?))
}

fn life_weights() -> Vec<TradeStatWeight> {
    vec![TradeStatWeight {
        stat: "Life".to_owned(),
        weight: 1.0,
    }]
}

fn life_query(state: &BuildState, slot: &str) -> Result<TradeQuery, BuildError> {
    let options = TradeQueryOptions {
        stat_weights: life_weights(),
        ..TradeQueryOptions::default()
    };
    let snapshot = state.trade_query_snapshot(
        trade_data().map_err(|error| BuildError::GameData(error.to_string()))?,
        TradeTarget::Slot(TradeSlot::Slot(slot.to_owned())),
        options,
    )?;
    snapshot.compute(&CancelToken::new())
}

#[test]
fn weighs_each_mod_by_the_change_of_the_weighted_stats() -> TestResult {
    let state = build()?;
    let found = life_query(&state, "Helmet")?;
    let ids: Vec<&str> = found
        .weights
        .iter()
        .map(|weight| weight.trade_id.as_str())
        .collect();
    // Mana does not raise life, and the ring mod does not roll on helmets.
    assert_eq!(ids, [LIFE, STRENGTH]);
    let (life, strength) = (&found.weights[0], &found.weights[1]);
    // The tested life is 30 of the range 10 to 49, so one point weighs 1/30 of the change.
    assert!((life.weight * 30.0 - life.mean_stat_diff).abs() < 1e-9);
    assert!(life.weight > strength.weight && strength.weight > 0.0);
    // The helmet in the slot has the same 30 life as the tested mod.
    assert!((found.min_weight - life.mean_stat_diff * 0.5).abs() < 1e-9);
    assert_eq!(
        found.query["filters"]["type_filters"]["filters"]["category"]["option"],
        "armour.helmet"
    );
    let filters = &found.query["stats"][0]["filters"];
    assert_eq!(filters[0]["id"], LIFE);
    assert_eq!(filters[1]["id"], "pseudo.pseudo_total_strength");
    assert_eq!(
        found.query["stats"][0]["value"]["min"],
        json!(found.min_weight)
    );
    Ok(())
}

#[test]
fn reports_slots_without_a_trade_category_and_canceled_searches() -> TestResult {
    let state = build()?;
    assert!(matches!(
        life_query(&state, "Graft 1"),
        Err(BuildError::InvalidInput(_))
    ));
    let snapshot = state.trade_query_snapshot(
        trade_data()?,
        TradeTarget::Slot(TradeSlot::Slot("Helmet".to_owned())),
        TradeQueryOptions::default(),
    )?;
    let cancel = CancelToken::new();
    cancel.cancel();
    assert!(matches!(
        snapshot.compute(&cancel),
        Err(BuildError::Canceled)
    ));
    let poe2 = Arc::new(TradeData {
        game: Game::Poe2,
        ..(*trade_data()?).clone()
    });
    let socket = TradeTarget::Slot(TradeSlot::Socket(1));
    let mismatch = state.trade_query_snapshot(poe2, socket, TradeQueryOptions::default());
    assert!(matches!(mismatch, Err(BuildError::GameMismatch { .. })));
    Ok(())
}

#[test]
fn a_unique_search_weighs_the_mods_of_the_unique_in_its_place() -> TestResult {
    let state = build()?;
    let options = TradeQueryOptions {
        stat_weights: life_weights(),
        ..TradeQueryOptions::default()
    };
    let target = TradeTarget::Unique(TradeUnique::PearlOfTsoatha);
    let found = state
        .trade_query_snapshot(trade_data()?, target, options)?
        .compute(&CancelToken::new())?;
    let ids: Vec<&str> = found.weights.iter().map(|w| w.trade_id.as_str()).collect();
    assert_eq!(ids, [PEARL]);
    assert_eq!(found.query["name"], "Pearl of Tsoatha");
    assert!(found.query.get("type").is_none());
    assert!(found.query["filters"].get("type_filters").is_none());
    // Watcher's Eye needs an allocated jewel socket, which the build does not have.
    let eye = TradeTarget::Unique(TradeUnique::WatchersEye);
    let snapshot = state.trade_query_snapshot(trade_data()?, eye, TradeQueryOptions::default())?;
    assert!(matches!(
        snapshot.compute(&CancelToken::new()),
        Err(BuildError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn rates_listings_that_fit_the_slot_with_normal_quality() -> TestResult {
    let state = build()?;
    let ring = "Rarity: RARE\nBand\nGold Ring\nImplicits: 0\n+90 to maximum Life".to_owned();
    let corrupted = format!("{}\nCorrupted", helmet(60));
    let texts = vec![helmet(60), helmet(30), ring, corrupted];
    let snapshot = state.trade_listing_snapshot(
        TradeTarget::Slot(TradeSlot::Slot("Helmet".to_owned())),
        life_weights(),
        TradeResultMods::default(),
        texts,
    )?;
    let ratings = snapshot.compute(&CancelToken::new())?;
    let [Some(better), Some(same), None, Some(corrupted)] = ratings.as_slice() else {
        return Err(format!("{ratings:?}").into());
    };
    assert!(better.weight > 1.0);
    assert!((same.weight - 1.0).abs() < 1e-9);
    assert!(score_percent(&better.changes).is_some_and(|score| score > 0.0));
    assert_eq!(score_percent(&same.changes), Some(0.0));
    assert!(better.item_text.contains("\nQuality: 20\n"));
    assert!(corrupted.item_text.contains("\nQuality: 10\n"));
    Ok(())
}

#[test]
fn a_rating_has_the_base_that_the_text_of_a_magic_item_names() -> TestResult {
    let state = build()?;
    let magic = "Rarity: MAGIC\nHale Iron Hat of the Brute\nImplicits: 0\n+9 to maximum Life";
    let snapshot = state.trade_listing_snapshot(
        TradeTarget::Slot(TradeSlot::Slot("Helmet".to_owned())),
        life_weights(),
        TradeResultMods::default(),
        vec![magic.to_owned()],
    )?;
    let ratings = snapshot.compute(&CancelToken::new())?;
    let [Some(rating)] = ratings.as_slice() else {
        return Err(format!("{ratings:?}").into());
    };
    assert_eq!(rating.base.name, "Iron Hat");
    assert_eq!(rating.base.item_type, "Helmet");
    assert_eq!(rating.base.default_slot.as_deref(), Some("Helmet"));
    Ok(())
}

#[test]
fn the_committed_trade_data_loads_for_both_games() -> TestResult {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    for game in [Game::Poe1, Game::Poe2] {
        let data = TradeData::load_from_dir(game, &dir)?;
        let helmet_life = data.group("Explicit").any(|(_, query_mod)| {
            query_mod.trade_id == LIFE && query_mod.ranges.contains_key("Helmet")
        });
        assert!(helmet_life, "{game:?}");
        assert_ne!(data.pseudo_stats.len(), 0);
        assert_ne!(data.currency_names.len(), 0);
    }
    assert!(matches!(
        TradeData::load_from_dir(Game::Poe1, Path::new("missing")),
        Err(BuildError::GameData(_))
    ));
    Ok(())
}

#[test]
fn a_listing_goes_into_the_slot_of_its_search_in_one_edit() -> TestResult {
    let mut state = build()?;
    let target = TradeTarget::Slot(TradeSlot::Slot("Helmet".to_owned()));
    let id = state.add_trade_item(&helmet(60), &target)?;
    let doc = state.active_build_ref()?;
    assert!(
        doc.items
            .iter()
            .any(|item| item.id == id && item.text.contains("+60"))
    );
    let set = crate::build_state::items::active_item_set_ref(doc).ok_or("no item set")?;
    let helmet_slot = set.slots.iter().find(|slot| slot.name == "Helmet");
    assert_eq!(helmet_slot.map(|slot| slot.item_id), Some(id));
    state.undo()?;
    assert!(
        state
            .active_build_ref()?
            .items
            .iter()
            .all(|item| item.id != id)
    );
    Ok(())
}

/// The build of [`CLUSTER_XML`] with a Medium Cluster Jewel in the cluster jewel data, and the
/// large expansion socket 2491 allocated and holding a jewel when `occupied`.
fn cluster_build(occupied: bool) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut data = cluster_data()?;
    data.data.cluster_jewels =
        serde_json::from_value(json!([pob_fixtures::cluster_jewel(json!(
            {"base_name": "Medium Cluster Jewel", "size": "Medium", "min_nodes": 4, "max_nodes": 6,
             "max_notables": 2, "max_sockets": 1, "skills": []}
        ))]))?;
    let mut state = BuildState::new();
    state.load_game_data(data);
    let xml = if occupied {
        CLUSTER_XML.to_owned()
    } else {
        CLUSTER_XML.replace(
            "<Sockets><Socket nodeId=\"2491\" itemId=\"1\"/></Sockets>",
            "",
        )
    };
    state.import_build(&xml)?;
    Ok(state)
}

const MEGALOMANIAC: &str = "Rarity: UNIQUE\nMegalomaniac\nMedium Cluster Jewel\nImplicits: 0\n\
    Adds 4 Passive Skills\n1 Added Passive Skill is Dread March";

fn socket_item(state: &BuildState, node: u32) -> Result<Option<u32>, Box<dyn std::error::Error>> {
    let spec = active_spec(state.active_build_ref()?).ok_or("no tree spec")?;
    Ok(spec.sockets.get(&node).copied())
}

#[test]
fn a_poe1_megalomaniac_goes_only_into_a_free_expansion_socket() -> TestResult {
    let target = TradeTarget::Unique(TradeUnique::Megalomaniac);
    // The jewel in the first socket stays, and the Megalomaniac is only added.
    let mut state = cluster_build(true)?;
    let id = state.add_trade_item(MEGALOMANIAC, &target)?;
    assert_eq!(socket_item(&state, 2491)?, Some(1));
    let spec = active_spec(state.active_build_ref()?).ok_or("no tree spec")?;
    assert!(spec.sockets.values().all(|item| *item != id));
    assert!(
        state
            .active_build_ref()?
            .items
            .iter()
            .any(|item| item.id == id)
    );
    // A free large socket takes the medium jewel.
    let mut state = cluster_build(false)?;
    let id = state.add_trade_item(MEGALOMANIAC, &target)?;
    assert_eq!(socket_item(&state, 2491)?, Some(id));
    Ok(())
}

#[test]
fn the_category_of_a_magic_item_has_its_resolved_base() -> TestResult {
    let state = build()?;
    let category = state
        .trade_item_category(
            "Rarity: MAGIC\nGold Ring of Fire\n+10 to maximum Life",
            None,
        )
        .ok_or("no category")?;
    assert_eq!(category.base, "Gold Ring");
    assert_eq!(category.label, "Ring");
    Ok(())
}

#[test]
fn a_listing_rating_is_at_most_the_max_stat_increase_of_the_game_data() -> TestResult {
    let mut state = build()?;
    let mut data = game_data(Game::Poe1)?;
    let GameConstants::Poe1(constants) = &mut data.constants else {
        return Err("the test data is not PoE 1 data".into());
    };
    constants.misc.max_stat_increase = 1.0;
    data.data = state
        .game_data(Game::Poe1)
        .ok_or("no game data")?
        .data
        .clone();
    state.load_game_data(data);
    let snapshot = state.trade_listing_snapshot(
        TradeTarget::Slot(TradeSlot::Slot("Helmet".to_owned())),
        life_weights(),
        TradeResultMods::default(),
        vec![helmet(60)],
    )?;
    let ratings = snapshot.compute(&CancelToken::new())?;
    let [Some(better)] = ratings.as_slice() else {
        return Err(format!("{ratings:?}").into());
    };
    // Without the cap, the helmet with more life rates above 1.
    assert!((better.weight - 1.0).abs() < 1e-9, "{better:?}");
    assert_eq!(score_percent(&better.changes), Some(0.0));
    Ok(())
}

fn poe2_weapon_jewel_build() -> Result<(BuildState, Arc<TradeData>), Box<dyn std::error::Error>> {
    let weapon = "Rarity: RARE\nTest Weapon\nWooden Club\nSockets: J";
    let shield = "Rarity: RARE\nTest Shield\nSplintered Tower Shield\n50% increased Damage";
    let mut state = BuildState::new();
    let mut data = game_data(Game::Poe2)?;
    let mut club = item_base(
        "Wooden Club",
        "One Hand Mace",
        &["mace", "onehand", "default"],
    );
    club["weapon"] = json!({
        "phys_min": 6.0, "phys_max": 10.0, "fire_min": 0.0, "fire_max": 0.0,
        "cold_min": 0.0, "cold_max": 0.0, "lightning_min": 0.0, "lightning_max": 0.0,
        "chaos_min": 0.0, "chaos_max": 0.0, "crit_chance_base": 5.0,
        "attack_rate_base": 1.4, "range": 11.0, "reload_time_base": null,
    });
    let mut tower = item_base(
        "Splintered Tower Shield",
        "Tower Shield",
        &["shield", "armour", "default"],
    );
    tower["armour"] = json!({
        "armour_min": 10, "armour_max": 10, "evasion_min": 0, "evasion_max": 0,
        "energy_shield_min": 0, "energy_shield_max": 0, "ward_min": 0, "ward_max": 0,
        "block_chance": 25.0, "movement_penalty": 0.0,
    });
    let mut bundle = serde_json::to_value(&data.data)?;
    bundle["bases"] = json!([
        club,
        tower,
        item_base("Diamond", "Jewel", &["jewel", "default"]),
        item_base("Ruby", "Jewel", &["jewel", "default"]),
    ]);
    data.data = serde_json::from_value(bundle)?;
    state.load_game_data(data);
    state.import_build(&format!(
        "<PathOfBuilding2><Build level=\"50\" className=\"Warrior\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"0_5\" classId=\"1\" nodes=\"1\"/></Tree>\
         <Items activeItemSet=\"1\">\
         <Item id=\"1\">{weapon}</Item><Item id=\"2\">{shield}</Item>\
         <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/><Slot name=\"Weapon 2\" itemId=\"2\"/></ItemSet>\
         </Items></PathOfBuilding2>"
    ))?;
    let trade = Arc::new(serde_json::from_value(json!({
        "game": "poe2",
        "upstream_commit": "test",
        "query_mods": {
            "Explicit": {
                "1_Strength": query_mod(STRENGTH, "+# to Strength", &[("BaseJewel", [10.0, 20.0])]),
            },
        },
        "pseudo_stats": [],
        "stats": [],
        "wordings": [],
        "currency_names": {},
    }))?);
    Ok((state, trade))
}

#[test]
fn generates_jewel_searches_for_empty_and_occupied_main_hand_sockets() -> TestResult {
    let (mut state, trade) = poe2_weapon_jewel_build()?;
    let target = TradeTarget::Slot(TradeSlot::Slot("Weapon 1 Jewel Socket 1".to_owned()));
    let weights = vec![TradeStatWeight {
        stat: "Str".to_owned(),
        weight: 1.0,
    }];
    let options = TradeQueryOptions {
        stat_weights: weights.clone(),
        ..TradeQueryOptions::default()
    };

    let empty_query = state
        .trade_query_snapshot(Arc::clone(&trade), target.clone(), options.clone())?
        .compute(&CancelToken::new())?;
    assert_eq!(
        empty_query.query["filters"]["type_filters"]["filters"]["category"]["option"],
        "jewel"
    );
    assert_eq!(empty_query.weights.len(), 1);
    assert_eq!(empty_query.weights[0].trade_id, STRENGTH);

    let jewel_text = "Rarity: RARE\nTest Jewel\nRuby\nImplicits: 0\n+10 to Strength";
    let ratings = state
        .trade_listing_snapshot(
            target.clone(),
            weights.clone(),
            TradeResultMods::default(),
            vec![jewel_text.to_owned()],
        )?
        .compute(&CancelToken::new())?;
    let [Some(rating)] = ratings.as_slice() else {
        return Err(format!("{ratings:?}").into());
    };
    assert!(rating.weight > 1.0, "{rating:?}");

    state.add_trade_item(jewel_text, &target)?;
    let occupied_query = state
        .trade_query_snapshot(trade, target.clone(), options)?
        .compute(&CancelToken::new())?;
    assert_eq!(
        occupied_query.query["filters"]["type_filters"]["filters"]["category"]["option"],
        "jewel"
    );
    assert!(occupied_query.min_weight > 0.0);
    let equipped_ratings = state
        .trade_listing_snapshot(
            target,
            weights,
            TradeResultMods::default(),
            vec![jewel_text.to_owned()],
        )?
        .compute(&CancelToken::new())?;
    let [Some(same)] = equipped_ratings.as_slice() else {
        return Err(format!("{equipped_ratings:?}").into());
    };
    assert!((same.weight - 1.0).abs() < 1e-9, "{same:?}");
    Ok(())
}
