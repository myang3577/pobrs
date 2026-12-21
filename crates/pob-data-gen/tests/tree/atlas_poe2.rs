//! The committed `PoE 2` Atlas tree (`data/atlas-poe2-1_0.json`) and its art in
//! `data/assets/poe2/manifest.json`.

use std::collections::BTreeSet;
use std::error::Error;
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_data_gen::assets::{GameAssetManifest, TreeVersionArt};
use pob_data_gen::tree::atlas::MASTER_KEYSTONE_ROWS;
use pob_data_gen::tree::{AtlasTreeData, AtlasVariant, NodeKind};

const VERSION: &str = "1_0";
const MAIN_START: u32 = 25703;
/// The start node and point budget of each sub-tree, in the order of `AtlasPassiveSkillSubTrees`.
const SUBTREES: [(&str, u32, u32); 6] = [
    ("Breach", 5477, 32),
    ("Expedition", 25844, 24),
    ("Delirium", 30679, 31),
    ("Ritual", 18887, 36),
    ("Abyss", 63227, 35),
    ("Incursion", 14255, 36),
];
/// The unique-map nodes that cost no point.
const FREE_NODES: [u32; 5] = [1948, 15391, 22380, 52475, 55797];

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

fn atlas() -> Result<AtlasTreeData, String> {
    AtlasTreeData::from_path(&data_dir().join(format!("atlas-poe2-{VERSION}.json")))
}

fn art() -> Result<TreeVersionArt, Box<dyn Error>> {
    let manifest = GameAssetManifest::from_path(&data_dir().join("assets/poe2/manifest.json"))?;
    Ok(manifest
        .atlas_trees
        .get(VERSION)
        .cloned()
        .ok_or("the poe2 manifest has no atlas tree 1_0")?)
}

/// Whether `line` holds GGG markup or a raw stat ID such as `map_breach_quantity_+%`.
fn is_raw(line: &str) -> bool {
    line.contains(['[', ']', '<', '>', '{', '}'])
        || line.split_whitespace().any(|word| {
            word.contains('_')
                && word
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_+%".contains(c))
        })
}

#[test]
fn poe2_atlas_tree_has_seven_trees_with_their_budgets() -> Result<(), Box<dyn Error>> {
    let atlas = atlas()?;
    assert_eq!(
        (atlas.tree.game, atlas.tree.tree_version.as_str()),
        (Game::Poe2, VERSION)
    );
    assert_eq!(atlas.variant, AtlasVariant::Standard);
    assert_eq!(atlas.tree.nodes.len(), 281);
    let roots: Vec<(u32, u32)> = atlas
        .roots()
        .iter()
        .map(|root| (root.start_node, root.points))
        .collect();
    let expected: Vec<(u32, u32)> = std::iter::once((MAIN_START, 75))
        .chain(SUBTREES.iter().map(|&(_, start, points)| (start, points)))
        .collect();
    assert_eq!(roots, expected);
    let ids: Vec<&str> = atlas.subtrees.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, SUBTREES.map(|(id, _, _)| id));
    let temple = atlas.subtrees.last().ok_or("no sub-trees")?;
    assert_eq!(temple.name, "Atziri's Temple");

    for root in atlas.roots() {
        let node = atlas.tree.node(root.start_node).ok_or("missing root")?;
        assert_eq!(node.kind, NodeKind::ClassStart);
        let costing = atlas
            .tree
            .nodes
            .iter()
            .filter(|n| atlas.root_of(n.id) == Some(root.start_node))
            .filter(|n| n.id != root.start_node && !n.free_allocate)
            .count();
        assert_eq!(u32::try_from(costing)?, root.points, "{}", root.start_node);
    }
    let free: Vec<u32> = atlas
        .tree
        .nodes
        .iter()
        .filter(|n| n.free_allocate)
        .map(|n| n.id)
        .collect();
    assert_eq!(free, FREE_NODES);
    assert!(
        FREE_NODES
            .iter()
            .all(|&id| atlas.root_of(id) == Some(MAIN_START))
    );
    Ok(())
}

#[test]
fn poe2_atlas_choice_nodes_are_the_keystones() -> Result<(), String> {
    let atlas = atlas()?;
    let choices: Vec<_> = atlas.choice_nodes().collect();
    assert_eq!(choices.len(), 47);
    assert!(choices.iter().all(|node| node.kind == NodeKind::Keystone));
    assert_eq!(
        atlas.tree.count_kind(NodeKind::Keystone),
        47,
        "every keystone is a choice node"
    );
    let rift = atlas.tree.node(63846).ok_or("no Tear Open the Rift")?;
    let options: Vec<(u32, &str)> = rift
        .variants
        .iter()
        .map(|v| (v.effect_id, v.name.as_str()))
        .collect();
    assert_eq!(
        options,
        [
            (63198, "Tear Open the Rift: Major Breach"),
            (22696, "Tear Open the Rift: Minor Breach"),
        ]
    );
    Ok(())
}

