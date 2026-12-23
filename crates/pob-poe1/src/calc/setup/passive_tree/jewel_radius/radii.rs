//! The jewel radii of a passive tree version (upstream `Data.lua` `jewelRadii` and
//! `setJewelRadiiGlobally`). Trees from 3.16 use the radii of the game data. Trees up to 3.15 use
//! the radii from before the 3.16 change.

use pob_data_gen::game_data::{GameDataBundle, JewelRadiusDef};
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

/// Whether the tree `version` is up to 3.15, before the jewel radius change.
fn has_old_radii(version: &str) -> bool {
    let mut numbers = version.split('_').map(str::parse::<u32>);
    matches!(
        (numbers.next(), numbers.next()),
        (Some(Ok(major)), Some(Ok(minor))) if major <= 3 && minor <= 15
    )
}

fn old_radii() -> Vec<JewelRadiusDef> {
    RADII_3_15
        .iter()
        .map(|&(label, inner, outer, color)| JewelRadiusDef {
            label: label.to_owned(),
            size: label.to_owned(),
            inner,
            outer,
            color: color.to_owned(),
            increased_percent: None,
        })
        .collect()
}

/// All jewel radii of the tree `version`, in upstream `data.jewelRadius` order and tree units.
#[must_use]
pub fn jewel_radii(data: &GameDataBundle, version: &str) -> Vec<JewelRadiusDef> {
    if has_old_radii(version) {
        old_radii()
    } else {
        data.jewel_radii.clone()
    }
}

/// The index in `data.jewel_radii` of the ring that the last
/// `Only affects Passives in <size> Ring` line of `lines` names (upstream `ModParser.lua`
/// `radiusIndex`).
fn ring_index(data: &GameDataBundle, lines: &[String]) -> Option<usize> {
    lines.iter().rev().find_map(|line| {
        let lower = line.trim().to_lowercase();
        let size = lower
            .strip_prefix("only affects passives in ")?
            .strip_suffix(" ring")?;
        data.jewel_ring_index(size)
    })
}

/// Returns the inner and outer radius of a jewel on `tree`. A fixed label names the first radius
/// of that label. A `Variable` jewel takes the ring of its `Only affects Passives in <size> Ring`
/// line. Trees up to 3.15 take the old radius at the index of that ring, as upstream does. The
/// tree may have no radius of that label or index.
pub(in crate::calc::setup::passive_tree) fn jewel_ring(
    data: &GameDataBundle,
    tree: &PassiveTreeData,
    label: &str,
    lines: &[String],
) -> Option<(f64, f64)> {
    let label = label.trim();
    let old = has_old_radii(&tree.tree_version);
    let radius = if label == "Variable" {
        let index = ring_index(data, lines)?;
        if old {
            let (_, inner, outer, _) = RADII_3_15.get(index)?;
            return Some((*inner, *outer));
        }
        data.jewel_radii.get(index)?
    } else if old {
        let (_, inner, outer, _) = RADII_3_15.iter().find(|(name, ..)| *name == label)?;
        return Some((*inner, *outer));
    } else {
        data.jewel_radii.get(data.jewel_disc_index(label)?)?
    };
    Some((radius.inner, radius.outer))
}

#[cfg(test)]
mod tests {
    use super::{jewel_radii, jewel_ring};
    use pob_data_gen::game_data::GameDataBundle;
    use pob_data_gen::tree::PassiveTreeData;

    type TestResult = Result<(), serde_json::Error>;

    fn tree(version: &str) -> Result<PassiveTreeData, serde_json::Error> {
        serde_json::from_value(serde_json::json!({
            "game": "poe1", "tree_version": version, "upstream_commit": "t", "groups": [],
            "mastery_effects": {}, "classes": [], "nodes": []
        }))
    }

    fn data() -> Result<GameDataBundle, serde_json::Error> {
        let tables = serde_json::json!({"game": "poe1", "upstream_commit": "t"});
        serde_json::from_value(pob_fixtures::complete_game_data(tables))
    }

    fn ring(data: &GameDataBundle, version: &str, label: &str, line: &str) -> Option<(f64, f64)> {
        let lines = [line.to_owned()];
        tree(version)
            .ok()
            .and_then(|tree| jewel_ring(data, &tree, label, &lines))
    }

    #[test]
    fn trees_up_to_3_15_use_the_old_radii() -> TestResult {
        let data = data()?;
        for version in ["2_6", "3_6", "3_15"] {
            assert_eq!(ring(&data, version, "Large", ""), Some((0.0, 1500.0)));
            assert_eq!(ring(&data, version, "Very Large", ""), None, "{version}");
            // Upstream indexes the old radii with the new ring indexes 6 to 10.
            let small = "Only affects Passives in Small Ring";
            assert_eq!(
                ring(&data, version, "Variable", small),
                Some((1450.0, 1700.0))
            );
            let large = "Only affects Passives in Large Ring";
            assert_eq!(
                ring(&data, version, "Variable", large),
                Some((1750.0, 2000.0))
            );
            let very_large = "Only affects Passives in Very Large Ring";
            assert_eq!(ring(&data, version, "Variable", very_large), None);
        }
        for version in ["3_16", "3_22_ruthless", "3_30"] {
            assert_eq!(ring(&data, version, "Large", ""), Some((0.0, 1800.0)));
            assert_eq!(ring(&data, version, "Massive", ""), Some((0.0, 2880.0)));
            let small = "Only affects Passives in Small Ring";
            assert_eq!(
                ring(&data, version, "Variable", small),
                Some((960.0, 1320.0))
            );
        }
        assert_eq!(jewel_radii(&data, "3_15").len(), 8);
        assert_eq!(jewel_radii(&data, "3_16"), data.jewel_radii);
        Ok(())
    }

    #[test]
    fn the_radii_of_the_game_data_give_the_rings() -> TestResult {
        let mut data = data()?;
        for radius in &mut data.jewel_radii {
            if radius.size == "Medium" {
                radius.outer += 10.0;
                if radius.label == "Variable" {
                    radius.inner += 10.0;
                }
            }
        }
        assert_eq!(ring(&data, "3_30", "Medium", ""), Some((0.0, 1450.0)));
        let medium = "Only affects Passives in Medium Ring";
        assert_eq!(
            ring(&data, "3_30", "Variable", medium),
            Some((1330.0, 1690.0))
        );
        Ok(())
    }
}
