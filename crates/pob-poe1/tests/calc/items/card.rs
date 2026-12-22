//! The lines of an item card that come from the game data and the calculated build: cluster jewel
//! notables, granted skills, class requirements, requirement colors, and the effective stats of
//! flasks and tinctures.

use pob_core::build_xml::RawItem;
use pob_core::item::card::{CardNode, ItemCard};
use pob_core::item::consumable::EffectiveStats;
use pob_core::item::requirements::StatState;
use pob_core::tree_annotations::NodeGrantedSkill;
use pob_core::{CalcLists, CalcRequest};
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::{Poe1GameData, calculate_request, cluster_notable_positions, item_card};
use pob_poe1::item::{ItemBases, ParsedItem};
use serde_json::Value;

use crate::calc::buffs::tinctures::tincture_bundle;
use crate::calc::fixtures::{START_NODE, constants_with_marauder};
use crate::{Gear, Node, Spec, TestResult, base_json, build_xml, constants, data, item, tree};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// The card of `text` in a build with `nodes` and the bases of `bundle`.
fn card(text: &str, bundle: &GameDataBundle, nodes: &[Node]) -> Res<ItemCard> {
    let raw = RawItem {
        id: 1,
        text: text.to_owned(),
        ..RawItem::default()
    };
    Ok(item_card(
        &raw,
        bundle,
        &ItemBases::from_bundle(bundle),
        (&tree(nodes)?, &constants()?),
        crate::parser(),
        false,
    ))
}

/// The card of the item of `gear[0]` with what the calculated build of `spec` gives it.
fn build_card(spec: &Spec<'_>, bundle: &GameDataBundle) -> Res<ItemCard> {
    let nodes = [START_NODE];
    let (tree, constants) = (tree(&nodes)?, constants()?);
    let game = Poe1GameData {
        tree: &tree,
        data: bundle,
        constants: &constants,
        parser: crate::parser(),
    };
    let request = CalcRequest {
        lists: CalcLists {
            item_card: true,
            ..CalcLists::default()
        },
        ..CalcRequest::default()
    };
    let response = calculate_request(&build_xml(spec)?, &game, &request)?;
    let context = response.item_card.ok_or("no item card context")?;
    let mut card = card(&spec.gear[0].text, bundle, &nodes)?;
    context.apply(&mut card);
    Ok(card)
}

/// The test data with the Large Cluster Jewel base.
fn cluster_bundle() -> Res<GameDataBundle> {
    let mut bundle = data()?;
    let jewel = base_json("Large Cluster Jewel", "Jewel", &Value::Null, &Value::Null);
    bundle.bases.push(serde_json::from_value(jewel)?);
    Ok(bundle)
}

fn effective_lines(card: &ItemCard) -> Vec<String> {
    card.effective
        .as_ref()
        .map_or_default(EffectiveStats::texts)
}

#[test]
fn a_cluster_jewel_card_shows_its_notables_with_their_stats() -> TestResult {
    let bundle = cluster_bundle()?;
    let nodes = [
        START_NODE,
        Node(3000, "Deep Cuts", "notable", &["+25 to maximum Life"]),
    ];
    let text = item(
        "Large Cluster Jewel",
        &[
            "Adds 8 Passive Skills",
            "1 Added Passive Skill is Deep Cuts",
        ],
    );
    let notable = CardNode {
        name: "Deep Cuts".to_owned(),
        stats: vec!["+25 to maximum Life".to_owned()],
    };
    assert_eq!(card(&text, &bundle, &nodes)?.cluster_nodes, [notable]);
    Ok(())
}

/// Upstream `Item.lua` keeps the notables in modifier order; only the ring sorts them.
#[test]
fn a_cluster_jewel_card_lists_its_notables_in_item_order() -> TestResult {
    let bundle = cluster_bundle()?;
    let nodes = [
        START_NODE,
        Node(3000, "Wizardry", "notable", &[]),
        Node(3001, "Adrenaline", "notable", &[]),
    ];
    let text = item(
        "Large Cluster Jewel",
        &[
            "Adds 8 Passive Skills",
            "1 Added Passive Skill is Wizardry",
            "1 Added Passive Skill is Adrenaline",
        ],
    );
    let names: Vec<_> = card(&text, &bundle, &nodes)?
        .cluster_nodes
        .into_iter()
        .map(|node| node.name)
        .collect();
    assert_eq!(names, ["Wizardry", "Adrenaline"]);
    let ring: Vec<_> =
        cluster_notable_positions(&ParsedItem::parse(&text, crate::parser()), crate::parser())
            .into_iter()
            .map(|notable| notable.name)
            .collect();
    assert_eq!(ring, ["Adrenaline", "Wizardry"]);
    Ok(())
}

#[test]
fn a_card_lists_the_granted_skills_and_the_class_of_the_item() -> TestResult {
    let text = item(
        "Plate Vest",
        &[
            "Grants Level 20 Determination Skill",
            "Requires Class Witch",
        ],
    );
    let card = card(&text, &data()?, &[START_NODE])?;
    let skill = NodeGrantedSkill {
        skill_id: "Determination".to_owned(),
        level: 20,
    };
    assert_eq!(card.granted_skills, [skill]);
    assert_eq!(card.class_restriction.as_deref(), Some("Witch"));
    Ok(())
}

