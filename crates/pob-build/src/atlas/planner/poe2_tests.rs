//! `PoE 2` Atlas planner, Masters, validation, and stat-totals tests on the committed
//! `data/atlas-poe2-1_0.json` bundle.

use std::path::Path;
use std::sync::OnceLock;

use pob_data_gen::tree::AtlasTreeData;

use super::tests::{TestResult, committed_atlas_3_30};
use super::*;
use crate::atlas::{AtlasError, AtlasLoadout};

/// `PoE 2` Core choice node `The Journey Ahead` and its `Rarity` (`15%`) option.
pub(super) const THE_JOURNEY_AHEAD: u32 = 16_758;
pub(super) const JOURNEY_RARITY_OPTION: u32 = 5320;

/// `PoE 2` Core free-allocate unique-map leaf node `Greater Gifts` (adjacent to `16758`).
const GREATER_GIFTS_FREE: u32 = 1948;

/// `PoE 2` Core choice node `Evolving Throngs` and its `Adaptation` (`25%` Magic pack mod) option.
const EVOLVING_THRONGS: u32 = 52_474;
const EVOLVING_ADAPTATION_OPTION: u32 = 11_757;

/// `PoE 2` Core notable `Matriarch's Power` (`12% increased Rarity of Items found`).
const MATRIARCHS_POWER: u32 = 56_668;

/// Sample targets in each of the six mechanic sub-trees.
const BREACH_CHOICE: u32 = 4871;
const BREACH_LAVISH_OPTION: u32 = 52_600;
const EXPEDITION_CHOICE: u32 = 182;
const DELIRIUM_CHOICE: u32 = 21_420;
const RITUAL_CHOICE: u32 = 20_223;
const ABYSS_CHOICE: u32 = 965;
const INCURSION_CHOICE: u32 = 6151;

pub(super) fn committed_atlas_poe2() -> &'static AtlasTreeData {
    static ATLAS: OnceLock<AtlasTreeData> = OnceLock::new();
    ATLAS.get_or_init(|| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/atlas-poe2-1_0.json");
        match AtlasTreeData::from_path(&path) {
            Ok(data) => data,
            Err(err) => unreachable!("committed PoE 2 atlas bundle must load: {err}"),
        }
    })
}

#[test]
fn all_seven_roots_are_allocated_free_and_unrefundable() -> TestResult {
    let data = committed_atlas_poe2();
    let mut loadout = AtlasLoadout::new("Empty");
    let roots = data.roots();
    assert_eq!(roots.len(), 7);

    let allocated = allocated_nodes(data, &loadout);
    for root in &roots {
        assert!(is_allocated(data, &loadout, root.start_node));
        assert!(allocated.contains(&root.start_node));
        assert_eq!(path_to(data, &loadout, root.start_node), Some(Vec::new()));
        assert_eq!(
            allocate(data, &mut loadout, root.start_node)?,
            Vec::<u32>::new()
        );
        assert_eq!(
            refund_preview(data, &loadout, root.start_node),
            [] as [u32; 0]
        );
        assert!(matches!(
            refund(data, &mut loadout, root.start_node),
            Err(AtlasError::CannotRefundStartNode(id)) if id == root.start_node
        ));
        loadout.nodes.insert(root.start_node);
    }

    assert_eq!(points_used(data, &loadout), 0);
    assert_eq!(
        points(data, &loadout),
        AtlasPoints {
            used: 0,
            budget: 269,
        }
    );
    Ok(())
}

