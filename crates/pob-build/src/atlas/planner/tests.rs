use std::path::Path;
use std::sync::OnceLock;

use pob_data_gen::tree::AtlasTreeData;

use super::*;
use crate::atlas::AtlasLoadout;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Cryptic Gateway pair in `3.30` (`2017 <-> 54197`), with `50896` adjacent to `54197`.
const CRYPTIC_GATEWAY_A: u32 = 2017;
const CRYPTIC_GATEWAY_B: u32 = 54197;
const CRYPTIC_GATEWAY_B_NEIGHBOR: u32 = 50_896;

/// `Outside Entities` choice node in `3.30`, with Mirror of Delirium (`40%`) and Demonic Evocator.
const OUTSIDE_ENTITIES: u32 = 712;
const DELIRIUM_CHOICE_EFFECT: u32 = 17_864;
const EVOCATOR_CHOICE_EFFECT: u32 = 40_579;

/// Regular node in `3.30` granting
/// `Your Maps have 20% increased chance to contain a Mirror of Delirium`.
const DELIRIUM_CHANCE_20: u32 = 23_195;

/// Regular nodes in `3.30` granting `0.2%` Eater of Worlds implicit chance.
const EATER_IMPLICIT_A: u32 = 2111;
const EATER_IMPLICIT_B: u32 = 3296;

/// Keystones in `3.30`.
const WELLSPRING_OF_CREATION: u32 = 2493;
const TWIST_OF_FATE: u32 = 34_389;

/// Decorative mastery marker in `3.30`.
const DECORATIVE_MASTERY: u32 = 509;

fn committed_atlas_3_30() -> &'static AtlasTreeData {
    static ATLAS: OnceLock<AtlasTreeData> = OnceLock::new();
    ATLAS.get_or_init(|| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/atlas-poe1-3_30.json");
        match AtlasTreeData::from_path(&path) {
            Ok(data) => data,
            Err(err) => unreachable!("committed 3.30 atlas bundle must load: {err}"),
        }
    })
}

#[test]
fn start_node_is_always_allocated_free_and_unrefundable() -> TestResult {
    let data = committed_atlas_3_30();
    let mut loadout = AtlasLoadout::new("Empty");

    assert!(is_allocated(data, &loadout, data.start_node));
    assert!(allocated_nodes(data, &loadout).contains(&data.start_node));
    assert_eq!(points_used(data, &loadout), 0);
    assert_eq!(
        points(data, &loadout),
        AtlasPoints {
            used: 0,
            budget: 150
        }
    );
    assert_eq!(path_to(data, &loadout, data.start_node), Some(Vec::new()));
    assert_eq!(
        allocate(data, &mut loadout, data.start_node)?,
        Vec::<u32>::new()
    );
    assert_eq!(
        refund_preview(data, &loadout, data.start_node),
        [] as [u32; 0]
    );
    assert!(matches!(
        refund(data, &mut loadout, data.start_node),
        Err(AtlasError::CannotRefundStartNode(id)) if id == data.start_node
    ));

    // Even if a document explicitly includes `start_node`, it stays free.
    loadout.nodes.insert(data.start_node);
    assert_eq!(points_used(data, &loadout), 0);
    Ok(())
}

#[test]
fn shortest_path_from_start_and_refund_cascade() -> TestResult {
    let data = committed_atlas_3_30();
    let mut loadout = AtlasLoadout::new("Pathing");

    let path = path_to(data, &loadout, OUTSIDE_ENTITIES).ok_or("expected path to choice node")?;
    assert_ne!(path, [] as [u32; 0]);
    assert!(!path.contains(&data.start_node));
    assert_eq!(path.last(), Some(&OUTSIDE_ENTITIES));
    assert!(
        data.tree.neighbors(data.start_node).contains(&path[0]),
        "path must begin adjacent to start node"
    );

    let added = allocate(data, &mut loadout, OUTSIDE_ENTITIES)?;
    assert_eq!(added, path);
    assert_eq!(points_used(data, &loadout), path.len());
    // Re-allocating an already allocated node is a no-op.
    assert_eq!(
        allocate(data, &mut loadout, OUTSIDE_ENTITIES)?,
        Vec::<u32>::new()
    );

    // Refunding the first step from start cascades through the entire branch.
    let root_step = path[0];
    let preview = refund_preview(data, &loadout, root_step);
    assert_eq!(preview[0], root_step);
    assert_eq!(preview.len(), path.len());

    let removed = refund(data, &mut loadout, root_step)?;
    assert_eq!(removed, preview);
    assert!(loadout.nodes.is_empty());
    assert_eq!(points_used(data, &loadout), 0);
    Ok(())
}

