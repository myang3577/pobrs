//! The notable positions of a cluster jewel that the display item lists (`ItemsTab.lua`,
//! "Notable positions (relative to entrance):").

use pob_poe1::calc::{NotablePlace, cluster_notable_positions};
use pob_poe1::item::ParsedItem;

use crate::GameModParser;
use crate::build_state::items::craft::text::CraftText;

/// Where a cluster notable sits, relative to the entrance of the cluster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClusterNotablePlace {
    /// Near the entrance.
    Front,
    /// Far from the entrance.
    Back,
    /// The end of a small cluster.
    End,
}

/// A notable of a cluster jewel and its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterNotablePosition {
    /// Name of the notable.
    pub name: String,
    /// Where the notable sits.
    pub place: ClusterNotablePlace,
}

impl CraftText {
    /// The notable positions of a crafted Large Cluster Jewel or of Megalomaniac, as upstream
    /// shows them. Empty for other items.
    pub(in crate::build_state::items::craft) fn cluster_notable_positions(
        &self,
        mod_parser: &GameModParser,
    ) -> Vec<ClusterNotablePosition> {
        let shown = (self.crafted && self.properties.base_name == "Large Cluster Jewel")
            || (self.properties.name == "Megalomaniac"
                && self.properties.base_name.ends_with("Cluster Jewel"));
        let GameModParser::Poe1(parser) = mod_parser else {
            return Vec::new();
        };
        if !shown {
            return Vec::new();
        }
        cluster_notable_positions(&ParsedItem::parse(&self.current_text(), parser), parser)
            .into_iter()
            .map(|notable| ClusterNotablePosition {
                name: notable.name,
                place: match notable.place {
                    NotablePlace::Front => ClusterNotablePlace::Front,
                    NotablePlace::Back => ClusterNotablePlace::Back,
                    NotablePlace::End => ClusterNotablePlace::End,
                },
            })
            .collect()
    }
}
