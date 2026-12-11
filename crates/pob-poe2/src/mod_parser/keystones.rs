//! Lines that grant a passive keystone.

use pob_core::mod_db::{Mod, ModType};

use super::modifiers::pascal_case;
use super::tables::KEYSTONES;

/// Returns the mods of an allocated keystone: the `Keystone` list entry and its condition.
#[must_use]
pub fn keystone_mods(name: &str) -> Vec<Mod> {
    vec![
        Mod::new("Keystone", ModType::List, name.into()),
        Mod::flag(&format!("Condition:Have{}", pascal_case(name))),
    ]
}

/// Parses the name of a keystone.
pub(super) fn parse_keystone(line: &str) -> Option<Vec<Mod>> {
    let name = KEYSTONES
        .iter()
        .find(|name| name.eq_ignore_ascii_case(line))?;
    Some(keystone_mods(name))
}
