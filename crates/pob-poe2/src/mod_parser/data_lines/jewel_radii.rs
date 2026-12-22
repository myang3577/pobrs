//! Jewel lines that name a size of the exported jewel radii (`ModParser.lua` `radiusIndex` and
//! `timeLostJewelRadiusOverride`), with the 1-based index of the radius.

use std::collections::HashMap;

use pob_core::mod_db::Mod;
use pob_data_gen::game_data::GameDataBundle;

use crate::mod_parser::modifiers::jewel_data;

/// Lowercase jewel lines and their `JewelData` key and radius index.
#[derive(Default)]
pub(in crate::mod_parser) struct JewelRadiusLines {
    by_line: HashMap<String, (&'static str, f64)>,
}

impl JewelRadiusLines {
    pub(in crate::mod_parser) fn new(data: &GameDataBundle) -> Self {
        let mut by_line = HashMap::new();
        for (index, radius) in (1_u32..).zip(&data.jewel_radii) {
            let size = radius.size.to_lowercase();
            let index = f64::from(index);
            if radius.label == "Variable" {
                for prefix in ["affects", "only affects"] {
                    let line = format!("{prefix} passives in {size} ring");
                    by_line.insert(line, ("radiusIndex", index));
                }
            } else if !radius.is_increased() {
                let line = format!("upgrades radius to {size}");
                by_line.insert(line, ("timeLostJewelRadiusOverride", index));
            }
        }
        Self { by_line }
    }

    /// Parses a lowercase line that names a jewel radius.
    pub(in crate::mod_parser) fn parse(&self, line: &str) -> Option<Vec<Mod>> {
        let &(key, index) = self.by_line.get(line)?;
        Some(vec![jewel_data(key, index.into())])
    }
}
