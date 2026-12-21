//! Pre-1.0 base names in item text (`data.renamedBases` upstream).
//!
//! Upstream resolves an old base name to the renamed base when it parses an item
//! (`baseName = baseCandidates[1].name` in `Item.lua`), and `BuildRaw` then writes the new name.

use pob_data_gen::game_data::GameDataBundle;

use super::Rarity;
use super::spec::parse_spec;

const SEPARATOR: &str = "--------";

/// Pre-1.0 unique titles mapped to their 1.0 titles (`data.renamedUniques` upstream).
const RENAMED_UNIQUES: &[(&str, &str)] = &[
    ("Aerisvane's Wings", "Pledge of Absolution"),
    ("Horns of Bynden", "Horns of Brynden"),
    ("Infernoclasp", "Molten Tenet"),
    ("Kingsguard", "The Biting Gale"),
    ("The Dancing Mirage", "Vow of Naoma"),
];

/// Returns the current 1.0 title of a unique item whose title was renamed, or `title` unchanged.
#[must_use]
pub fn renamed_unique_title(title: &str) -> &str {
    RENAMED_UNIQUES
        .iter()
        .find_map(|&(old, new)| (old == title).then_some(new))
        .unwrap_or(title)
}

/// Returns `text` with each pre-1.0 base name replaced by its 1.0 name, or `None` when the text
/// has no old base name.
///
/// A normal or magic item has its base in the name line, which keeps its prefix and suffix. A rare
/// or unique item has its base in the line after the title and in the lines of its variant bases.
#[must_use]
pub fn with_current_base_names(text: &str, data: &GameDataBundle) -> Option<String> {
    if data.renamed_bases.is_empty() {
        return None;
    }
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    let (rarity, name_index) = header(&lines)?;
    let mut changed = false;
    if matches!(rarity, Rarity::Normal | Rarity::Magic) {
        let line = &mut lines[name_index];
        if let Some(new) = renamed_in_name(line, data) {
            *line = new;
            changed = true;
        }
    } else {
        for line in &mut lines[name_index + 1..] {
            if let Some(new) = renamed_base_line(line, data) {
                *line = new;
                changed = true;
            }
        }
    }
    changed.then(|| lines.join("\n"))
}

/// The rarity and the index of the name line, read as the parser reads the header.
fn header(lines: &[String]) -> Option<(Rarity, usize)> {
    let mut content = lines
        .iter()
        .enumerate()
        .map(|(index, line)| (index, line.trim()))
        .filter(|(_, line)| !line.is_empty())
        .peekable();
    content.next_if(|(_, line)| line.starts_with("Item Class:"));
    let rarity = content
        .next_if(|(_, line)| line.starts_with("Rarity:"))
        .and_then(|(_, line)| Rarity::from_name(line.trim_start_matches("Rarity:").trim()))
        .unwrap_or_default();
    content.next_if(|(_, line)| *line == SEPARATOR);
    let (index, _) = content.next()?;
    Some((rarity, index))
}

/// The name line of a normal or magic item with the longest base name that it contains renamed,
/// when that name is an old one.
fn renamed_in_name(line: &str, data: &GameDataBundle) -> Option<String> {
    let old = data.longest_base_name_in(line)?;
    let new = data.renamed_bases.get(old)?;
    Some(line.replacen(old, new, 1))
}

/// The base line of a rare or unique item with its old name replaced. The `{...}` tags of a
/// variant base line stay. `Superior` goes, as upstream writes only the base name.
fn renamed_base_line(line: &str, data: &GameDataBundle) -> Option<String> {
    let trimmed = line.trim();
    if trimmed == SEPARATOR || parse_spec(trimmed).is_some() {
        return None;
    }
    let content_at = tags_len(trimmed);
    let (tags, content) = trimmed.split_at(content_at);
    let base = content.strip_prefix("Superior ").unwrap_or(content);
    let new = data.renamed_bases.get(base).or_else(|| {
        let without_suffix = base.strip_suffix(')')?.rsplit_once(" (")?.0;
        data.renamed_bases.get(without_suffix)
    })?;
    Some(format!("{tags}{new}"))
}

/// Length of the leading `{...}` tags of a line.
fn tags_len(line: &str) -> usize {
    let mut at = 0;
    while line[at..].starts_with('{') {
        let Some(end) = line[at..].find('}') else {
            break;
        };
        at += end + 1;
    }
    at
}
