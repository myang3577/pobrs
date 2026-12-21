use std::path::Path;
use std::sync::OnceLock;

use pob_data_gen::tree::AtlasTreeData;

use super::*;
use crate::atlas::AtlasLoadout;

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Cryptic Gateway pair in `3.30` (`2017 <-> 54197`), with `50896` adjacent to `54197`.
const CRYPTIC_GATEWAY_A: u32 = 2017;
const CRYPTIC_GATEWAY_B: u32 = 54197;
const CRYPTIC_GATEWAY_B_NEIGHBOR: u32 = 50_896;

/// `Outside Entities` choice node in `3.30`, with Mirror of Delirium (`40%`) and Demonic Evocator.
pub(super) const OUTSIDE_ENTITIES: u32 = 712;
pub(super) const DELIRIUM_CHOICE_EFFECT: u32 = 17_864;
const EVOCATOR_CHOICE_EFFECT: u32 = 40_579;

/// Decorative mastery marker in `3.30`.
const DECORATIVE_MASTERY: u32 = 509;

pub(super) fn committed_atlas_3_30() -> &'static AtlasTreeData {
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
fn validate_loadout_accepts_valid_nodes_and_rejects_unknown_nodes_and_bad_choices() -> TestResult {
    let data = committed_atlas_3_30();
    let mut loadout = AtlasLoadout::new("Valid");
    allocate(data, &mut loadout, OUTSIDE_ENTITIES)?;
    set_choice(
        data,
        &mut loadout,
        OUTSIDE_ENTITIES,
        Some(DELIRIUM_CHOICE_EFFECT),
    )?;
    validate_loadout(data, &loadout)?;

    let mut with_unknown = loadout.clone();
    with_unknown.nodes.insert(65_001);
    with_unknown.nodes.insert(65_002);
    let err = validate_loadout(data, &with_unknown)
        .err()
        .ok_or("expected unknown nodes error")?;
    assert!(matches!(err, AtlasError::UnknownNodes(ref ids) if ids == &[65_001, 65_002]));
    assert!(err.to_string().contains("65001"));
    assert!(err.to_string().contains("65002"));

    let mut bad_choice_effect = loadout.clone();
    bad_choice_effect.choices.insert(OUTSIDE_ENTITIES, 999);
    assert!(matches!(
        validate_loadout(data, &bad_choice_effect),
        Err(AtlasError::InvalidChoiceEffect {
            node: OUTSIDE_ENTITIES,
            effect: 999
        })
    ));

    let mut non_choice = loadout;
    let regular = non_choice
        .nodes
        .iter()
        .copied()
        .find(|&id| {
            id != OUTSIDE_ENTITIES && data.tree.node(id).is_some_and(|n| n.variants.is_empty())
        })
        .ok_or("expected non-choice node")?;
    non_choice.choices.insert(regular, DELIRIUM_CHOICE_EFFECT);
    assert!(matches!(
        validate_loadout(data, &non_choice),
        Err(AtlasError::NotAChoiceNode(id)) if id == regular
    ));
    Ok(())
}
