//! The passive trees in the committed `data/` directory: one bundle of each pinned tree version.

use std::error::Error;
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;
use pob_data_gen::extract::pins::{game_pin, parse_pins};
use pob_data_gen::tree::{AtlasTreeData, AtlasVariant, NodeKind, PassiveTreeData, node_position};

const PINS: &str = include_str!("../../../../docs/upstream-pins.toml");

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

/// The `trees` array of the pins section of `game`, on one line or on several.
fn pinned_trees(game: Game) -> Vec<&'static str> {
    let header = format!("[{game}]");
    let lines = PINS
        .lines()
        .skip_while(|line| *line != header)
        .skip_while(|line| !line.starts_with("trees = ["));
    let mut versions = Vec::new();
    for line in lines {
        let items = line.trim_start_matches("trees = ");
        versions.extend(
            items
                .split(['[', ']', ','])
                .map(|item| item.trim().trim_matches('"'))
                .filter(|item| !item.is_empty()),
        );
        if items.contains(']') {
            break;
        }
    }
    versions
}

#[test]
fn every_upstream_tree_version_is_pinned() {
    let poe1 = pinned_trees(Game::Poe1);
    assert_eq!(poe1.len(), 43);
    assert_eq!(poe1.first(), Some(&"2_6"));
    assert!(poe1.contains(&"3_22_ruthless") && poe1.contains(&"3_28_ruthless_alternate"));
    assert_eq!(
        pinned_trees(Game::Poe2),
        ["0_1", "0_2", "0_3", "0_4", "0_5", "1_0"]
    );
}

/// Loads each pinned tree and checks that its graph is whole: each class starts at a class start
/// node, and each node in a group lies near the group.
#[test]
fn every_pinned_tree_loads_from_the_data_directory() -> Result<(), Box<dyn Error>> {
    for game in [Game::Poe1, Game::Poe2] {
        for version in pinned_trees(game) {
            let path = data_dir().join(format!("tree-{game}-{version}.json"));
            let tree = PassiveTreeData::from_path(&path)?;
            assert_eq!((tree.game, tree.tree_version.as_str()), (game, version));
            assert!(tree.nodes.len() > 1000, "{game} {version} has few nodes");
            for class in &tree.classes {
                let start = class.start_node.and_then(|id| tree.node(id));
                assert!(
                    start.is_some_and(|node| node.kind == NodeKind::ClassStart),
                    "{game} {version} class {} has no start node",
                    class.name
                );
            }
            for group in &tree.groups {
                for node in group.nodes.iter().filter_map(|&id| tree.node(id)) {
                    let (x, y) = node_position(game, group, node);
                    let distance = (x - group.x).hypot(y - group.y);
                    assert!(
                        distance <= 1400.0,
                        "{game} {version} node {} is {distance} from its group",
                        node.id
                    );
                }
            }
        }
    }
    Ok(())
}

/// Trees before 3.10 use another layout, and trees before 3.17 have 12 slots on orbits 2 and 3.
#[test]
fn old_poe1_trees_keep_their_classes_and_node_angles() -> Result<(), Box<dyn Error>> {
    let tree = PassiveTreeData::from_path(&data_dir().join("tree-poe1-2_6.json"))?;
    let names: Vec<&str> = tree
        .classes
        .iter()
        .map(|class| class.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "Scion", "Marauder", "Ranger", "Witch", "Duelist", "Templar", "Shadow"
        ]
    );
    let marauder = &tree.classes[1];
    assert_eq!(
        (marauder.base_str, marauder.base_dex, marauder.base_int),
        (32, 14, 14)
    );
    assert_eq!(marauder.ascendancies.len(), 3);
    // Upstream adds this line to the nodes of trees before 3.10.
    let point = tree
        .node(42671)
        .ok_or("2.6 has the Ascendant Passive Point")?;
    assert_eq!(point.stats, ["Grants 1 Passive Skill Point"]);
    assert_eq!(point.grant_passive_points, 1);
    // Orbit 2 has 12 slots in 2.6: slot 4 is at 120 degrees, slot 5 of 16.
    assert_eq!((point.orbit, point.orbit_index), (Some(2), Some(5)));
    Ok(())
}

/// Each pinned `PoE` 1 tree has its art: the frames, backgrounds, orbits, and class starts, and the
/// icon of each node in a group.
#[test]
fn every_pinned_poe1_tree_has_art_for_its_nodes() -> Result<(), Box<dyn Error>> {
    let manifest = GameAssetManifest::from_path(&data_dir().join("assets/poe1/manifest.json"))?;
    for version in pinned_trees(Game::Poe1) {
        let art = manifest.trees.get(version).ok_or("no art")?;
        let has = |category: &str, key: &str| {
            art.sprites
                .get(category)
                .is_some_and(|sprites| sprites.contains_key(key))
        };
        for (category, key) in [
            ("frame", "PSSkillFrame"),
            ("frame", "NotableFrameUnallocated"),
            ("groupBackground", "PSGroupBackground1"),
            ("line", "Orbit1Normal"),
            ("startNode", "PSStartNodeBackgroundInactive"),
            ("ascendancy", "AscendancyFrameSmallNormal"),
            ("ascendancy", "ClassesJuggernaut"),
        ] {
            assert!(has(category, key), "{version} has no {category} {key}");
        }
        assert!(has("background", "Background1") || has("background", "Background2"));
        let path = data_dir().join(format!("tree-poe1-{version}.json"));
        let tree = PassiveTreeData::from_path(&path)?;
        for node in tree.nodes.iter().filter(|node| node.group_id.is_some()) {
            let category = match node.kind {
                NodeKind::Normal => "normalInactive",
                NodeKind::Notable => "notableInactive",
                NodeKind::Keystone => "keystoneInactive",
                _ => continue,
            };
            let icon = node.icon.as_deref().unwrap_or_default();
            assert!(
                has(category, icon),
                "{version} node {} has no icon",
                node.id
            );
        }
    }
    Ok(())
}

