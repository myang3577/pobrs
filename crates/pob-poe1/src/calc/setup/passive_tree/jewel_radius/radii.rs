//! The jewel radii of a passive tree version (upstream `Data.lua` `jewelRadii` and
//! `setJewelRadiiGlobally`). Trees up to 3.15 use the radii from before the 3.16 change.

use pob_data_gen::game_data::JewelRadiusDef;
use pob_data_gen::tree::PassiveTreeData;

/// One radius: label, inner and outer radius in tree units, and preview color.
type Radius = (&'static str, f64, f64, &'static str);

/// Upstream `data.jewelRadii["3_15"]`. The last two rings are the same, as upstream has them.
const RADII_3_15: [Radius; 8] = [
    ("Small", 0.0, 800.0, "#bb6600"),
    ("Medium", 0.0, 1200.0, "#66ffcc"),
    ("Large", 0.0, 1500.0, "#2222cc"),
    ("Variable", 850.0, 1100.0, "#d35400"),
    ("Variable", 1150.0, 1400.0, "#66ffcc"),
    ("Variable", 1450.0, 1700.0, "#2222cc"),
    ("Variable", 1750.0, 2000.0, "#c100ff"),
    ("Variable", 1750.0, 2000.0, "#c100ff"),
];

/// Upstream `data.jewelRadii["3_16"]`.
const RADII_3_16: [Radius; 10] = [
    ("Small", 0.0, 960.0, "#bb6600"),
    ("Medium", 0.0, 1440.0, "#66ffcc"),
    ("Large", 0.0, 1800.0, "#2222cc"),
    ("Very Large", 0.0, 2400.0, "#c100ff"),
    ("Massive", 0.0, 2880.0, "#0b9300"),
    ("Variable", 960.0, 1320.0, "#d35400"),
    ("Variable", 1320.0, 1680.0, "#66ffcc"),
    ("Variable", 1680.0, 2040.0, "#2222cc"),
    ("Variable", 2040.0, 2400.0, "#c100ff"),
    ("Variable", 2400.0, 2880.0, "#0b9300"),
];

/// The ring sizes of `Only affects Passives in <size> Ring` and their 1-based radius index
/// (`ModParser.lua:5338-5342`).
const VARIABLE_RING_INDEX: [(&str, usize); 5] = [
    ("small", 6),
    ("medium", 7),
    ("large", 8),
    ("very large", 9),
    ("massive", 10),
];

/// The radii of the tree `version`: `3_15` for a version up to 3.15, else `3_16`.
fn radii_of(version: &str) -> &'static [Radius] {
    let mut numbers = version.split('_').map(str::parse::<u32>);
    match (numbers.next(), numbers.next()) {
        (Some(Ok(major)), Some(Ok(minor))) if major <= 3 && minor <= 15 => &RADII_3_15,
        _ => &RADII_3_16,
    }
}

/// All jewel radii of the tree `version`, in upstream `data.jewelRadius` order and tree units.
#[must_use]
pub fn jewel_radii(version: &str) -> Vec<JewelRadiusDef> {
    radii_of(version)
        .iter()
        .map(|&(label, inner, outer, color)| JewelRadiusDef {
            label: label.to_owned(),
            inner,
            outer,
            color: color.to_owned(),
            increased: false,
        })
        .collect()
}

/// Returns the inner and outer radius of a jewel on `tree`. A fixed label names the first radius
/// of that label. A `Variable` jewel takes the radius at the index of its
/// `Only affects Passives in <size> Ring` line. The tree may have no radius of that label or index.
pub(in crate::calc::setup::passive_tree) fn jewel_ring(
    tree: &PassiveTreeData,
    label: &str,
    lines: &[String],
) -> Option<(f64, f64)> {
    let radii = radii_of(&tree.tree_version);
    let label = label.trim();
    let radius = if label == "Variable" {
        let index = lines.iter().rev().find_map(|line| {
            let lower = line.trim().to_lowercase();
            let size = lower
                .strip_prefix("only affects passives in ")?
                .strip_suffix(" ring")?;
            VARIABLE_RING_INDEX
                .iter()
                .find(|(name, _)| *name == size)
                .map(|&(_, index)| index)
        })?;
        radii.get(index - 1)?
    } else {
        radii.iter().find(|(name, ..)| *name == label)?
    };
    Some((radius.1, radius.2))
}

#[cfg(test)]
mod tests {
    use super::{jewel_radii, jewel_ring};
    use pob_data_gen::tree::PassiveTreeData;

    fn tree(version: &str) -> Result<PassiveTreeData, serde_json::Error> {
        serde_json::from_value(serde_json::json!({
            "game": "poe1", "tree_version": version, "upstream_commit": "t", "groups": [],
            "mastery_effects": {}, "classes": [], "nodes": []
        }))
    }

    #[test]
    fn trees_up_to_3_15_use_the_old_radii() -> Result<(), serde_json::Error> {
        let ring = |version: &str, label: &str, line: &str| {
            let lines = [line.to_owned()];
            Ok::<_, serde_json::Error>(jewel_ring(&tree(version)?, label, &lines))
        };
        for version in ["2_6", "3_6", "3_15"] {
            assert_eq!(
                ring(version, "Large", "")?,
                Some((0.0, 1500.0)),
                "{version}"
            );
            assert_eq!(ring(version, "Very Large", "")?, None, "{version}");
            // Upstream indexes the old radii with the new ring indexes 6 to 10.
            let small = "Only affects Passives in Small Ring";
            assert_eq!(ring(version, "Variable", small)?, Some((1450.0, 1700.0)));
            let large = "Only affects Passives in Large Ring";
            assert_eq!(ring(version, "Variable", large)?, Some((1750.0, 2000.0)));
            let very_large = "Only affects Passives in Very Large Ring";
            assert_eq!(ring(version, "Variable", very_large)?, None);
        }
        for version in ["3_16", "3_22_ruthless", "3_30"] {
            assert_eq!(
                ring(version, "Large", "")?,
                Some((0.0, 1800.0)),
                "{version}"
            );
            assert_eq!(ring(version, "Massive", "")?, Some((0.0, 2880.0)));
            let small = "Only affects Passives in Small Ring";
            assert_eq!(ring(version, "Variable", small)?, Some((960.0, 1320.0)));
        }
        assert_eq!(jewel_radii("3_15").len(), 8);
        assert_eq!(jewel_radii("3_16").len(), 10);
        Ok(())
    }
}