#[test]
fn paths_stay_in_each_subtree_and_refund_cascades_without_affecting_other_trees() -> TestResult {
    let data = committed_atlas_poe2();
    let mut loadout = AtlasLoadout::new("AllTrees");
    let targets = [
        THE_JOURNEY_AHEAD,
        BREACH_CHOICE,
        EXPEDITION_CHOICE,
        DELIRIUM_CHOICE,
        RITUAL_CHOICE,
        ABYSS_CHOICE,
        INCURSION_CHOICE,
    ];

    let mut breach_first_step = 0;
    for target in targets {
        let expected_root = data.root_of(target).ok_or("missing target root")?;
        let path = path_to(data, &loadout, target).ok_or("expected path in tree")?;
        assert_ne!(path, [] as [u32; 0]);
        assert_eq!(path.last(), Some(&target));
        assert!(
            data.tree.neighbors(expected_root).contains(&path[0]),
            "path to {target} must begin adjacent to root {expected_root}"
        );
        for &node_id in &path {
            assert_eq!(data.root_of(node_id), Some(expected_root));
        }
        let added = allocate(data, &mut loadout, target)?;
        assert_eq!(added, path);
        if target == BREACH_CHOICE {
            breach_first_step = path[0];
        }
    }

    // Set choices in Breach and Core, then refund the Breach root step.
    set_choice(
        data,
        &mut loadout,
        BREACH_CHOICE,
        Some(BREACH_LAVISH_OPTION),
    )?;
    set_choice(
        data,
        &mut loadout,
        THE_JOURNEY_AHEAD,
        Some(JOURNEY_RARITY_OPTION),
    )?;

    let preview = refund_preview(data, &loadout, breach_first_step);
    assert!(preview.contains(&breach_first_step));
    assert!(preview.contains(&BREACH_CHOICE));
    let removed = refund(data, &mut loadout, breach_first_step)?;
    assert_eq!(removed, preview);

    // Breach nodes and choice are gone; Core and other sub-trees stay intact.
    assert!(!loadout.nodes.contains(&BREACH_CHOICE));
    assert!(!loadout.choices.contains_key(&BREACH_CHOICE));
    assert!(loadout.nodes.contains(&THE_JOURNEY_AHEAD));
    assert_eq!(
        loadout.choices.get(&THE_JOURNEY_AHEAD),
        Some(&JOURNEY_RARITY_OPTION)
    );
    assert!(loadout.nodes.contains(&EXPEDITION_CHOICE));
    assert!(loadout.nodes.contains(&DELIRIUM_CHOICE));
    assert!(loadout.nodes.contains(&RITUAL_CHOICE));
    assert!(loadout.nodes.contains(&ABYSS_CHOICE));
    assert!(loadout.nodes.contains(&INCURSION_CHOICE));
    Ok(())
}

#[test]
fn free_allocate_nodes_cost_zero_points_and_cascade_on_refund() -> TestResult {
    let data = committed_atlas_poe2();
    let mut loadout = AtlasLoadout::new("FreeNodes");

    let path = allocate(data, &mut loadout, GREATER_GIFTS_FREE)?;
    assert_eq!(path.last(), Some(&GREATER_GIFTS_FREE));
    assert!(loadout.nodes.contains(&THE_JOURNEY_AHEAD));
    // Greater Gifts is free, so used points equal allocated nodes minus 1.
    assert_eq!(points_used(data, &loadout), path.len() - 1);

    let per_tree = tree_points(data, &loadout);
    assert_eq!(per_tree[0].points.used, path.len() - 1);

    // Refunding its parent cascades and removes the free leaf node too.
    let removed = refund(data, &mut loadout, THE_JOURNEY_AHEAD)?;
    assert!(removed.contains(&THE_JOURNEY_AHEAD));
    assert!(removed.contains(&GREATER_GIFTS_FREE));
    assert!(!loadout.nodes.contains(&GREATER_GIFTS_FREE));
    Ok(())
}