#[test]
fn the_lowest_class_attribute_comes_from_the_characters_table() -> TestResult {
    let bundle = data()?;
    let raw = RawItem {
        id: 1,
        text: item("Plate Vest", &[]),
        ..RawItem::default()
    };
    let tree = tree(&[START_NODE])?;
    let card_with = |constants| {
        let bases = ItemBases::from_bundle(&bundle);
        let card = item_card(
            &raw,
            &bundle,
            &bases,
            (&tree, &constants),
            crate::parser(),
            false,
        );
        card.requirements.class_attribute
    };
    // The Marauder and Witch of the client start with 14 dexterity.
    assert_eq!(card_with(constants()?), 14.0);
    let constants = constants_with_marauder(|marauder| {
        marauder.base_strength = 40;
        marauder.base_dexterity = 30;
        marauder.base_intelligence = 20;
    })?;
    assert_eq!(card_with(constants), 20.0);
    Ok(())
}

#[test]
fn the_build_colors_the_requirements_that_it_does_not_meet() -> TestResult {
    let gear = [Gear {
        slot: "Body Armour",
        text: item("Plate Vest", &["LevelReq: 60"]),
    }];
    let spec = Spec {
        gear: &gear,
        ..Spec::default()
    };
    let card = build_card(&spec, &data()?)?;
    let build = card.build.as_ref().ok_or("no build")?;
    assert_eq!(build.class_name.as_deref(), Some("Marauder"));
    let parts = card.requirements.parts(Some(build));
    assert_eq!(parts[0].shown(), "Level 60");
    assert_eq!(parts[0].state, StatState::Unmet);
    Ok(())
}

#[test]
fn a_utility_flask_shows_its_duration_and_uptime_in_the_build() -> TestResult {
    let gear = [Gear {
        slot: "Flask 1",
        text: item("Granite Flask", &[]),
    }];
    let duration = r#"<Input name="customMods" string="25% increased Flask Effect Duration"/>"#;
    let spec = Spec {
        gear: &gear,
        config: &[duration],
        ..Spec::default()
    };
    assert_eq!(
        effective_lines(&build_card(&spec, &data()?)?),
        [
            "Effective flask stats:",
            "Flask effect duration: 7.50s",
            "Flask uptime: 0% average, 0% minimum",
        ]
    );
    Ok(())
}

#[test]
fn a_tincture_shows_its_mana_burn_and_cooldown_in_the_build() -> TestResult {
    let gear = [Gear {
        slot: "Flask 1",
        text: item("Ashbark Tincture", &[]),
    }];
    let spec = Spec {
        gear: &gear,
        ..Spec::default()
    };
    // A round trip indexes the tincture bases of the bundle.
    let bundle: GameDataBundle = serde_json::from_value(serde_json::to_value(tincture_bundle()?)?)?;
    assert_eq!(
        effective_lines(&build_card(&spec, &bundle)?),
        [
            "Effective tincture stats:",
            "Mana Burn Inflicted Every Second: 1.00",
            "Tincture Cooldown when deactivated: 8.00 seconds",
        ]
    );
    Ok(())
}

#[test]
fn a_weapon_card_shows_its_type_line_and_non_weapons_do_not() -> TestResult {
    let mut bundle = data()?;
    let weapon = serde_json::json!({
        "phys_min": 10.0, "phys_max": 20.0, "fire_min": 0.0, "fire_max": 0.0,
        "cold_min": 0.0, "cold_max": 0.0, "lightning_min": 0.0, "lightning_max": 0.0,
        "chaos_min": 0.0, "chaos_max": 0.0, "crit_chance_base": 5.0,
        "attack_rate_base": 1.2, "range": 11.0, "reload_time_base": null
    });
    for (name, item_type, sub_type) in [
        ("Imperial Skean", "Dagger", Some("Rune Dagger")),
        ("Maelstrom Staff", "Staff", Some("Warstaff")),
        ("Jewelled Foil", "One Handed Sword", Some("Thrusting")),
        ("Simple Bow", "Bow", None),
    ] {
        let mut base = base_json(name, item_type, &Value::Null, &weapon);
        base["sub_type"] = serde_json::json!(sub_type);
        bundle.bases.push(serde_json::from_value(base)?);
    }
    let bundle: GameDataBundle = serde_json::from_value(serde_json::to_value(&bundle)?)?;
    assert_eq!(
        card(&item("Imperial Skean", &[]), &bundle, &[START_NODE])?
            .type_line
            .as_deref(),
        Some("Rune Dagger")
    );
    assert_eq!(
        card(&item("Maelstrom Staff", &[]), &bundle, &[START_NODE])?
            .type_line
            .as_deref(),
        Some("Warstaff")
    );
    assert_eq!(
        card(&item("Jewelled Foil", &[]), &bundle, &[START_NODE])?
            .type_line
            .as_deref(),
        Some("Thrusting")
    );
    assert_eq!(
        card(&item("Simple Bow", &[]), &bundle, &[START_NODE])?
            .type_line
            .as_deref(),
        Some("Bow")
    );
    assert_eq!(
        card(&item("Plate Vest", &[]), &bundle, &[START_NODE])?.type_line,
        None
    );
    Ok(())
}
