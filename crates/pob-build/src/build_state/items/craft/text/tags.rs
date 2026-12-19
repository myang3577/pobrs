//! The tags of modifier lines, as the editor reads and writes them.

use pob_poe2::item::{LineFlag, parse_mod_line};

use super::super::properties::{Source, is_property};
use super::super::{TaggedModLine, checked_text, invalid};
use crate::BuildError;

/// The tag of a modifier line. A crafted line of the implicit block is an enchantment, as upstream
/// `ItemClass:ParseRaw` reads it.
pub(super) fn tagged_mod_from_raw(raw: &str, source: &Source) -> TaggedModLine {
    let parsed = parse_mod_line(raw);
    let tag = if source.crucible {
        "crucible"
    } else if parsed.has(LineFlag::Enchant) || (source.implicit() && parsed.has(LineFlag::Crafted))
    {
        "enchant"
    } else {
        [
            (LineFlag::Crafted, "crafted"),
            (LineFlag::Fractured, "fractured"),
            (LineFlag::Custom, "custom"),
        ]
        .into_iter()
        .find_map(|(flag, tag)| parsed.has(flag).then_some(tag))
        .unwrap_or(if source.implicit() {
            "implicit"
        } else {
            "explicit"
        })
    };
    TaggedModLine {
        tag: tag.to_owned(),
        text: parsed.line,
    }
}

pub(super) fn checked_mod(line: &TaggedModLine) -> Result<(String, bool), BuildError> {
    let text = checked_text(&line.text)?;
    if is_property(text)
        || text.starts_with('{')
        || text
            .strip_prefix('(')
            .is_some_and(|rest| rest.starts_with(char::is_alphabetic))
        || parse_mod_line(text).line != text
    {
        return Err(invalid(
            "expected modifier text without item properties or tags",
        ));
    }
    let tag = line.tag.trim().to_ascii_lowercase();
    Ok(match tag.as_str() {
        "explicit" => (text.to_owned(), false),
        "crafted" | "fractured" | "custom" => (format!("{{{tag}}}{text}"), false),
        "implicit" | "enchant" => (format!("{{{tag}}}{text}"), true),
        _ => return Err(invalid(format!("unknown modifier tag '{tag}'"))),
    })
}
