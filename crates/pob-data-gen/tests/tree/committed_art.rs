//! Verifies that every art key referenced by every committed passive tree bundle resolves in
//! `data/assets/<game>/manifest.json` and that every referenced sheet file exists on disk.

use std::error::Error;
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_data_gen::assets::{GameAssetManifest, TreeVersionArt};
use pob_data_gen::extract::pins::{game_pin, parse_pins};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

const PINS: &str = include_str!("../../../../docs/upstream-pins.toml");

const POE2_REQUIRED_CORE_SPRITES: &[(&str, &str)] = &[
    ("frame", "PSSkillFrame"),
    ("frame", "PSSkillFrameActive"),
    ("frame", "PSSkillFrameHighlighted"),
    ("frame", "NotableFrameUnallocated"),
    ("frame", "NotableFrameAllocated"),
    ("frame", "NotableFrameCanAllocate"),
    ("frame", "KeystoneFrameUnallocated"),
    ("frame", "KeystoneFrameAllocated"),
    ("frame", "KeystoneFrameCanAllocate"),
    ("frame", "JewelFrameUnallocated"),
    ("frame", "JewelFrameAllocated"),
    ("frame", "JewelFrameCanAllocate"),
    ("frame", "AscendancyMiddle"),
    ("groupBackground", "BGTree"),
    ("groupBackground", "BGTreeActive"),
];

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

fn has_sprite(art: &TreeVersionArt, category: &str, key: &str) -> bool {
    art.sprites
        .get(category)
        .is_some_and(|sprites| sprites.contains_key(key))
}

fn assert_sprite_in(art: &TreeVersionArt, categories: &[&str], key: &str, context: &str) {
    for &cat in categories {
        assert!(
            has_sprite(art, cat, key),
            "{context}: missing {cat} '{key}'"
        );
    }
}

fn assert_sheets_exist(assets_dir: &Path, art: &TreeVersionArt, label: &str) {
    for rect in art.sprites.values().flat_map(|cat| cat.values()) {
        assert!(
            assets_dir.join(&rect.sheet).is_file(),
            "{label}: missing sheet {}",
            rect.sheet
        );
    }
    for rel in art.images.values() {
        assert!(
            assets_dir.join(rel).is_file(),
            "{label}: missing standalone image {rel}"
        );
    }
}

fn check_poe2_node_variants(version: &str, art: &TreeVersionArt, node: &TreeNode) {
    for (idx, variant) in node.variants.iter().enumerate() {
        if let Some(icon) = variant.icon.as_deref() {
            let ctx = format!(
                "poe2 {version} node {} variant {}",
                node.id, variant.effect_id
            );
            assert_sprite_in(art, &["skills", "skillsDisabled"], icon, &ctx);
        }
        if node.quest_reward {
            let number = format!("GoldenNumber{}", idx + 1);
            let ctx = format!("poe2 {version} quest node {}", node.id);
            assert_sprite_in(art, &["frame"], &number, &ctx);
        }
    }
}

fn check_poe2_node_art(version: &str, art: &TreeVersionArt, node: &TreeNode) {
    let ctx = format!("poe2 {version} node {} ({})", node.id, node.name);
    let has_icon = node.kind != NodeKind::JewelSocket
        && !node.contain_jewel_socket
        && !matches!(node.kind, NodeKind::ClassStart | NodeKind::AscendancyStart);
    if has_icon && let Some(icon) = node.icon.as_deref() {
        assert_sprite_in(art, &["skills", "skillsDisabled"], icon, &ctx);
    }
    let overlays = node
        .node_overlay
        .iter()
        .chain(node.replacement_overlays.values());
    for overlay in overlays {
        for key in [&overlay.alloc, &overlay.path, &overlay.unalloc] {
            assert_sprite_in(art, &["frame", "frameDisabled"], key, &ctx);
        }
    }
    if let Some(effect) = node.active_effect_image.as_deref() {
        assert_sprite_in(art, &["masteryActiveEffect"], effect, &ctx);
    }
    check_poe2_node_variants(version, art, node);
    for oil in &node.recipe {
        assert_sprite_in(art, &["oils"], oil, &ctx);
    }
    if let Some(conn) = node.connection_art.as_deref() {
        let key = format!("{conn}LineConnectorNormal");
        assert!(
            art.images.contains_key(&key),
            "{ctx}: missing connection art '{key}'"
        );
    }
}

fn check_poe2_tree_classes(version: &str, art: &TreeVersionArt, tree: &PassiveTreeData) {
    for class in &tree.classes {
        if let Some(bg) = &class.background {
            let ctx = format!("poe2 {version} class {}", class.name);
            assert_sprite_in(art, &["ascendancyBackground"], &bg.image, &ctx);
        }
        for asc in &class.ascendancies {
            if let Some(bg) = &asc.background {
                let ctx = format!("poe2 {version} ascendancy {}", asc.name);
                assert_sprite_in(art, &["ascendancyBackground"], &bg.image, &ctx);
            }
        }
    }
}

