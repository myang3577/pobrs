//! Lines that grant a passive keystone, derived from the loaded passive trees and timeless jewel
//! data.

use std::collections::HashMap;

use pob_core::mod_db::{Mod, ModType};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::TreeNames;

use crate::mod_parser::modifiers::pascal_case;

/// Returns the mods of an allocated keystone: the `Keystone` list entry and its condition.
#[must_use]
pub fn keystone_mods(name: &str) -> Vec<Mod> {
    vec![
        Mod::new("Keystone", ModType::List, name.into()),
        Mod::flag(&format!("Condition:Have{}", pascal_case(name))),
    ]
}

/// Passive and timeless keystone names indexed by lowercase name.
#[derive(Default)]
pub(in crate::mod_parser) struct Keystones {
    by_lower: HashMap<Box<str>, Box<str>>,
}

impl Keystones {
    pub(in crate::mod_parser) fn new(data: &GameDataBundle, trees: &TreeNames) -> Self {
        let mut by_lower: HashMap<Box<str>, Box<str>> = HashMap::new();
        for name in trees.keystones.iter().chain(&trees.cluster_keystones) {
            by_lower.insert(name.to_lowercase().into(), name.as_str().into());
        }
        for node in &data.legion.nodes {
            if node.id.contains("keystone") && !node.name.is_empty() {
                by_lower.insert(node.name.to_lowercase().into(), node.name.as_str().into());
            }
        }
        Self { by_lower }
    }

    pub(in crate::mod_parser) fn len(&self) -> usize {
        self.by_lower.len()
    }

    /// Parses the lowercase name of a keystone.
    pub(in crate::mod_parser) fn parse_keystone(&self, line: &str) -> Option<Vec<Mod>> {
        let name = self.by_lower.get(line)?;
        Some(keystone_mods(name))
    }
}