#[test]
fn gateway_links_shorten_paths_and_cascade_on_refund() -> TestResult {
    let data = committed_atlas_3_30();
    let mut loadout = AtlasLoadout::new("Gateways");

    let direct_len = path_to(data, &loadout, CRYPTIC_GATEWAY_B_NEIGHBOR)
        .ok_or("missing path")?
        .len();
    assert!(direct_len > 2);

    allocate(data, &mut loadout, CRYPTIC_GATEWAY_A)?;
    let via_gateway = path_to(data, &loadout, CRYPTIC_GATEWAY_B_NEIGHBOR)
        .ok_or("expected path across Cryptic Gateway")?;
    assert_eq!(
        via_gateway,
        vec![CRYPTIC_GATEWAY_B, CRYPTIC_GATEWAY_B_NEIGHBOR]
    );

    allocate(data, &mut loadout, CRYPTIC_GATEWAY_B_NEIGHBOR)?;
    assert!(loadout.nodes.contains(&CRYPTIC_GATEWAY_B));
    assert!(loadout.nodes.contains(&CRYPTIC_GATEWAY_B_NEIGHBOR));

    // Refunding gateway A disconnects gateway B and its neighbor across the wormhole.
    let removed = refund(data, &mut loadout, CRYPTIC_GATEWAY_A)?;
    assert_eq!(removed[0], CRYPTIC_GATEWAY_A);
    assert!(removed.contains(&CRYPTIC_GATEWAY_B));
    assert!(removed.contains(&CRYPTIC_GATEWAY_B_NEIGHBOR));
    assert!(!loadout.nodes.contains(&CRYPTIC_GATEWAY_B));
    assert!(!loadout.nodes.contains(&CRYPTIC_GATEWAY_B_NEIGHBOR));

    // When both branches to start are allocated, refunding gateway A keeps gateway B connected.
    let mut looped = AtlasLoadout::new("Looped");
    allocate(data, &mut looped, CRYPTIC_GATEWAY_B)?;
    allocate(data, &mut looped, CRYPTIC_GATEWAY_A)?;
    let removed_only_a = refund(data, &mut looped, CRYPTIC_GATEWAY_A)?;
    assert_eq!(removed_only_a, vec![CRYPTIC_GATEWAY_A]);
    assert!(looped.nodes.contains(&CRYPTIC_GATEWAY_B));
    Ok(())
}

#[test]
fn decorative_masteries_are_excluded_from_paths_and_allocation() {
    let data = committed_atlas_3_30();
    assert!(data.is_decorative_mastery(DECORATIVE_MASTERY));
    let mut loadout = AtlasLoadout::new("Mastery");

    assert_eq!(path_to(data, &loadout, DECORATIVE_MASTERY), None);
    assert!(matches!(
        allocate(data, &mut loadout, DECORATIVE_MASTERY),
        Err(AtlasError::DecorativeMastery(DECORATIVE_MASTERY))
    ));
    assert!(matches!(
        allocate(data, &mut loadout, 999_999),
        Err(AtlasError::UnknownNode(999_999))
    ));
}

#[test]
fn choice_nodes_start_unchosen_validate_effects_and_clear_on_refund() -> TestResult {
    let data = committed_atlas_3_30();
    let mut loadout = AtlasLoadout::new("Choices");

    // Cannot set choice before allocating the choice node.
    assert!(matches!(
        set_choice(
            data,
            &mut loadout,
            OUTSIDE_ENTITIES,
            Some(DELIRIUM_CHOICE_EFFECT)
        ),
        Err(AtlasError::NodeNotAllocated(OUTSIDE_ENTITIES))
    ));

    let path = allocate(data, &mut loadout, OUTSIDE_ENTITIES)?;
    assert!(!loadout.choices.contains_key(&OUTSIDE_ENTITIES));

    // Unchosen choice node exposes its options in `node_stats`.
    let unchosen = node_stats(data, &loadout, OUTSIDE_ENTITIES).ok_or("missing node stats")?;
    assert!(matches!(unchosen, AtlasNodeStats::Unchosen { options, .. } if options.len() >= 2));
    let lines = unchosen.display_lines();
    assert!(lines.iter().any(|line| line.contains("Mirror of Delirium")));
    assert!(lines.iter().any(|line| line.contains("Demonic Evocator")));

    // Rejects non-choice nodes and invalid effect IDs.
    let regular_step = path[0];
    assert!(matches!(
        set_choice(data, &mut loadout, regular_step, Some(DELIRIUM_CHOICE_EFFECT)),
        Err(AtlasError::NotAChoiceNode(id)) if id == regular_step
    ));
    assert!(matches!(
        set_choice(data, &mut loadout, OUTSIDE_ENTITIES, Some(999_999)),
        Err(AtlasError::InvalidChoiceEffect {
            node: OUTSIDE_ENTITIES,
            effect: 999_999,
        })
    ));

    // Sets, switches, and clears valid choice effects.
    set_choice(
        data,
        &mut loadout,
        OUTSIDE_ENTITIES,
        Some(DELIRIUM_CHOICE_EFFECT),
    )?;
    assert_eq!(
        loadout.choices.get(&OUTSIDE_ENTITIES),
        Some(&DELIRIUM_CHOICE_EFFECT)
    );
    let chosen = node_stats(data, &loadout, OUTSIDE_ENTITIES).ok_or("missing chosen stats")?;
    assert!(
        matches!(chosen, AtlasNodeStats::Chosen { variant, .. } if variant.effect_id == DELIRIUM_CHOICE_EFFECT)
    );
    assert_eq!(
        chosen.display_lines(),
        vec!["Your Maps have 40% increased chance to contain a Mirror of Delirium"]
    );

    set_choice(
        data,
        &mut loadout,
        OUTSIDE_ENTITIES,
        Some(EVOCATOR_CHOICE_EFFECT),
    )?;
    assert_eq!(
        loadout.choices.get(&OUTSIDE_ENTITIES),
        Some(&EVOCATOR_CHOICE_EFFECT)
    );

    // Refunding the root step cascades through the choice node and clears its choice.
    refund(data, &mut loadout, regular_step)?;
    assert!(!loadout.nodes.contains(&OUTSIDE_ENTITIES));
    assert!(!loadout.choices.contains_key(&OUTSIDE_ENTITIES));
    Ok(())
}