fn check_atlas_node(
    atlas: &AtlasTreeData,
    art: &pob_data_gen::assets::TreeVersionArt,
    version: &str,
    node: &pob_data_gen::tree::TreeNode,
) {
    for line in node
        .stats
        .iter()
        .chain(&node.reminder_text)
        .chain(&node.flavor_text)
        .chain(node.variants.iter().flat_map(|v| &v.stats))
        .chain(node.variants.iter().flat_map(|v| &v.reminder_text))
    {
        assert!(
            !line.contains('[') && !line.contains(']'),
            "{version} ({}) node {} still has bracket markup: {line}",
            atlas.variant,
            node.id
        );
    }
    if atlas.is_gateway(node.id) {
        return;
    }
    let category = match node.kind {
        NodeKind::Normal => "normalInactive",
        NodeKind::Notable => "notableInactive",
        NodeKind::Keystone => "keystoneInactive",
        NodeKind::Mastery => "mastery",
        _ => return,
    };
    let icon = node.icon.as_deref().unwrap_or_default();
    assert!(
        art.sprites
            .get(category)
            .is_some_and(|sprites| sprites.contains_key(icon)),
        "atlas {version} node {} ({}) missing {category} icon {icon:?}",
        node.id,
        node.name
    );
}

fn check_atlas_bundle(
    atlas: &AtlasTreeData,
    art: &pob_data_gen::assets::TreeVersionArt,
    version: &str,
) {
    assert_eq!(atlas.tree.game, Game::Poe1);
    assert_eq!(atlas.tree.tree_version, version);
    assert_eq!(atlas.tree.classes, [] as [pob_data_gen::tree::TreeClass; 0]);
    assert_eq!(atlas.points, 150);
    assert_eq!(atlas.gateways.len(), 2);
    assert!(atlas.choice_nodes().count() >= 30);
    for node in &atlas.tree.nodes {
        check_atlas_node(atlas, art, version, node);
    }
}

/// Every pinned `PoE` 1 Atlas tree version has Standard and Ruthless bundles, clean stat text,
/// matching graph structure, and complete Atlas sprite sheets in `data/assets/poe1/manifest.json`.
#[test]
fn every_pinned_poe1_atlas_tree_and_art_loads_from_data_directory() -> Result<(), Box<dyn Error>> {
    let pins = parse_pins(PINS)?;
    let poe1 = game_pin(&pins, Game::Poe1)?;
    let versions = poe1.atlas_tree_versions()?;
    assert!(!versions.is_empty(), "poe1 pins at least one atlas tree");

    let manifest = GameAssetManifest::from_path(&data_dir().join("assets/poe1/manifest.json"))?;
    for version in &versions {
        let art = manifest
            .atlas_trees
            .get(version)
            .ok_or_else(|| format!("missing atlas_trees[{version}] in manifest"))?;
        for rect in art.sprites.values().flat_map(|cat| cat.values()) {
            assert!(
                data_dir().join("assets/poe1").join(&rect.sheet).is_file(),
                "missing atlas sheet {}",
                rect.sheet
            );
        }

        let standard =
            AtlasTreeData::from_path(&data_dir().join(format!("atlas-poe1-{version}.json")))?;
        let ruthless = AtlasTreeData::from_path(
            &data_dir().join(format!("atlas-poe1-{version}_ruthless.json")),
        )?;
        assert_eq!(standard.variant, AtlasVariant::Standard);
        assert_eq!(ruthless.variant, AtlasVariant::Ruthless);
        assert_eq!(standard.start_node, ruthless.start_node);
        assert_eq!(standard.points, ruthless.points);
        assert_eq!(standard.gateways, ruthless.gateways);
        assert_eq!(standard.tree.nodes.len(), ruthless.tree.nodes.len());
        assert_ne!(standard.tree.nodes, ruthless.tree.nodes);

        check_atlas_bundle(&standard, art, version);
        check_atlas_bundle(&ruthless, art, version);
    }
    Ok(())
}

/// The fields that only `PoE 2` Atlas trees have stay out of the `PoE 1` bundles: each committed
/// bundle writes back byte for byte.
#[test]
fn poe1_atlas_bundles_write_back_unchanged() -> Result<(), Box<dyn Error>> {
    for name in ["atlas-poe1-3_30.json", "atlas-poe1-3_30_ruthless.json"] {
        let path = data_dir().join(name);
        let written = serde_json::to_string_pretty(&AtlasTreeData::from_path(&path)?)? + "\n";
        assert!(written == std::fs::read_to_string(&path)?, "{name} changed");
    }
    Ok(())
}
