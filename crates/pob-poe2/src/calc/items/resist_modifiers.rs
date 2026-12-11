//! Counts of the equipped items with a resistance modifier (`CalcSetup.lua:721-736`).

use pob_core::mod_db::{Mod, ModType};

use crate::calc::setup::Env;
use crate::item::{Item, LineFlag};
use crate::mod_parser::parse_shared;

/// Resistance kinds that the `<kind>ResistModItem` multipliers count.
const KINDS: [&str; 4] = ["Fire", "Cold", "Lightning", "Chaos"];

/// Whether `modifier` grants the resistance `kind`. All elemental resistances count for each
/// element.
fn grants(modifier: &Mod, kind: &str) -> bool {
    modifier.mod_type == ModType::Base
        && (modifier.name.strip_suffix("Resist") == Some(kind)
            || (kind != "Chaos" && modifier.name == "ElementalResist"))
}

/// Adds an equipped item to the counts of each resistance that its implicit or explicit
/// modifiers grant.
pub(super) fn count_item(env: &mut Env, item: &Item) {
    let parsed: Vec<_> = item
        .implicit_lines
        .iter()
        .chain(&item.explicit_lines)
        .filter(|line| item.is_line_active(line) && !line.has(LineFlag::Disabled))
        .map(|line| parse_shared(&line.text()))
        .filter(|result| result.is_complete())
        .collect();
    for kind in KINDS {
        if parsed
            .iter()
            .flat_map(|result| &result.mods)
            .any(|modifier| grants(modifier, kind))
        {
            let name = format!("{kind}ResistModItem");
            *env.db.state.multipliers.entry(name).or_insert(0.0) += 1.0;
        }
    }
}
