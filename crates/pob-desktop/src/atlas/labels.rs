//! The text of the Atlas tool: tree versions, points, loadouts, document names, and the values of
//! stat totals.

use pob_build::atlas::AtlasVariant;
use pob_build::atlas::planner::AtlasPoints;

use crate::header::game_metadata::display_build_name;

/// The name of an unsaved atlas tree.
pub const UNNAMED_ATLAS_TREE: &str = "Unnamed atlas tree";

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

/// Splits the value at the start of a stat total, such as `12%` or `+1`, from the rest of the
/// line. A line that does not start with a value has none.
#[must_use]
pub fn split_leading_value(text: &str) -> (Option<&str>, &str) {
    let Some((first, rest)) = text.split_once(' ') else {
        return (None, text);
    };
    let is_number = first
        .trim_start_matches(['+', '-'])
        .trim_end_matches('%')
        .parse::<f64>()
        .is_ok();
    if is_number && (first.starts_with('+') || first.ends_with('%')) {
        (Some(first), rest)
    } else {
        (None, text)
    }
}

#[cfg(test)]
mod tests {
    use pob_build::atlas::AtlasVariant;
    use pob_build::atlas::planner::AtlasPoints;

    use super::{document_label, loadout_label, points_label, split_leading_value, tree_label};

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
    fn splits_only_summed_values_from_the_start_of_a_line() {
        assert_eq!(
            split_leading_value("12% increased Quantity of Items found in your Maps"),
            (
                Some("12%"),
                "increased Quantity of Items found in your Maps"
            )
        );
        assert_eq!(
            split_leading_value("+1 to Monster Level"),
            (Some("+1"), "to Monster Level")
        );
        assert_eq!(
            split_leading_value("0.5% chance for Maps to drop"),
            (Some("0.5%"), "chance for Maps to drop")
        );
        // Counts, tiers, and words stay in the line.
        assert_eq!(
            split_leading_value("3 additional Rogue Exiles"),
            (None, "3 additional Rogue Exiles")
        );
        assert_eq!(
            split_leading_value("Maps have Tier 16+ Modifiers (×2)"),
            (None, "Maps have Tier 16+ Modifiers (×2)")
        );
    }
}
