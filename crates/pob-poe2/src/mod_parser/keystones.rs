//! Lines that grant a passive keystone.

use pob_core::mod_db::{Mod, ModType};

use super::modifiers::pascal_case;
use super::tables::KEYSTONES;
use super::tags::condition;

/// Returns the mods of an allocated keystone: the `Keystone` list entry and its condition.
#[must_use]
pub fn keystone_mods(name: &str) -> Vec<Mod> {
    vec![
        Mod::new("Keystone", ModType::List, name.into()),
        Mod::flag(&format!("Condition:Have{}", pascal_case(name))),
    ]
}

/// Parses the name of a keystone. The keystone of a flask line applies during the flask effect.
pub(super) fn parse_keystone(line: &str) -> Option<Vec<Mod>> {
    let during_effect = line
        .strip_suffix(" during flask effect")
        .or_else(|| line.strip_suffix(" during effect"));
    let stem = during_effect.unwrap_or(line);
    let stem = stem.strip_prefix("grants ").unwrap_or(stem);
    let name = KEYSTONES
        .iter()
        .find(|name| name.eq_ignore_ascii_case(stem))?;
    let mut mods = keystone_mods(name);
    if during_effect.is_some() {
        for modifier in &mut mods {
            modifier.tags.push(condition("UsingFlask"));
        }
    }
    Some(mods)
}
