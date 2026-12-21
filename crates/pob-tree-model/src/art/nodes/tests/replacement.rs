//! Frames of the nodes of an ascendancy that another ascendancy replaces, on the committed `PoE`
//! 2 1.0 tree.

use std::error::Error;
use std::path::{Path, PathBuf};

use pob_data_gen::assets::GameAssetManifest;
use pob_data_gen::tree::PassiveTreeData;

use super::name_of;
use crate::art::TreeArt;
use crate::art::nodes::{NodePointer, node_art_input};
use crate::layout::TreeGraph;
use crate::scene::BuildMarks;

/// Crystalline Phylactery, the jewel socket notable of the Lich.
const PHYLACTERY: u32 = 17_788;
const JEWEL_FRAMES: &str = "art/textures/interface/2d/2dart/uiimages/ingame/";

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

/// The frame key of the allocated Crystalline Phylactery in a build of `ascendancy`.
fn phylactery_frame(ascendancy: &str) -> Result<String, Box<dyn Error>> {
    let data = data_dir();
    let tree = PassiveTreeData::from_path(&data.join("tree-poe2-1_0.json"))?;
    let manifest = GameAssetManifest::from_path(&data.join("assets/poe2/manifest.json"))?;
    let art = TreeArt::new(&manifest, "1_0").ok_or("no art of tree 1_0")?;
    let graph = TreeGraph::from_tree(&tree);
    let node = graph.node(PHYLACTERY).ok_or("no Crystalline Phylactery")?;
    let build = BuildMarks {
        ascendancy_name: Some(ascendancy.to_owned()),
        allocated: [PHYLACTERY].into_iter().collect(),
        ..BuildMarks::default()
    };
    let pointer = NodePointer {
        hover: None,
        on_path: false,
        unseen_path_tint: false,
    };
    let input = node_art_input(&graph, &build, node, pointer);
    let frame = art.pick_node_art(&input).frame;
    let (category, key) = name_of(&art, frame).ok_or("no frame")?;
    assert_eq!(category, "frame");
    Ok(key.to_owned())
}

#[test]
fn abyssal_lich_builds_draw_the_abyssal_lich_jewel_frame_on_the_phylactery()
-> Result<(), Box<dyn Error>> {
    assert_eq!(
        phylactery_frame("Abyssal Lich")?,
        format!("{JEWEL_FRAMES}abyss/abysslichpassiveskillscreenjewelsocketactive.dds")
    );
    assert_eq!(
        phylactery_frame("Lich")?,
        format!("{JEWEL_FRAMES}lichpassiveskillscreenjewelsocketactive.dds")
    );
    Ok(())
}
