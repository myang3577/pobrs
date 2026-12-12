//! Modifiers of the party boxes as engine modifiers (upstream `modLib.parseFormattedSourceMod`).

use pob_core::Game;
use pob_core::build_xml::FormattedMod;
use pob_core::mod_db::{Mod, ModTag};
use pob_data_gen::constants::FormattedTemplate;

use super::super::stat_map::template_mod;

/// The engine modifier of a party modifier. `None` for a type that the engine does not read, such
/// as `LIST`, whose value upstream reads as 0.
pub(super) fn party_mod(m: &FormattedMod) -> Option<Mod> {
    let formatted = FormattedTemplate::new(m, Game::Poe1);
    let (mut converted, _) = template_mod(&formatted.template, 0.0)?;
    converted.flags = formatted.mod_flags;
    if formatted.unscalable {
        converted.tags.push(ModTag::Unscalable);
    }
    Some(converted.with_source(&m.source))
}