#[test]
fn points_allow_and_report_over_budget() -> TestResult {
    let data = committed_atlas_3_30();
    let mut loadout = AtlasLoadout::new("OverBudget");

    for node in &data.tree.nodes {
        if node.id == data.start_node || data.is_decorative_mastery(node.id) {
            continue;
        }
        allocate(data, &mut loadout, node.id)?;
        if points_used(data, &loadout) > data.points as usize {
            break;
        }
    }

    let summary = points(data, &loadout);
    assert_eq!(summary.budget, 150);
    assert!(summary.is_over_budget());
    assert_eq!(summary.remaining(), 0);
    assert_eq!(summary.over_budget_by(), summary.used - 150);
    Ok(())
}

#[test]
fn stat_totals_merge_numbers_include_chosen_effect_and_separate_keystones() -> TestResult {
    let data = committed_atlas_3_30();
    let mut loadout = AtlasLoadout::new("Totals");

    // Allocate choice node (unchosen first), a regular Mirror of Delirium node, two 0.2% nodes,
    // and two keystones directly so totals are exact and easy to assert.
    loadout.nodes.insert(OUTSIDE_ENTITIES);
    loadout.nodes.insert(DELIRIUM_CHANCE_20);
    loadout.nodes.insert(EATER_IMPLICIT_A);
    loadout.nodes.insert(EATER_IMPLICIT_B);
    loadout.nodes.insert(WELLSPRING_OF_CREATION);
    loadout.nodes.insert(TWIST_OF_FATE);

    // Before selecting a choice on `Outside Entities`, only the 20% Delirium node counts.
    let before_choice = stat_totals(data, &loadout);
    assert!(before_choice.stats.contains(&AtlasStatLine {
        text: "Your Maps have 20% increased chance to contain a Mirror of Delirium".to_owned(),
        count: 1,
    }));
    assert!(before_choice.stats.contains(&AtlasStatLine {
        text: "Monsters Influenced by The Eater of Worlds in your Maps have 0.4% chance to drop an item with an Eater of Worlds Implicit Modifier".to_owned(),
        count: 2,
    }));

    // Keystones are listed separately in alphabetical order and excluded from `stats`.
    let ks_names: Vec<&str> = before_choice
        .keystones
        .iter()
        .map(|ks| ks.name.as_str())
        .collect();
    assert_eq!(ks_names, vec!["Twist of Fate", "Wellspring of Creation"]);
    assert!(!before_choice.stats.iter().any(|line| {
        line.text
            .contains("Monsters in your Maps have 50% more Life")
    }));

    // Selecting Mirror of Delirium (40%) on `Outside Entities` merges with the 20% node -> 60%.
    set_choice(
        data,
        &mut loadout,
        OUTSIDE_ENTITIES,
        Some(DELIRIUM_CHOICE_EFFECT),
    )?;
    let after_choice = stat_totals(data, &loadout);
    assert!(after_choice.stats.contains(&AtlasStatLine {
        text: "Your Maps have 60% increased chance to contain a Mirror of Delirium".to_owned(),
        count: 2,
    }));

    // Verify deterministic alphabetical ordering.
    let lowered: Vec<String> = after_choice
        .stats
        .iter()
        .map(|line| line.text.to_ascii_lowercase())
        .collect();
    let mut sorted = lowered.clone();
    sorted.sort();
    assert_eq!(lowered, sorted);
    Ok(())
}

#[test]
fn stat_totals_preserve_plus_prefix_and_exact_decimal_sums() {
    let data = committed_atlas_3_30();
    let mut loadout = AtlasLoadout::new("PlusAndDecimals");

    // Find two nodes with `+25% Surpassing Chance to contain a Strongbox` or similar `+` lines.
    let plus_nodes: Vec<u32> = data
        .tree
        .nodes
        .iter()
        .filter(|node| {
            node.stats
                .iter()
                .any(|stat| stat == "Your Maps have +25% Surpassing Chance to contain a Strongbox")
        })
        .map(|node| node.id)
        .take(2)
        .collect();
    assert_eq!(plus_nodes.len(), 2);
    loadout.nodes.extend(plus_nodes);

    let totals = stat_totals(data, &loadout);
    assert!(totals.stats.contains(&AtlasStatLine {
        text: "Your Maps have +50% Surpassing Chance to contain a Strongbox".to_owned(),
        count: 2,
    }));
}
