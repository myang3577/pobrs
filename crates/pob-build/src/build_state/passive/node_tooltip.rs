//! Game-specific passive node tooltip details.

use pob_core::tree_annotations::NodeGrantedSkill;
use pob_data_gen::tree::TreeNode;
use pob_poe2::calc::{CAN_USE_BONDED, GEMLING_QUALITY};

use crate::{GameData, GameModParser};

/// A rule of the `PoE` 2 calculation that a passive turns on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassiveRule {
    /// Gems have their additional quality effects.
    AdditionalGemQuality,
    /// The Bonded modifiers of runes and idols apply.
    BondedModifiers,
}

impl PassiveRule {
    /// The flag of the calculation.
    const fn flag(self) -> &'static str {
        match self {
            Self::AdditionalGemQuality => GEMLING_QUALITY,
            Self::BondedModifiers => CAN_USE_BONDED,
        }
    }
}

impl GameData {
    /// Whether the passive `node` turns on `rule`. The modifier parser reads its lines, as for the
    /// calculation.
    #[must_use]
    pub fn turns_on(&self, node: &TreeNode, rule: PassiveRule) -> bool {
        let GameModParser::Poe2(parser) = &self.mod_parser else {
            return false;
        };
        node.stats.iter().any(|line| {
            let parsed = parser.parse_shared(line);
            let mut mods = parsed.mods.iter();
            parsed.is_complete() && mods.any(|modifier| modifier.name == rule.flag())
        })
    }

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
