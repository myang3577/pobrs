//! Jewel lines that name a size of the exported jewel radii (`ModParser.lua` `radiusIndex`,
//! `timeLostJewelRadiusOverride`, and `AllocateFromNodeRadius`), with the 1-based index of the
//! radius.

use std::collections::HashMap;

use pob_core::mod_db::Mod;
use pob_data_gen::game_data::GameDataBundle;

use crate::mod_parser::modifiers::{entry, jewel_data, list};

/// Lowercase jewel lines and their modifiers.
#[derive(Default)]
pub(in crate::mod_parser) struct JewelRadiusLines {
    by_line: HashMap<String, Mod>,
}

impl JewelRadiusLines {
    pub(in crate::mod_parser) fn new(data: &GameDataBundle) -> Self {
        let mut by_line = HashMap::new();
        for (index, radius) in (1_u32..).zip(&data.jewel_radii) {
            let size = radius.size.to_lowercase();
            let index = f64::from(index);
            let label = radius.label.to_lowercase();
            by_line
                .entry(format!(
                    "non-keystone passive skills in {label} radius of allocated keystone passive \
                     skills can be allocated without being connected to your tree"
                ))
                .or_insert_with(|| allocate_near_keystones(index));
            if radius.label == "Variable" {
                for prefix in ["affects", "only affects"] {
                    let line = format!("{prefix} passives in {size} ring");
                    by_line.insert(line, jewel_data("radiusIndex", index.into()));
                }
            } else if !radius.is_increased() {
                let line = format!("upgrades radius to {size}");
                let modifier = jewel_data("timeLostJewelRadiusOverride", index.into());
                by_line.insert(line, modifier);
            }
        }
        Self { by_line }
    }

    /// Parses a lowercase line that names a jewel radius.
    pub(in crate::mod_parser) fn parse(&self, line: &str) -> Option<Vec<Mod>> {
        Some(vec![self.by_line.get(line)?.clone()])
    }
}

fn allocate_near_keystones(radius_index: f64) -> Mod {
    list(
        "AllocateFromNodeRadius",
        entry(&[
            ("from", "Keystone".into()),
            ("radiusIndex", radius_index.into()),
            (
                "to",
                entry(&[("Normal", true.into()), ("Notable", true.into())]),
            ),
        ]),
    )
}
