//! First and repeated `PoE` 1 seed searches through the desktop finder.

use pob_app::{AppState, GameBundle, TimelessModFilter, TimelessSeedSearchRequest};
use pob_data_gen::game_data::TimelessLuts;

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
    let mut state = AppState::new();
    // Import without game data so equipped jewels cannot preload the search tables.
    state
        .import_build(&build.xml)
        .map_err(|err| err.to_string())?;
    state.load_bundle(bundle);
    let socket = select_socket(&state)?;
    let searches = SEARCHES
        .iter()
        .map(|&search| measure_search(&state, &luts, socket, search, iterations))
        .collect::<Result<_, _>>()?;
    Ok(TimelessBench { socket, searches })
}

fn select_socket(state: &AppState) -> Result<u32, String> {
    let sockets = state
        .timeless_finder_catalog(SEARCHES[0].0)
        .map_err(|err| err.to_string())?
        .sockets;
    sockets
        .iter()
        .find(|socket| socket.allocated)
        .or_else(|| {
            sockets
                .iter()
                .find(|socket| socket.node_id == FALLBACK_SOCKET)
        })
        .map(|socket| socket.node_id)
        .ok_or_else(|| "no base-tree socket in PoE 1 timeless catalog".to_owned())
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
    let conqueror = catalog
        .jewel_types
        .iter()
        .find(|entry| entry.id == jewel_type)
        .and_then(|entry| entry.conquerors.first())
        .ok_or_else(|| format!("{jewel} catalog has no conqueror"))?
        .name
        .clone();
    let entry = catalog
        .searchable_mods
        .into_iter()
        .find(|entry| entry.id == mod_id)
        .ok_or_else(|| format!("{jewel} catalog is missing {mod_id}"))?;
    let request = TimelessSeedSearchRequest {
        jewel_type,
        socket_node_id: socket,
        conqueror,
        filters: vec![TimelessModFilter {
            mod_id: entry.id,
            weight: 1.0,
            min_count: 1,
        }],
        allocated_only: false,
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
