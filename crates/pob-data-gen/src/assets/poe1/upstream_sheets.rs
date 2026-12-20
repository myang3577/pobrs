//! The sheets of a `PoE 1` tree version without a GGG export, from upstream `TreeData/`: the
//! `sprites.lua` sheets from 3.25, and the sheets of `tree.lua` before.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::image_size::image_size;
use super::{RawPoe1Sheet, TreeSheetCopy};
use crate::assets::manifest::TreeSprites;

/// Parses a plain `<major>_<minor>` tree version directory name. Variant trees such as
/// `3_25_ruthless` or `3_25_alternate` return `None`.
fn parse_tree_version(name: &str) -> Option<(u32, u32)> {
    let (major, minor) = name.split_once('_')?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// Lists `<version>/<basename>` files in plain sibling version directories, newest first.
fn collect_sibling_sheets(tree_root: &Path, tree_version: &str, basename: &str) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(tree_root) else {
        return Vec::new();
    };
    let mut siblings: Vec<((u32, u32), PathBuf)> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .filter_map(|dir| {
            let name = dir.file_name()?.to_str()?;
            if name == tree_version {
                return None;
            }
            let version = parse_tree_version(name)?;
            let candidate = dir.join(basename);
            candidate.is_file().then_some((version, candidate))
        })
        .collect();
    siblings.sort_by_key(|(version, _)| std::cmp::Reverse(*version));
    siblings.into_iter().map(|(_, path)| path).collect()
}

/// Resolves a `PoE 1` sprite sheet file inside `TreeData/<ver>/`, `TreeData/`, or sibling versions.
///
/// Upstream `3_30/sprites.lua` references `jewel-3.png` and `jewel-radius.png`, which are stored
/// in `TreeData/3_29/` rather than `TreeData/3_30/`, and `3_19/tree.lua` references the frame and
/// background sheets of `TreeData/3_20/`. The fallback takes the newest plain sibling
/// version whose sheet has the exact expected `(w, h)`, so a resized or variant sheet never
/// silently replaces it.
fn resolve_poe1_sheet(
    pob_src: &Path,
    tree_version: &str,
    basename: &str,
    expected_w: u32,
    expected_h: u32,
) -> Result<PathBuf, String> {
    let tree_root = pob_src.join("TreeData");
    let primary = tree_root.join(tree_version).join(basename);
    if primary.is_file() {
        return Ok(primary);
    }
    let root_candidate = tree_root.join(basename);
    if root_candidate.is_file() {
        return Ok(root_candidate);
    }
    collect_sibling_sheets(&tree_root, tree_version, basename)
        .into_iter()
        .find(|candidate| image_size(candidate) == Some((expected_w, expected_h)))
        .ok_or_else(|| {
            format!(
                "missing PoE 1 sprite sheet '{basename}' ({expected_w}x{expected_h}) under {}",
                tree_root.display()
            )
        })
}

/// Copies the upstream `sheets` of tree `version` into `<out_dir>/tree/<version>/` and returns
/// their sprites.
pub(super) fn export_upstream_tree_sheets(
    version: &str,
    sheets: &BTreeMap<String, RawPoe1Sheet>,
    pob_src: &Path,
    out_dir: &Path,
) -> Result<TreeSprites, String> {
    let mut copy = TreeSheetCopy::new(version, out_dir);
    for (category, sheet) in sheets {
        copy.add(category, &sheet.filename, &sheet.coords, |base| {
            resolve_poe1_sheet(pob_src, version, base, sheet.w, sheet.h)
        })?;
    }
    Ok(copy.sprites)
}
