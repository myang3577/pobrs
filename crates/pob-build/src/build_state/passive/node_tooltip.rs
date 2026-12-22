//! Game-specific passive node tooltip details.

use pob_core::tree_annotations::NodeGrantedSkill;

use crate::{GameData, GameModParser};

impl GameData {
    /// Indexes of the stat lines of a node or mastery effect that the parser does not support.
    /// Upstream shows them in red.
    #[must_use]
    pub fn unsupported_stat_lines(&self, stats: &[String]) -> Vec<usize> {
        match &self.mod_parser {
            GameModParser::Poe1(parser) => pob_poe1::calc::unsupported_stat_lines(stats, parser),
            GameModParser::Poe2(parser) => {
                pob_poe2::calc::unsupported_stat_lines(&self.data, stats, parser)
            }
        }
    }

    /// The skills that the stat lines of a node grant.
    #[must_use]
    pub fn node_granted_skills(&self, stats: &[String]) -> Vec<NodeGrantedSkill> {
        match &self.mod_parser {
            GameModParser::Poe1(parser) => {
                pob_poe1::calc::node_granted_skills(&self.data, stats, parser)
            }
            GameModParser::Poe2(parser) => {
                pob_poe2::calc::node_granted_skills(&self.data, stats, parser)
            }
        }
    }
}
