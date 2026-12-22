//! Counts of the equipped items with a resistance modifier (`CalcSetup.lua:721-736`).

use pob_core::mod_db::{Mod, ModType};

use crate::calc::setup::Env;
use crate::item::{Item, LineFlag};
use crate::mod_parser::{ModParser, ParseResult};

use super::lines::parse_per_socket;

/// Resistance kinds that the `<kind>ResistModItem` multipliers count.
const KINDS: [&str; 4] = ["Fire", "Cold", "Lightning", "Chaos"];

/// Whether `modifier` grants the resistance `kind`. All elemental resistances count for each
/// element.
fn grants(modifier: &Mod, kind: &str) -> bool {
    modifier.mod_type == ModType::Base
        && (modifier.name.strip_suffix("Resist") == Some(kind)
            || (kind != "Chaos" && modifier.name == "ElementalResist"))
}

/// Parses a line that gives its modifiers to the player. A line about allies in your presence
/// gives them to the presence.
fn parse_own_line(line: &str, parser: &ModParser) -> Option<ParseResult> {
    if line.to_lowercase().contains("in your presence") {
        return None;
    }
    let result = parse_per_socket(line, "", 1, parser).unwrap_or_else(|| parser.parse_mod(line));
    result.is_complete().then_some(result)
}

/// Adds an equipped item to the counts of each resistance that its implicit or explicit
/// modifiers grant.
pub(super) fn count_item(env: &mut Env, item: &Item) {
    let parsed: Vec<_> = item
        .implicit_lines
        .iter()
        .chain(&item.explicit_lines)
        .filter(|line| item.is_line_active(line) && !line.has(LineFlag::Disabled))
        .filter_map(|line| parse_own_line(&line.text(), &env.parser))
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