fn check_poe2_tree_version(
    assets_dir: &Path,
    version: &str,
    art: &TreeVersionArt,
) -> Result<(), Box<dyn Error>> {
    assert_sheets_exist(assets_dir, art, &format!("poe2 {version}"));
    for &(category, key) in POE2_REQUIRED_CORE_SPRITES {
        assert_sprite_in(art, &[category], key, &format!("poe2 {version}"));
    }

    let tree = PassiveTreeData::from_path(&data_dir().join(format!("tree-poe2-{version}.json")))?;
    check_poe2_tree_classes(version, art, &tree);
    for opt in &tree.attribute_options {
        if let Some(icon) = opt.icon.as_deref() {
            let ctx = format!("poe2 {version} attribute '{}'", opt.name);
            assert_sprite_in(art, &["skills", "skillsDisabled"], icon, &ctx);
        }
    }
    for node in tree.nodes.iter().filter(|node| node.group_id.is_some()) {
        check_poe2_node_art(version, art, node);
    }
    for img in &tree.image_nodes {
        let ctx = format!("poe2 {version} image node {}", img.id);
        assert_sprite_in(art, &["masteryActiveEffect"], &img.image, &ctx);
    }
    Ok(())
}

/// Every art key in every committed `PoE` 2 tree (`0_1`..`1_0`) resolves in
/// `data/assets/poe2/manifest.json` and every referenced sheet file exists on disk.
#[test]
fn every_pinned_poe2_tree_art_key_resolves() -> Result<(), Box<dyn Error>> {
    let pins = parse_pins(PINS)?;
    let poe2 = game_pin(&pins, Game::Poe2)?;
    let assets_dir = data_dir().join("assets/poe2");
    let manifest = GameAssetManifest::from_path(&assets_dir.join("manifest.json"))?;

    for version in &poe2.trees {
        let art = manifest
            .trees
            .get(version)
            .ok_or_else(|| format!("poe2 manifest has no tree {version}"))?;
        check_poe2_tree_version(&assets_dir, version, art)?;
    }
    Ok(())
}

fn check_poe1_mastery_art(version: &str, art: &TreeVersionArt, node: &TreeNode) {
    if let Some(icon) = node.inactive_icon.as_deref() {
        assert!(
            has_sprite(art, "masteryInactive", icon) || has_sprite(art, "mastery", icon),
            "poe1 {version} mastery {} missing inactive icon '{icon}'",
            node.id
        );
    }
    if let Some(icon) = node.active_icon.as_deref() {
        assert!(
            has_sprite(art, "masteryActiveSelected", icon) || has_sprite(art, "mastery", icon),
            "poe1 {version} mastery {} missing active icon '{icon}'",
            node.id
        );
    }
    if let Some(effect) = node.active_effect_image.as_deref() {
        let ctx = format!("poe1 {version} mastery {}", node.id);
        assert_sprite_in(art, &["masteryActiveEffect"], effect, &ctx);
    }
}

fn check_poe1_node_art(version: &str, art: &TreeVersionArt, node: &TreeNode) {
    let categories: &[&str] = match node.kind {
        NodeKind::Normal => &["normalActive", "normalInactive"],
        NodeKind::Notable => &["notableActive", "notableInactive"],
        NodeKind::Keystone => &["keystoneActive", "keystoneInactive"],
        NodeKind::Mastery => {
            check_poe1_mastery_art(version, art, node);
            return;
        }
        _ => return,
    };
    if let Some(icon) = node.icon.as_deref() {
        let ctx = format!("poe1 {version} node {}", node.id);
        assert_sprite_in(art, categories, icon, &ctx);
    }
}

/// Every art key in every committed `PoE` 1 tree resolves in `data/assets/poe1/manifest.json`
/// and every referenced sheet file exists on disk.
#[test]
fn every_pinned_poe1_tree_art_key_resolves() -> Result<(), Box<dyn Error>> {
    let pins = parse_pins(PINS)?;
    let poe1 = game_pin(&pins, Game::Poe1)?;
    let assets_dir = data_dir().join("assets/poe1");
    let manifest = GameAssetManifest::from_path(&assets_dir.join("manifest.json"))?;

    for version in &poe1.trees {
        let art = manifest
            .trees
            .get(version)
            .ok_or_else(|| format!("poe1 manifest has no tree {version}"))?;
        assert_sheets_exist(&assets_dir, art, &format!("poe1 {version}"));
        let tree =
            PassiveTreeData::from_path(&data_dir().join(format!("tree-poe1-{version}.json")))?;
        for node in tree.nodes.iter().filter(|node| node.group_id.is_some()) {
            check_poe1_node_art(version, art, node);
        }
    }
    Ok(())
}
