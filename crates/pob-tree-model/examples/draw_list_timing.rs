//! Times the draw list of the target tree of each game at fit zoom, with the exported art.
//!
//! Run it in release mode from the repository root, with the exported data in `data/`:
//! `cargo run --release -p pob-tree-model --example draw_list_timing`.

use std::collections::VecDeque;
use std::error::Error;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;
use pob_data_gen::default_tree_version;
use pob_data_gen::tree::PassiveTreeData;
use pob_tree_model::art::TreeArt;
use pob_tree_model::camera::Camera;
use pob_tree_model::draw::DrawList;
use pob_tree_model::geometry::Size;
use pob_tree_model::layout::{NodeStyle, TreeGraph};
use pob_tree_model::scene::{BuildMarks, NodeSet, PointerMarks, TreeScene};

/// Draws of each kind that the timing runs.
const RUNS: usize = 200;
/// Allocated nodes of the timed build.
const ALLOCATED: usize = 120;
const VIEW: Size = Size::new(1600.0, 1000.0);

/// A way to build the draw list of a scene.
type Draw = fn(&TreeScene<'_>) -> DrawList;

/// The art of the tree with every image loaded at its file size.
fn loaded_art(data: &Path, game: Game, version: &str) -> Result<TreeArt, Box<dyn Error>> {
    let assets = data.join("assets").join(game.as_str());
    let manifest = GameAssetManifest::from_path(&assets.join("manifest.json"))?;
    let mut art = TreeArt::new(&manifest, version).ok_or("no art of the version")?;
    let images: Vec<_> = art
        .images()
        .map(|(id, path)| (id, assets.join(path)))
        .collect();
    for (id, path) in images {
        if let Ok((width, height)) = image::image_dimensions(&path) {
            art.set_loaded(id, Size::new(f64::from(width), f64::from(height)));
        }
    }
    Ok(art)
}

/// A connected build: the first class start and the nearest nodes around it.
fn allocated(graph: &TreeGraph) -> NodeSet {
    let start = graph
        .nodes()
        .iter()
        .find(|node| node.kind == NodeStyle::Start && node.ascendancy_name.is_none());
    let mut taken = NodeSet::default();
    let mut queue: VecDeque<u32> = start.map(|node| node.id).into_iter().collect();
    while let Some(id) = queue.pop_front() {
        if taken.len() >= ALLOCATED || !taken.insert(id) {
            continue;
        }
        queue.extend(graph.neighbors(id));
    }
    taken
}

/// The median and the slowest of `runs` draws.
fn time(mut draw: impl FnMut() -> usize) -> (Duration, Duration, usize) {
    let mut times: Vec<Duration> = Vec::with_capacity(RUNS);
    let mut items = 0;
    for _ in 0..RUNS {
        let started = Instant::now();
        items = draw();
        times.push(started.elapsed());
    }
    times.sort_unstable();
    let median = times.get(RUNS / 2).copied().unwrap_or_default();
    let slowest = times.last().copied().unwrap_or_default();
    (median, slowest, items)
}

fn report(game: Game, data: &Path, out: &mut impl Write) -> Result<(), Box<dyn Error>> {
    let version = default_tree_version(game);
    let tree =
        PassiveTreeData::from_path(&data.join(format!("tree-{}-{version}.json", game.as_str())))?;
    let graph = TreeGraph::from_tree(&tree);
    let art = loaded_art(data, game, version)?;
    let build = BuildMarks {
        allocated: allocated(&graph),
        ..BuildMarks::default()
    };
    let hover = graph
        .nodes()
        .get(graph.nodes().len() / 2)
        .map(|node| node.id);
    let pointer = PointerMarks {
        hover,
        ..PointerMarks::default()
    };
    let camera = Camera::fit(graph.nodes().iter().map(|node| node.position), VIEW, 0.0);
    let scene = TreeScene {
        graph: &graph,
        art: Some(&art),
        camera,
        size: VIEW,
        build: &build,
        pointer: &pointer,
        ring_clock: 0.0,
    };
    writeln!(
        out,
        "{} {version}: {} nodes, {} edges, scale {:.4}",
        game.as_str(),
        graph.nodes().len(),
        graph.edges().len(),
        camera.scale
    )?;
    let kinds: [(&str, Draw); 3] = [
        ("tree", DrawList::tree),
        ("base", DrawList::base),
        ("overlay", DrawList::overlay),
    ];
    for (name, draw) in kinds {
        let (median, slowest, items) = time(|| draw(&scene).items.len());
        writeln!(
            out,
            "  {name:<8} {items:>6} items  median {median:>9.1?}  slowest {slowest:>9.1?}"
        )?;
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let data = Path::new("data");
    let mut out = std::io::stdout().lock();
    for game in [Game::Poe1, Game::Poe2] {
        report(game, data, &mut out)?;
    }
    Ok(())
}
