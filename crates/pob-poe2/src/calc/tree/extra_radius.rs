//! The unallocated nodes in the radius of a jewel, whose modifiers upstream also builds
//! (`extraRadiusNodeList`, `CalcSetup.lua:1350-1356`, `:439-446`).

use std::collections::BTreeSet;

use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

use super::radius::{RadiusJewels, RadiusLine};
use super::switched_node;
use crate::mod_parser::ModParser;

impl RadiusLine {
    /// Whether upstream reads the line as a jewel function that also acts on unallocated nodes.
    /// Only a function of type `Self` acts on allocated nodes alone (`ModParser.lua:7382-7403`).
    fn acts_on_unallocated_nodes(&self) -> bool {
        matches!(
            self,
            Self::Grant(..) | Self::Effect(..) | Self::GrantUnallocated
        )
    }
}

/// Sources of the unallocated nodes in the radius of a jewel that let enemies explode. Upstream
/// builds the modifiers of these nodes and adds each one with `CanExplode` to the explode sources,
/// but not its modifiers to the player (`CalcSetup.lua:334-338`).
pub(super) fn radius_explode_sources(
    doc: &BuildDocument,
    (tree, data, parser): (&PassiveTreeData, &GameDataBundle, &ModParser),
    jewels: &RadiusJewels,
    allocated: &BTreeSet<u32>,
    small_percent: f64,
) -> Vec<String> {
    let nodes: BTreeSet<u32> = jewels
        .iter()
        .filter(|jewel| {
            jewel
                .lines
                .iter()
                .any(RadiusLine::acts_on_unallocated_nodes)
        })
        .flat_map(|jewel| jewel.nodes.iter().copied())
        .filter(|id| !allocated.contains(id))
        .collect();
    nodes
        .iter()
        .filter_map(|id| tree.node(*id))
        .map(|node| switched_node(doc, node))
        .filter_map(|node| {
            let source = format!("Tree:{}", node.name);
            let effects = jewels.effects_for(&node, small_percent, data);
            let lines = effects.replacement.unwrap_or_else(|| node.stats.clone());
            let extra = effects.lines.into_iter().map(|(line, _)| line);
            let can_explode = lines.into_iter().chain(extra).any(|line| {
                let result = parser.parse_mod_with_source(&line, &source);
                result
                    .mods
                    .iter()
                    .any(|modifier| modifier.name == "CanExplode")
            });
            can_explode.then_some(source)
        })
        .collect()
}
