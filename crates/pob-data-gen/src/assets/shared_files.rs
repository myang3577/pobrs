//! Shares the tree files that several tree versions have with the same name and content: each
//! version exports its art into `tree/<version>/`, and a file that shows the same image as the
//! file of an earlier version is removed and referenced at the earlier path. A file in the live
//! tree directory, which the next export writes again from the game install, is never the shared
//! file: a frozen tree that pointed at it would show the art of a later client.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

use super::manifest::TreeVersionArt;
use super::png_content::png_display_content;

/// Every exported file that the tree art references, sorted.
fn referenced_files(trees: &BTreeMap<String, TreeVersionArt>) -> BTreeSet<String> {
    let mut files = BTreeSet::new();
    for art in trees.values() {
        for sprites in art.sprites.values() {
            files.extend(sprites.values().map(|rect| rect.sheet.clone()));
        }
        files.extend(art.images.values().cloned());
    }
    files
}

/// The content of an exported file that its display depends on.
fn read_content(path: &Path) -> Result<Vec<u8>, String> {
    let bytes =
        fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    let is_png = path.extension().is_some_and(|ext| ext == "png");
    Ok(is_png
        .then(|| png_display_content(&bytes))
        .flatten()
        .unwrap_or(bytes))
}

fn content_hash(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// The path of a file below its version directory: `orbits/a.png` for `tree/0_5/orbits/a.png`.
fn path_in_version(rel: &str) -> &str {
    rel.splitn(3, '/').nth(2).unwrap_or(rel)
}

/// Maps each file that shows the same image as an earlier file of the same name to the earlier
/// file. The files under `live_dir` come after all other files.
fn duplicates(
    files: &BTreeSet<String>,
    live_dir: Option<&str>,
    out_dir: &Path,
) -> Result<BTreeMap<String, String>, String> {
    let is_live = |rel: &str| live_dir.is_some_and(|dir| rel.starts_with(dir));
    let (live, frozen): (Vec<&String>, Vec<&String>) = files.iter().partition(|rel| is_live(rel));
    let mut by_hash: BTreeMap<(&str, u64), Vec<&String>> = BTreeMap::new();
    let mut moved = BTreeMap::new();
    for rel in frozen.into_iter().chain(live) {
        let content = read_content(&out_dir.join(rel))?;
        let key = (path_in_version(rel), content_hash(&content));
        let candidates = by_hash.entry(key).or_default();
        let mut first = None;
        for candidate in candidates.iter() {
            if read_content(&out_dir.join(candidate))? == content {
                first = Some(*candidate);
                break;
            }
        }
        match first {
            Some(first) => {
                moved.insert(rel.clone(), first.clone());
            }
            None => candidates.push(rel),
        }
    }
    Ok(moved)
}

/// Removes the directories under `dir` that the removal of files left empty.
fn remove_empty_dirs(dir: &Path) -> Result<bool, String> {
    let entries =
        fs::read_dir(dir).map_err(|err| format!("failed to read {}: {err}", dir.display()))?;
    let mut empty = true;
    for entry in entries {
        let path = entry
            .map_err(|err| format!("failed to read entry in {}: {err}", dir.display()))?
            .path();
        if !path.is_dir() || !remove_empty_dirs(&path)? {
            empty = false;
        }
    }
    if empty {
        fs::remove_dir(dir).map_err(|err| format!("failed to remove {}: {err}", dir.display()))?;
    }
    Ok(empty)
}

/// Removes each tree file under `subdir` (`"tree"` or `"atlas"`) whose content an earlier version
/// already has, and points its references at the earlier file. `live_dir` (such as
/// `tree/1_0/`) is the directory of the tree that the export writes from the game install.
pub(crate) fn share_identical_tree_files(
    trees: &mut BTreeMap<String, TreeVersionArt>,
    subdir: &str,
    live_dir: Option<&str>,
    out_dir: &Path,
) -> Result<(), String> {
    let moved = duplicates(&referenced_files(trees), live_dir, out_dir)?;
    if moved.is_empty() {
        return Ok(());
    }
    let repoint = |path: &mut String| {
        if let Some(first) = moved.get(path.as_str()) {
            path.clone_from(first);
        }
    };
    for art in trees.values_mut() {
        for rect in art.sprites.values_mut().flat_map(BTreeMap::values_mut) {
            repoint(&mut rect.sheet);
        }
        art.images.values_mut().for_each(repoint);
    }
    for rel in moved.keys() {
        let path = out_dir.join(rel);
        fs::remove_file(&path)
            .map_err(|err| format!("failed to remove {}: {err}", path.display()))?;
    }
    let tree_dir = out_dir.join(subdir);
    if tree_dir.is_dir() {
        remove_empty_dirs(&tree_dir)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::path_in_version;

    #[test]
    fn files_compare_by_their_path_below_the_version() {
        assert_eq!(path_in_version("tree/0_5/orbits/a.png"), "orbits/a.png");
        assert_eq!(path_in_version("tree/3_30/skills-3.jpg"), "skills-3.jpg");
    }
}