#[test]
fn poe2_atlas_masters_have_twelve_keystones_in_four_rows() -> Result<(), String> {
    let atlas = atlas()?;
    let ids: Vec<&str> = atlas.masters.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["Doryani", "Hilda", "Jado"]);
    for master in &atlas.masters {
        assert_eq!(master.points, 4);
        assert_eq!(master.keystones.len(), 12);
        for row in 1..=MASTER_KEYSTONE_ROWS {
            let in_row = master.keystones.iter().filter(|k| k.row == row).count();
            assert_eq!(in_row, 3, "{} row {row}", master.id);
        }
    }
    let doryani = atlas.master("Doryani").ok_or("no Doryani")?;
    assert_eq!(doryani.description, "Doryani's Science");
    assert!(doryani.keystone("DoryaniKeystone1").is_some());
    Ok(())
}

#[test]
fn poe2_atlas_text_is_rendered_without_markup_or_stat_ids() -> Result<(), String> {
    let atlas = atlas()?;
    let roots: BTreeSet<u32> = atlas.roots().iter().map(|r| r.start_node).collect();
    for node in &atlas.tree.nodes {
        assert_eq!(
            roots.contains(&node.id),
            node.stats.is_empty(),
            "{}",
            node.id
        );
        for variant in &node.variants {
            assert!(!variant.stats.is_empty(), "option {}", variant.effect_id);
        }
    }
    let node_lines = atlas.tree.nodes.iter().flat_map(|node| {
        node.stats
            .iter()
            .chain(&node.flavor_text)
            .chain(node.variants.iter().flat_map(|v| &v.stats))
    });
    let info_lines = atlas
        .node_info
        .values()
        .filter_map(|info| info.requirement.as_ref());
    let tree_lines = atlas.subtrees.iter().map(|s| &s.point_source);
    let master_lines = atlas
        .masters
        .iter()
        .flat_map(|m| &m.keystones)
        .flat_map(|k| k.stats.iter().chain([&k.flavor_text]));
    for line in node_lines
        .chain(info_lines)
        .chain(tree_lines)
        .chain(master_lines)
    {
        assert!(!line.is_empty() && !is_raw(line), "raw text: {line:?}");
    }
    let levels: BTreeSet<Option<u32>> = atlas.node_info.values().map(|i| i.area_level).collect();
    assert_eq!(levels, BTreeSet::from([None, Some(70), Some(75)]));
    Ok(())
}

#[test]
fn poe2_atlas_art_has_every_icon_frame_and_background() -> Result<(), Box<dyn Error>> {
    let atlas = atlas()?;
    let art = art()?;
    let has = |category: &str, name: &str| {
        art.sprites
            .get(category)
            .is_some_and(|sprites| sprites.contains_key(name))
    };
    for node in &atlas.tree.nodes {
        let icons = node
            .icon
            .iter()
            .chain(node.variants.iter().filter_map(|v| v.icon.as_ref()));
        for icon in icons {
            assert!(has("skills", icon) && has("skillsDisabled", icon), "{icon}");
        }
    }
    for root in atlas.roots() {
        assert!(has("startNode", &root.start_node.to_string()));
    }
    for subtree in &atlas.subtrees {
        assert!(has("subtreeBackground", &subtree.background));
    }
    for keystone in atlas.masters.iter().flat_map(|m| &m.keystones) {
        assert!(has("masterKeystones", &keystone.icon));
        assert!(has("masterKeystones", &keystone.icon_active));
    }
    for kind in ["AtlasSmall", "AtlasNotable", "AtlasKeystone"] {
        for state in ["Normal", "CanAllocate", "Active"] {
            assert!(has("frame", &format!("{kind}{state}")), "{kind}{state}");
        }
    }
    let files = art
        .sprites
        .values()
        .flat_map(|sprites| sprites.values().map(|rect| &rect.sheet))
        .chain(art.images.values());
    for file in files {
        assert!(
            data_dir().join("assets/poe2").join(file).is_file(),
            "missing {file}"
        );
    }
    assert_eq!(
        art.connection_art.get("default").map(String::as_str),
        Some("Atlas")
    );
    assert!(art.images.contains_key("AtlasNormal"));
    Ok(())
}