#[test]
fn per_tree_points_follow_data_order_and_report_over_budget() -> TestResult {
    let data = committed_atlas_poe2();
    let mut loadout = AtlasLoadout::new("PerTree");

    let core_added = allocate(data, &mut loadout, THE_JOURNEY_AHEAD)?.len();
    let breach_added = allocate(data, &mut loadout, BREACH_CHOICE)?.len();
    let incursion_added = allocate(data, &mut loadout, INCURSION_CHOICE)?.len();

    let per_tree = tree_points(data, &loadout);
    let summary: Vec<(Option<&str>, Option<&str>, usize, usize)> = per_tree
        .iter()
        .map(|entry| {
            (
                entry.subtree_id.as_deref(),
                entry.name.as_deref(),
                entry.points.used,
                entry.points.budget,
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (None, None, core_added, 75),
            (Some("Breach"), Some("Breach"), breach_added, 32),
            (Some("Expedition"), Some("Expedition"), 0, 24),
            (Some("Delirium"), Some("Delirium"), 0, 31),
            (Some("Ritual"), Some("Ritual"), 0, 36),
            (Some("Abyss"), Some("Abyss"), 0, 35),
            (
                Some("Incursion"),
                Some("Atziri's Temple"),
                incursion_added,
                36
            ),
        ]
    );
    let total = points(data, &loadout);
    assert_eq!(total.used, core_added + breach_added + incursion_added);
    assert_eq!(total.budget, 269);

    // Over-budget reporting works per tree when a tree's budget is exceeded.
    let mut tighter = data.clone();
    tighter.points = 1;
    let tight_per_tree = tree_points(&tighter, &loadout);
    assert!(core_added >= 2);
    assert!(tight_per_tree[0].points.is_over_budget());
    assert_eq!(tight_per_tree[0].points.remaining(), 0);
    assert_eq!(tight_per_tree[0].points.over_budget_by(), core_added - 1);
    Ok(())
}

/// The picked Master keystones of `loadout`, in their saved order.
fn picked(loadout: &AtlasLoadout) -> Vec<&str> {
    loadout
        .master_keystones
        .iter()
        .map(String::as_str)
        .collect()
}

#[test]
fn master_picks_allow_any_four_keystones_of_each_master() -> TestResult {
    let data = committed_atlas_poe2();
    let poe1 = committed_atlas_3_30();
    let mut loadout = AtlasLoadout::new("Masters");

    assert_eq!(
        master_points(poe1, &loadout),
        AtlasPoints { used: 0, budget: 0 }
    );
    assert_eq!(
        master_points(data, &loadout),
        AtlasPoints {
            used: 0,
            budget: 12
        }
    );

    // PoE 1 rejects Master edits; an unknown keystone is refused.
    assert!(matches!(
        toggle_master_keystone(poe1, &mut loadout, "DoryaniKeystone1"),
        Err(AtlasError::MasterNotSupported { .. })
    ));
    assert!(matches!(
        toggle_master_keystone(data, &mut loadout, "ZanaKeystone1"),
        Err(AtlasError::UnknownMasterKeystone(ref id)) if id == "ZanaKeystone1"
    ));

    // Picks of two Masters stay together.
    // The picks of a Master can share a row.
    for id in [
        "DoryaniKeystone1",
        "DoryaniKeystone2",
        "DoryaniKeystone3",
        "DoryaniKeystone12",
        "HildaKeystone1",
    ] {
        assert!(toggle_master_keystone(data, &mut loadout, id)?);
    }
    assert_eq!(
        master_points(data, &loadout),
        AtlasPoints {
            used: 5,
            budget: 12
        }
    );

    // A fifth pick of one Master is refused and keeps the other picks.
    assert!(matches!(
        toggle_master_keystone(data, &mut loadout, "DoryaniKeystone6"),
        Err(AtlasError::TooManyMasterKeystones { ref master, max: 4 }) if master == "Doryani"
    ));
    assert_eq!(
        picked(&loadout),
        [
            "DoryaniKeystone1",
            "DoryaniKeystone12",
            "DoryaniKeystone2",
            "DoryaniKeystone3",
            "HildaKeystone1",
        ]
    );

    // A second click removes the pick.
    assert!(!toggle_master_keystone(
        data,
        &mut loadout,
        "HildaKeystone1"
    )?);
    assert_eq!(master_points(data, &loadout).used, 4);
    validate_loadout(data, &loadout)?;
    Ok(())
}

#[test]
fn validate_loadout_rejects_unknown_nodes_choices_master_and_keystones() -> TestResult {
    let data = committed_atlas_poe2();
    let mut valid = AtlasLoadout::new("Valid");
    allocate(data, &mut valid, THE_JOURNEY_AHEAD)?;
    set_choice(
        data,
        &mut valid,
        THE_JOURNEY_AHEAD,
        Some(JOURNEY_RARITY_OPTION),
    )?;
    toggle_master_keystone(data, &mut valid, "DoryaniKeystone1")?;
    validate_loadout(data, &valid)?;

    let mut bad_node = valid.clone();
    bad_node.nodes.insert(64_999);
    assert!(matches!(
        validate_loadout(data, &bad_node),
        Err(AtlasError::UnknownNodes(ref ids)) if ids == &[64_999]
    ));

    let mut bad_choice = valid.clone();
    bad_choice.choices.insert(THE_JOURNEY_AHEAD, 1);
    assert!(matches!(
        validate_loadout(data, &bad_choice),
        Err(AtlasError::InvalidChoiceEffect {
            node: THE_JOURNEY_AHEAD,
            effect: 1,
        })
    ));

    let mut bad_keystone = valid.clone();
    bad_keystone
        .master_keystones
        .insert("ZanaKeystone1".to_owned());
    assert!(matches!(
        validate_loadout(data, &bad_keystone),
        Err(AtlasError::UnknownMasterKeystone(ref id)) if id == "ZanaKeystone1"
    ));

    // Four picks of one Master are valid in any rows; a fifth pick is refused.
    let mut too_many = valid;
    too_many
        .master_keystones
        .extend([2, 3, 4].map(|n| format!("DoryaniKeystone{n}")));
    validate_loadout(data, &too_many)?;
    too_many
        .master_keystones
        .insert("DoryaniKeystone5".to_owned());
    assert!(matches!(
        validate_loadout(data, &too_many),
        Err(AtlasError::TooManyMasterKeystones { ref master, max: 4 }) if master == "Doryani"
    ));
    Ok(())
}

#[test]
fn poe2_stat_totals_sum_nodes_choices_free_nodes_and_master_keystones_by_tree() -> TestResult {
    let data = committed_atlas_poe2();
    let mut loadout = AtlasLoadout::new("Totals");
    loadout.nodes.extend([
        MATRIARCHS_POWER,
        THE_JOURNEY_AHEAD,
        GREATER_GIFTS_FREE,
        EVOLVING_THRONGS,
        BREACH_CHOICE,
    ]);
    set_choice(
        data,
        &mut loadout,
        THE_JOURNEY_AHEAD,
        Some(JOURNEY_RARITY_OPTION),
    )?;
    set_choice(
        data,
        &mut loadout,
        EVOLVING_THRONGS,
        Some(EVOLVING_ADAPTATION_OPTION),
    )?;
    set_choice(
        data,
        &mut loadout,
        BREACH_CHOICE,
        Some(BREACH_LAVISH_OPTION),
    )?;
    toggle_master_keystone(data, &mut loadout, "DoryaniKeystone6")?;
    toggle_master_keystone(data, &mut loadout, "DoryaniKeystone1")?;
    toggle_master_keystone(data, &mut loadout, "HildaKeystone1")?;

    let totals = stat_totals(data, &loadout);
    // PoE 2 has no non-choice tree keystones; choice keystones contribute to stats.
    assert_eq!(totals.keystones, []);

    // Node (12%) + choice option (15%) sum to 27%.
    assert!(totals.stats.contains(&AtlasStatLine {
        text: "27% increased Rarity of Items found".to_owned(),
        count: 2,
    }));
    // Choice option (25%) + Master keystone (35%) sum to 60%.
    assert!(totals.stats.contains(&AtlasStatLine {
        text: "Magic Monster Packs have 60% chance to have an additional Modifier".to_owned(),
        count: 2,
    }));
    // Free-allocate node stat is included.
    assert!(
        totals.stats.contains(&AtlasStatLine {
            text: "35% increased Unique item options from the Nameless Seer in the Moment of Zen"
                .to_owned(),
            count: 1,
        })
    );

    // Per-tree grouped totals follow data order: Core has Core lines, Breach has Breach lines.
    assert_eq!(totals.by_tree.len(), 7);
    assert_eq!(totals.by_tree[0].subtree_id, None);
    assert!(totals.by_tree[0].stats.contains(&AtlasStatLine {
        text: "27% increased Rarity of Items found".to_owned(),
        count: 2,
    }));
    assert_eq!(totals.by_tree[1].subtree_id.as_deref(), Some("Breach"));
    assert_eq!(
        totals.by_tree[1].stats,
        vec![AtlasStatLine {
            text: "100% increased chance to find Lavish Wombgifts".to_owned(),
            count: 1,
        }]
    );

    // Only the active Master counts; its keystones are in alphabetical order.
    let master = totals.master.ok_or("expected master totals")?;
    assert_eq!(master.master_id, "Doryani");
    assert_eq!(master.master_name, "Doryani");
    let names: Vec<&str> = master.keystones.iter().map(|ks| ks.name.as_str()).collect();
    assert_eq!(names, vec!["Careful Procurement", "Stitch the Flesh"]);
    assert!(master.stats.contains(&AtlasStatLine {
        text: "Magic Monster Packs have 35% chance to have an additional Modifier".to_owned(),
        count: 1,
    }));

    // Without the active Master, only the choice option (25%) stays in the totals.
    let without_doryani = AtlasStatLine {
        text: "Magic Monster Packs have 25% chance to have an additional Modifier".to_owned(),
        count: 1,
    };
    set_active_master(data, &mut loadout, Some("Hilda"))?;
    let totals = stat_totals(data, &loadout);
    assert_eq!(
        totals.master.map(|master| master.master_id),
        Some("Hilda".to_owned())
    );
    assert!(totals.stats.contains(&without_doryani));

    // An active Master without picks and no active Master add nothing.
    for master_id in [Some("Jado"), None] {
        set_active_master(data, &mut loadout, master_id)?;
        let totals = stat_totals(data, &loadout);
        assert_eq!(totals.master, None);
        assert!(totals.stats.contains(&without_doryani));
    }
    Ok(())
}

#[test]
fn one_master_is_active_and_a_switch_keeps_all_picks() -> TestResult {
    let data = committed_atlas_poe2();
    let mut loadout = AtlasLoadout::new("Active");

    // The first pick activates its Master; a pick of another Master does not change it.
    toggle_master_keystone(data, &mut loadout, "DoryaniKeystone1")?;
    toggle_master_keystone(data, &mut loadout, "HildaKeystone1")?;
    assert_eq!(loadout.active_master.as_deref(), Some("Doryani"));

    for master_id in [Some("Hilda"), Some("Jado"), None] {
        set_active_master(data, &mut loadout, master_id)?;
        assert_eq!(loadout.active_master.as_deref(), master_id);
        assert_eq!(picked(&loadout), ["DoryaniKeystone1", "HildaKeystone1"]);
        validate_loadout(data, &loadout)?;
    }

    // An unknown Master and PoE 1 are refused.
    assert!(matches!(
        set_active_master(data, &mut loadout, Some("Zana")),
        Err(AtlasError::UnknownMaster(ref id)) if id == "Zana"
    ));
    assert_eq!(loadout.active_master, None);
    assert!(matches!(
        set_active_master(committed_atlas_3_30(), &mut loadout, Some("Doryani")),
        Err(AtlasError::MasterNotSupported { .. })
    ));
    loadout.active_master = Some("Zana".to_owned());
    assert!(matches!(
        validate_loadout(data, &loadout),
        Err(AtlasError::UnknownMaster(ref id)) if id == "Zana"
    ));
    Ok(())
}
