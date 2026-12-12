//! What the tooltip of a passive node shows besides its text, by the rules of the game of the
//! bundle.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::tree_annotations::{NodeGrantedSkill, ThresholdAttribute};
use pob_data_gen::tree::PassiveTreeData;

use crate::GameBundle;

impl GameBundle {
    /// Indexes of the stat lines of a node or mastery effect that the parser does not support.
    /// Upstream shows them in red.
    #[must_use]
    pub fn unsupported_stat_lines(&self, stats: &[String]) -> Vec<usize> {
        match self.game {
            Game::Poe1 => pob_poe1::calc::unsupported_stat_lines(stats),
            Game::Poe2 => pob_poe2::calc::unsupported_stat_lines(stats),
        }
    }

    /// The skills that the stat lines of a node grant.
    #[must_use]
    pub fn node_granted_skills(&self, stats: &[String]) -> Vec<NodeGrantedSkill> {
        match self.game {
            Game::Poe1 => pob_poe1::calc::node_granted_skills(&self.data, stats),
            Game::Poe2 => pob_poe2::calc::node_granted_skills(&self.data, stats),
        }
    }

    /// The threshold jewel attributes that each jewel socket of `tree` supports.
    #[must_use]
    pub fn threshold_attributes(
        &self,
        tree: &PassiveTreeData,
    ) -> BTreeMap<u32, Vec<ThresholdAttribute>> {
        match self.game {
            Game::Poe1 => pob_poe1::calc::threshold_attributes(tree),
            Game::Poe2 => pob_poe2::calc::threshold_attributes(tree),
        }
    }
}
