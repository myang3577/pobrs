//! The text of the Atlas tool: tree versions, points, loadouts, document names, and the numbers of
//! stat totals.

use std::ops::Range;

use gpui::{Hsla, rgb};
use pob_build::atlas::AtlasVariant;
use pob_build::atlas::planner::AtlasPoints;

use crate::header::game_metadata::display_build_name;

/// The name of an unsaved atlas tree.
pub const UNNAMED_ATLAS_TREE: &str = "Unnamed atlas tree";

/// Display name of one tree of a multi-tree Atlas (`"Core"` for the main tree).
#[must_use]
pub fn atlas_tree_name(name: Option<&str>) -> &str {
    name.unwrap_or("Core")
}

/// Stable lowercase slug for one tree of a multi-tree Atlas (`"core"` for the main tree).
#[must_use]
pub fn atlas_tree_slug(subtree_id: Option<&str>) -> String {
    subtree_id.map_or_else(|| "core".to_owned(), str::to_ascii_lowercase)
}

/// Accent dot color for one tree of a multi-tree `PoE` 2 Atlas (pills bar and grouped totals).
#[must_use]
pub fn atlas_tree_color(subtree_id: Option<&str>) -> Hsla {
    match subtree_id {
        None => rgb(0x00e0_b25a).into(),
        Some("Ritual") => rgb(0x00d2_6b5a).into(),
        Some("Abyss") => rgb(0x008f_7ad8).into(),
        Some("Expedition") => rgb(0x005f_b0a8).into(),
        Some("Delirium") => rgb(0x00b8_b8b8).into(),
        Some("Breach") => rgb(0x00c3_6ad0).into(),
        Some("Incursion") => rgb(0x00d8_a24a).into(),
        Some(_) => rgb(0x009a_9a9a).into(),
    }
}

/// The tree of an atlas tree: `3.30` for Standard `3_30`, `3.30 Ruthless` for Ruthless.
#[must_use]
pub fn tree_label(version: &str, variant: AtlasVariant) -> String {
    let release = version.replace('_', ".");
    match variant {
        AtlasVariant::Standard => release,
        AtlasVariant::Ruthless => format!("{release} {}", variant.display_name()),
    }
}

/// The used points and the budget: `88 / 150`.
#[must_use]
pub fn points_label(points: AtlasPoints) -> String {
    format!("{} / {}", points.used, points.budget)
}

/// The name of an atlas tree: the last part of its saved path, or [`UNNAMED_ATLAS_TREE`].
#[must_use]
pub fn document_label(saved_name: Option<&str>) -> &str {
    saved_name.map_or(UNNAMED_ATLAS_TREE, display_build_name)
}

/// The active loadout: `Loadout 2 of 3 · Bossing`.
#[must_use]
pub fn loadout_label(index: usize, count: usize, name: &str) -> String {
    format!("Loadout {} of {count} · {name}", index + 1)
}

/// The byte ranges of the numbers in a stat total, such as `12%`, `+1`, or `0.5`, with their sign
/// and percent sign. A number starts the line or follows a space or `(`, so the count of a
/// repeated line, as in `(×2)`, is not one.
#[must_use]
pub fn number_ranges(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut ranges = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let starts_word = index == 0 || matches!(bytes[index - 1], b' ' | b'(');
        let sign = usize::from(matches!(bytes[index], b'+' | b'-'));
        let digits = count_digits(&bytes[index + sign..]);
        if !starts_word || digits == 0 {
            index += 1;
            continue;
        }
        let mut end = index + sign + digits;
        if bytes.get(end) == Some(&b'.') {
            let fraction = count_digits(&bytes[end + 1..]);
            if fraction > 0 {
                end += 1 + fraction;
            }
        }
        if bytes.get(end) == Some(&b'%') {
            end += 1;
        }
        ranges.push(index..end);
        index = end;
    }
    ranges
}

fn count_digits(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count()
}

#[cfg(test)]
mod tests {
    use pob_build::atlas::AtlasVariant;
    use pob_build::atlas::planner::AtlasPoints;

    use super::{document_label, loadout_label, number_ranges, points_label, tree_label};

    #[test]
    fn labels_name_the_tree_points_loadout_and_document() {
        assert_eq!(tree_label("3_30", AtlasVariant::Standard), "3.30");
        assert_eq!(tree_label("3_30", AtlasVariant::Ruthless), "3.30 Ruthless");
        let points = AtlasPoints {
            used: 88,
            budget: 150,
        };
        assert_eq!(points_label(points), "88 / 150");
        assert_eq!(loadout_label(1, 3, "Bossing"), "Loadout 2 of 3 · Bossing");
        assert_eq!(document_label(Some("League/Mapping")), "Mapping");
        assert_eq!(document_label(None), "Unnamed atlas tree");
    }

    #[test]
    fn finds_the_numbers_of_a_stat_total() {
        let numbers = |text: &str| -> Vec<String> {
            number_ranges(text)
                .into_iter()
                .map(|range| text[range].to_owned())
                .collect()
        };
        assert_eq!(
            numbers("12% increased Quantity of Items found in your Maps"),
            ["12%"]
        );
        assert_eq!(numbers("+1 to Monster Level"), ["+1"]);
        assert_eq!(
            numbers("Maps have 0.5% chance to contain 3 additional Rogue Exiles"),
            ["0.5%", "3"]
        );
        assert_eq!(numbers("Gain -10% (12 seconds)"), ["-10%", "12"]);
        // The count of a repeated line and the digits inside words are not values.
        assert_eq!(numbers("Maps have Tier 16+ Modifiers (×2)"), ["16"]);
        assert_eq!(numbers("Delirium Encounters in T17 Maps"), [""; 0]);
    }
}
