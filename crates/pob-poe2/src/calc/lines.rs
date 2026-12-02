//! Item wording that needs the item context, read here for the calculation.

use pob_core::mod_db::ModValue;

use crate::mod_parser::{ParseResult, parse_mod_with_source};

/// Parses a line that ends in ` per Socket filled` and scales its values by `sockets`.
///
/// Returns `None` when the line has another wording.
pub(super) fn parse_per_socket(line: &str, source: &str, sockets: u32) -> Option<ParseResult> {
    let stem = line.trim().strip_suffix(" per Socket filled")?;
    let mut result = parse_mod_with_source(stem, source);
    let count = f64::from(sockets);
    for m in &mut result.mods {
        if let ModValue::Number(n) = &mut m.value {
            *n *= count;
        }
    }
    Some(result)
}
