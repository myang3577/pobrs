//! The text of the active modifier lines of an item.

use crate::item::{ItemModLine, ParsedItem, is_zero_value_line};
use crate::mod_parser::ModParser;

/// Text of the active modifier lines of an item, with ranges and scaling applied, and whether
/// each is unscalable.
pub(super) fn active_item_entries(item: &ParsedItem, parser: &ModParser) -> Vec<(String, bool)> {
    let lists = [
        &item.enchants,
        &item.scourge_mods,
        &item.implicit_mods,
        &item.explicit_mods,
        &item.crucible_mods,
    ];
    let mut out = Vec::new();
    for line in lists.into_iter().flatten() {
        if line.tags.disabled || !item.mod_line_active(&line.tags) {
            continue;
        }
        out.push((line_text(item, line, parser), line.tags.unscalable));
    }
    out
}

/// Resolves the active text lines of an item (with range/quality scaling applied).
pub(in crate::calc) fn active_item_lines(item: &ParsedItem, parser: &ModParser) -> Vec<String> {
    active_item_entries(item, parser)
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

/// Text of a line at its roll. Upstream parses each line at the highest roll first, and keeps
/// that parse when the line at its own roll does not parse (`Item.lua:1198, 2561-2571`), such
/// as "0.00 seconds to Avian's Flight Duration" of a `+(-2-2)` range.
fn line_text(item: &ParsedItem, line: &ItemModLine, parser: &ModParser) -> String {
    let text = item.mod_line_value(line);
    if line.tags.range.is_none()
        || !has_range(&line.text)
        || is_zero_value_line(&text)
        || parser.parse_cached(&text).is_complete()
    {
        return text;
    }
    let highest = item.mod_line_value_at(line, 1.0);
    if parser.parse_cached(&highest).is_complete() {
        highest
    } else {
        text
    }
}

/// Whether the line has a range such as `(10-20)` (`%((%-?%d+%.?%d*)%-(%-?%d+%.?%d*)%)`).
fn has_range(text: &str) -> bool {
    text.match_indices('(').any(|(open, _)| {
        let rest = &text[open + 1..];
        let rest = rest.strip_prefix('-').unwrap_or(rest);
        let number = |s: &str| {
            s.bytes()
                .take_while(|b| b.is_ascii_digit() || *b == b'.')
                .count()
        };
        let min = number(rest);
        let Some(after) = rest
            .get(min..)
            .and_then(|s| s.strip_prefix('-'))
            .filter(|_| min > 0)
        else {
            return false;
        };
        let after = after.strip_prefix('-').unwrap_or(after);
        let max = number(after);
        max > 0 && after[max..].starts_with(')')
    })
}
