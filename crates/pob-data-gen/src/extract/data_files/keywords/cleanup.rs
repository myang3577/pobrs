//! Description cleanup and bracket link parsing for `KeywordPopups` text.

use std::collections::BTreeSet;

/// One parsed `[Id]` or `[Id|Label]` bracket link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BracketLink<'a> {
    /// Keyword ID on the left of `|` (or the whole inner text for `[Id]`).
    pub(super) id: &'a str,
    /// Displayed label on the right of `|` (or the whole inner text for `[Id]`).
    pub(super) label: &'a str,
}

/// Cleans a `KeywordPopups.Description` string for `data/keywords-<game>.json`: normalizes line
/// endings, removes `<<...>>` icon tags, unwraps nested `<tag>{text}` wrappers, and keeps `[Id]`
/// or `[Id|Label]` only when `Id` is in `exported_ids`.
pub(super) fn clean_description(raw: &str, exported_ids: &BTreeSet<String>) -> String {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let without_icons = strip_double_angle_tags(&normalized);
    let unwrapped = unwrap_tag_braces(&without_icons);
    resolve_brackets(&unwrapped, exported_ids)
}

/// Extracts all well-formed `[Id]` and `[Id|Label]` bracket links from `text`.
pub(super) fn extract_bracket_links(text: &str) -> Vec<BracketLink<'_>> {
    let mut links = Vec::new();
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'['
            && let Some((link, end)) = parse_bracket_at(text, index)
        {
            links.push(link);
            index = end;
            continue;
        }
        index += 1;
    }
    links
}

/// Removes every `<<...>>` icon tag.
fn strip_double_angle_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("<<") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(end) = after.find(">>") {
            rest = &after[end + 2..];
        } else {
            out.push_str("<<");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// Scans `text` and replaces spans starting at `marker` when `replace_at` returns
/// `Some((replacement, next_byte_index))`.
fn scan_replace(
    text: &str,
    marker: u8,
    mut replace_at: impl FnMut(usize, &mut String) -> Option<usize>,
) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == marker
            && let Some(next_index) = replace_at(index, &mut out)
        {
            index = next_index;
            continue;
        }
        let Some(ch) = text[index..].chars().next() else {
            break;
        };
        out.push(ch);
        index += ch.len_utf8();
    }
    out
}

/// Unwraps `<tag>{text}` wrappers, handling nested wrappers via balanced brace matching.
fn unwrap_tag_braces(text: &str) -> String {
    scan_replace(text, b'<', |index, out| {
        let (inner, next_index) = match_tag_brace(text, index)?;
        out.push_str(&unwrap_tag_braces(inner));
        Some(next_index)
    })
}

/// Matches `<tag>{inner}` starting at byte `start`, returning `(inner, byte_after_closing_brace)`.
fn match_tag_brace(text: &str, start: usize) -> Option<(&str, usize)> {
    let bytes = text.as_bytes();
    let rel_gt = text[start + 1..].find('>')?;
    let gt = start + 1 + rel_gt;
    let tag = &text[start + 1..gt];
    if tag.is_empty() || tag.contains('<') || bytes.get(gt + 1) != Some(&b'{') {
        return None;
    }
    let inner_start = gt + 2;
    let mut depth = 1_usize;
    let mut cursor = inner_start;
    while cursor < bytes.len() && depth > 0 {
        match bytes[cursor] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        cursor += 1;
    }
    (depth == 0).then(|| (&text[inner_start..cursor - 1], cursor))
}

/// Keeps `[Id]` / `[Id|Label]` when `Id` is exported; otherwise replaces with the shown label.
fn resolve_brackets(text: &str, exported_ids: &BTreeSet<String>) -> String {
    scan_replace(text, b'[', |index, out| {
        let (link, next_index) = parse_bracket_at(text, index)?;
        if exported_ids.contains(link.id) {
            out.push_str(&text[index..next_index]);
        } else {
            out.push_str(link.label);
        }
        Some(next_index)
    })
}

/// Parses `[Id]` or `[Id|Label]` starting at byte `start`, returning `(link, byte_after_bracket)`.
fn parse_bracket_at(text: &str, start: usize) -> Option<(BracketLink<'_>, usize)> {
    let rel_end = text[start + 1..].find(']')?;
    let end = start + 1 + rel_end;
    let inner = &text[start + 1..end];
    if inner.is_empty() || inner.contains('[') {
        return None;
    }
    let link = match inner.split_once('|') {
        Some((id, label)) if !id.is_empty() && !label.is_empty() && !label.contains('|') => {
            BracketLink { id, label }
        }
        Some(_) => return None,
        None => BracketLink {
            id: inner,
            label: inner,
        },
    };
    Some((link, end + 1))
}
