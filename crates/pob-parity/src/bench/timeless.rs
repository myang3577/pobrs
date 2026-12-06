//! First and repeated `PoE` 1 seed searches through the desktop finder.

use pob_app::{AppState, GameBundle, TimelessModFilter, TimelessSeedSearchRequest, active_spec};
use pob_core::build_xml::TreeSpec;
use pob_data_gen::game_data::TimelessLuts;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use super::load::CorpusBuild;
use super::summary::{Workload, measure_passes};

const FALLBACK_SOCKET: u32 = 26725;
const SEARCHES: [(u8, &str, &str, usize); 2] = [
    (2, "Lethal Pride", "karui_notable_add_double_damage", 8001),
    (1, "Glorious Vanity", "vaal_notable_fire_damage_1", 7901),
];

pub(super) struct TimelessBench {
    pub(super) socket: u32,
    pub(super) searches: Vec<SeedBench>,
}

pub(super) struct SeedBench {
    pub(super) jewel: &'static str,
    pub(super) mod_id: &'static str,
    pub(super) matches: usize,
    pub(super) cold: Workload,
    pub(super) warm: Workload,
}

/// Starts with a fresh reader because earlier evaluations can load LUTs for equipped jewels.
pub(super) fn run_timeless(
    build: &CorpusBuild,
    bundle: &GameBundle,
    iterations: usize,
) -> Result<TimelessBench, String> {
    let mut bundle = bundle.clone();
    let luts = TimelessLuts::new(
        bundle
            .data
            .timeless
            .dir()
            .ok_or("missing timeless LUT directory")?
            .to_path_buf(),
    );
    bundle.data.timeless = luts.clone();
    let spec = active_spec(&build.doc).ok_or("missing passive spec")?;
    let tree = bundle.tree_for_version(spec.tree_version.as_deref());
    let socket = select_socket(spec, tree)?;
    let mut state = AppState::new();
    // Import without game data so equipped jewels cannot preload the search tables.
    state
        .import_build(&build.xml)
        .map_err(|err| err.to_string())?;
    state.load_bundle(bundle);
    let searches = SEARCHES
        .iter()
        .map(|&search| measure_search(&state, &luts, socket, search, iterations))
        .collect::<Result<_, _>>()?;
    Ok(TimelessBench { socket, searches })
}

fn select_socket(spec: &TreeSpec, tree: &PassiveTreeData) -> Result<u32, String> {
    let regular_socket = |id| {
        tree.node(id).is_some_and(|node| {
            node.kind == NodeKind::JewelSocket
                && node.group_id.is_some()
                && node.ascendancy_name.is_none()
        })
    };
    spec.nodes
        .iter()
        .copied()
        .filter(|&id| regular_socket(id))
        .min()
        .or_else(|| regular_socket(FALLBACK_SOCKET).then_some(FALLBACK_SOCKET))
        .ok_or_else(|| format!("no base-tree socket in PoE 1 tree {}", tree.tree_version))
}

fn measure_search(
    state: &AppState,
    luts: &TimelessLuts,
    socket: u32,
    (jewel_type, jewel, mod_id, seeds): (u8, &'static str, &'static str, usize),
    iterations: usize,
) -> Result<SeedBench, String> {
    let catalog = state
        .timeless_finder_catalog(jewel_type)
        .map_err(|err| err.to_string())?;
    let entry = catalog
        .searchable_mods
        .into_iter()
        .find(|entry| entry.id == mod_id)
        .ok_or_else(|| format!("{jewel} catalog is missing {mod_id}"))?;
    let request = TimelessSeedSearchRequest {
        jewel_type,
        socket_node_id: socket,
        conqueror: None,
        filters: vec![TimelessModFilter {
            mod_id: entry.id,
            weight: 1.0,
            min_count: 1,
        }],
        allocated_only: false,
        max_results: 50,
    };
    let mut matches = 0;
    let mut run = || {
        let result = state
            .timeless_search_snapshot(&request)
            .and_then(|snapshot| snapshot.run())
            .map_err(|err| err.to_string())?;
        if result.seeds_scanned != seeds || result.total_matches == 0 {
            return Err(format!(
                "{jewel} scanned {} of {seeds} seeds and found {} matches",
                result.seeds_scanned, result.total_matches,
            ));
        }
        matches = result.total_matches;
        Ok(())
    };
    let cold = measure_passes(seeds, 1, &mut run)?;
    if !luts.load(jewel_type) {
        return Err(format!("missing {jewel} LUT"));
    }
    let warm = measure_passes(seeds, iterations, run)?;
    Ok(SeedBench {
        jewel,
        mod_id,
        matches,
        cold,
        warm,
    })
}
