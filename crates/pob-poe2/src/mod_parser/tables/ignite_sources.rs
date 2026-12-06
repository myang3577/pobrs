//! Damage types that contribute to ignite (`specialModList` upstream).

use pob_core::mod_db::Mod;

use crate::mod_parser::ParseResult;

/// Lines that let the damage of the other types ignite. Upstream grants the flags as an aura that
/// also affects allies, which this calculation does not model.
const PRESENCE_IGNITE_LINES: [&str; 2] = [
    "all damage from you and allies in your presence contributes to flammability and ignite \
     magnitudes",
    "all damage from you and allies in your presence contributes to ignite chance and magnitude",
];

/// Parses `all damage from you and allies in your presence contributes to ...` ignite lines.
pub(in crate::mod_parser) fn parse_presence_ignite(lower: &str) -> Option<ParseResult> {
    PRESENCE_IGNITE_LINES.contains(&lower).then(|| ParseResult {
        mods: ["Cold", "Lightning", "Chaos", "Physical"]
            .map(|kind| Mod::flag(&format!("{kind}CanIgnite")))
            .to_vec(),
        unparsed_remainder: None,
    })
}
