//! Document-agnostic path, breadcrumb, natural sort, move validation, and collision naming rules.

use std::cmp::Ordering;
use std::collections::HashSet;

use super::{EntryId, EntryKind};

/// Validation hint shown whenever a document or folder name contains `/`.
pub const NAME_SEPARATOR_HINT: &str =
    "Names can't contain \"/\". Pick a folder from the list instead.";

/// Returns the parent folder of `path`, or `""` for a root-level entry.
#[must_use]
pub fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// Returns the final path segment (name without parent folders).
#[must_use]
pub fn name_of(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

/// Joins a folder path and a child name with `/`.
#[must_use]
pub fn join_path(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

/// Whether `name` contains a path separator (`/`).
#[must_use]
pub fn has_separator(name: &str) -> bool {
    name.contains('/')
}

/// Cumulative `(label, path)` breadcrumb segments for `folder` under `root_name`.
#[must_use]
pub fn breadcrumbs(root_name: &str, folder: &str) -> Vec<(String, String)> {
    let mut crumbs = vec![(root_name.to_owned(), String::new())];
    let mut current = String::new();
    for segment in folder.split('/').filter(|s| !s.is_empty()) {
        current = join_path(&current, segment);
        crumbs.push((segment.to_owned(), current.clone()));
    }
    crumbs
}

/// Natural string comparator matching upstream `naturalSortCompare`.
///
/// Splits strings into alternating non-digit text and ASCII digit runs. When either remaining
/// suffix contains no digits, the whole remaining strings compare case-insensitively then
/// case-sensitively. Digit runs compare numerically first, then lexicographically (`"02" < "2"`).
#[must_use]
pub fn compare_natural(left: &str, right: &str) -> Ordering {
    let mut l_rest = left;
    let mut r_rest = right;
    loop {
        let (l_text, l_num, l_tail) = split_natural_chunk(l_rest);
        let (r_text, r_num, r_tail) = split_natural_chunk(r_rest);
        if l_num.is_empty() || r_num.is_empty() {
            return compare_case_last(l_rest, r_rest);
        }
        let ord = compare_case_last(l_text, r_text)
            .then_with(|| compare_digit_runs(l_num, r_num))
            .then_with(|| l_num.cmp(r_num));
        if ord != Ordering::Equal {
            return ord;
        }
        l_rest = l_tail;
        r_rest = r_tail;
    }
}

/// Compares the names of two document paths in natural order, and then their folders.
#[must_use]
pub fn compare_documents(left: &str, right: &str) -> Ordering {
    compare_natural(name_of(left), name_of(right)).then_with(|| compare_natural(left, right))
}

fn compare_case_last(left: &str, right: &str) -> Ordering {
    left.to_uppercase()
        .cmp(&right.to_uppercase())
        .then_with(|| left.cmp(right))
}

fn split_natural_chunk(input: &str) -> (&str, &str, &str) {
    let text_end = input
        .find(|c: char| c.is_ascii_digit())
        .unwrap_or(input.len());
    let text = &input[..text_end];
    let after_text = &input[text_end..];
    let num_end = after_text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(after_text.len());
    let num = &after_text[..num_end];
    let rest = &after_text[num_end..];
    (text, num, rest)
}

fn compare_digit_runs(left: &str, right: &str) -> Ordering {
    let l_trim = left.trim_start_matches('0');
    let r_trim = right.trim_start_matches('0');
    l_trim
        .len()
        .cmp(&r_trim.len())
        .then_with(|| l_trim.cmp(r_trim))
}

/// Whether `entry` can be moved or copied directly into `target_folder`.
#[must_use]
pub fn can_move_to(entry: &EntryId, target_folder: &str) -> bool {
    if folder_of(&entry.path) == target_folder {
        return false;
    }
    match entry.kind {
        EntryKind::Document => true,
        EntryKind::Folder => !is_self_or_descendant(&entry.path, target_folder),
    }
}

/// Whether `folder` is `ancestor` or a subfolder under `ancestor`.
#[must_use]
pub fn is_self_or_descendant(ancestor: &str, folder: &str) -> bool {
    format!("{folder}/").starts_with(&format!("{ancestor}/"))
}

/// Computes the destination path when copying or moving `entry` into `target_folder`.
///
/// Colliding document names receive `[2]`, `[3]`, ... suffixes; folders keep their name without a
/// numeric suffix.
#[must_use]
pub fn destination_path<'a>(
    existing_documents: impl IntoIterator<Item = &'a str>,
    entry: &EntryId,
    target_folder: &str,
) -> String {
    let base_name = name_of(&entry.path);
    let candidate = join_path(target_folder, base_name);
    if entry.kind == EntryKind::Folder {
        return candidate;
    }
    let taken: HashSet<&str> = existing_documents.into_iter().collect();
    if !taken.contains(candidate.as_str()) {
        return candidate;
    }
    let mut suffix = 2_u32;
    loop {
        let next = join_path(target_folder, &format!("{base_name}[{suffix}]"));
        if !taken.contains(next.as_str()) {
            return next;
        }
        suffix = suffix.saturating_add(1);
    }
}

/// Whether `folder_path` contains no saved documents and no subfolders.
#[must_use]
pub fn is_empty_folder<'a>(
    documents: impl IntoIterator<Item = &'a str>,
    folders: impl IntoIterator<Item = &'a str>,
    folder_path: &str,
) -> bool {
    let prefix = join_path(folder_path, "");
    let has_document = documents.into_iter().any(|path| path.starts_with(&prefix));
    let has_folder = folders
        .into_iter()
        .any(|path| path != folder_path && path.starts_with(&prefix));
    !has_document && !has_folder
}

/// Valid destination folder paths for renaming or copying `entry` (excluding `""` root).
#[must_use]
pub fn target_folders<'a>(
    folders: impl IntoIterator<Item = &'a str>,
    entry: &EntryId,
) -> Vec<String> {
    folders
        .into_iter()
        .filter(|folder| {
            entry.kind == EntryKind::Document || !is_self_or_descendant(&entry.path, folder)
        })
        .map(str::to_owned)
        .collect()
}
