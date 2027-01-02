//! Line patterns of the upstream `.csd` parsers (`Export/statdesc.lua` and
//! `Export/Scripts/statdesc.lua`), ported from their Lua patterns. Both parsers use the same
//! patterns; they differ in how they handle `include` and order.

use pob_core::Game;

use super::csd::{Limit, SpecialOp, Variant};

/// Lua `%s`.
const fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

/// Lua `[%w_]`.
const fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Lua `[%w_%+%-%%]`, the characters of a stat ID.
const fn is_stat_byte(byte: u8) -> bool {
    is_word(byte) || matches!(byte, b'+' | b'-' | b'%')
}

/// Lua `[%d%-#| !]`, the characters of the limits of a variant line.
const fn is_limits_byte(byte: u8) -> bool {
    byte.is_ascii_digit() || matches!(byte, b'-' | b'#' | b'|' | b' ' | b'!')
}

/// The end of the run of bytes from `start` that `class` accepts.
fn run_end(bytes: &[u8], start: usize, class: impl Fn(u8) -> bool) -> usize {
    bytes.get(start..).map_or(start, |rest| {
        start + rest.iter().take_while(|b| class(**b)).count()
    })
}

/// The text of `bytes[range]`. The ranges start and end at ASCII bytes, so they are UTF-8
/// boundaries.
fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap_or_default()
}

/// `line:match("no_description ([%w_%+%-%%]+)")`.
pub(in crate::extract) fn no_description(line: &str) -> Option<&str> {
    let bytes = line.as_bytes();
    line.match_indices("no_description ")
        .find_map(|(index, key)| {
            let start = index + key.len();
            let end = run_end(bytes, start, is_stat_byte);
            (end > start).then(|| text(&bytes[start..end]))
        })
}

/// `line:match("handed_description") or (line:match("description") and not
/// line:match("_description"))`.
pub(in crate::extract) fn is_description_header(line: &str) -> bool {
    line.contains("handed_description")
        || (line.contains("description") && !line.contains("_description"))
}

/// `line:match('lang "(.+)"')`.
pub(in crate::extract) fn is_lang_header(line: &str) -> bool {
    line.find("lang \"")
        .and_then(|index| line.as_bytes().get(index + 7..))
        .is_some_and(|rest| rest.contains(&b'"'))
}

/// The stats of `line:match("%d+%s+([%w_%+%-%% ]+)")`, split by `gmatch("[%w_%+%-%%]+")`.
/// Like upstream, it reads the stats after the first count and ignores the count.
pub(in crate::extract) fn stat_list(line: &str) -> Option<Vec<String>> {
    let bytes = line.as_bytes();
    let in_list = |byte: u8| is_stat_byte(byte) || byte == b' ';
    for start in (0..bytes.len()).filter(|&i| bytes[i].is_ascii_digit()) {
        let spaces = run_end(bytes, start, |b| b.is_ascii_digit());
        let list = run_end(bytes, spaces, is_space);
        if list == spaces {
            continue;
        }
        let end = run_end(bytes, list, in_list);
        let captured = if end > list {
            &bytes[list..end]
        } else if let Some(space) = (spaces + 1..list).rev().find(|&i| bytes[i] == b' ') {
            // `%s+` gives back a space that the list class also matches.
            &bytes[space..=space]
        } else {
            continue;
        };
        return Some(
            text(captured)
                .split(|ch: char| !is_stat_byte(ch as u8) || !ch.is_ascii())
                .filter(|stat| !stat.is_empty())
                .map(str::to_owned)
                .collect(),
        );
    }
    None
}

/// The captures of `line:match('([%d%-#| !]+)%s*([%w_]*)%s*"(.-)"%s*(.*)')`.
struct VariantCaptures<'a> {
    limits: &'a str,
    quality: &'a str,
    text: &'a str,
    special: &'a str,
}

fn match_variant(line: &str) -> Option<VariantCaptures<'_>> {
    let bytes = line.as_bytes();
    if !bytes.contains(&b'"') {
        return None;
    }
    for start in (0..bytes.len()).filter(|&i| is_limits_byte(bytes[i])) {
        let longest = run_end(bytes, start, is_limits_byte);
        for end in (start + 1..=longest).rev() {
            let quality_start = run_end(bytes, end, is_space);
            let quality_end = run_end(bytes, quality_start, is_word);
            let quote = run_end(bytes, quality_end, is_space);
            if bytes.get(quote) != Some(&b'"') {
                continue;
            }
            let text_end = quote + 1 + bytes[quote + 1..].iter().position(|b| *b == b'"')?;
            let special = run_end(bytes, text_end + 1, is_space);
            return Some(VariantCaptures {
                limits: text(&bytes[start..end]),
                quality: text(&bytes[quality_start..quality_end]),
                text: text(&bytes[quote + 1..text_end]),
                special: text(&bytes[special..]),
            });
        }
    }
    None
}

/// Parses a variant line. Its text is the raw text of the file. `None` when the line is not a
/// variant.
///
/// # Errors
///
/// Returns an error for a limit that upstream cannot read.
pub(in crate::extract) fn variant(line: &str, game: Game) -> Result<Option<Variant>, String> {
    let Some(captures) = match_variant(line) else {
        return Ok(None);
    };
    let limits = captures
        .limits
        .split(|ch: char| !(ch.is_ascii_digit() || matches!(ch, '!' | '-' | '#' | '|')))
        .filter(|token| !token.is_empty())
        .map(|token| {
            parse_limit(token, game).ok_or_else(|| format!("invalid limit '{token}' in '{line}'"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(Variant {
        limits,
        text: captures.text.to_owned(),
        ops: parse_special_ops(captures.special),
        gem_quality: captures.quality == "gem_quality",
        reminder_ids: reminder_ids(captures.special),
    }))
}

fn parse_int(token: &str) -> Option<i32> {
    let digits = token.strip_prefix('-').unwrap_or(token);
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| token.parse().ok())
        .flatten()
}

/// One limit token, as upstream reads it. `None` for a token that upstream cannot read.
pub(in crate::extract) fn parse_limit(token: &str, game: Game) -> Option<Limit> {
    if token == "#" {
        return Some(Limit::Range(None, None));
    }
    if let Some(exact) = parse_int(token) {
        return Some(Limit::Range(Some(exact), Some(exact)));
    }
    if let Some(negated) = token.strip_prefix('!') {
        return parse_int(negated).map(Limit::Not);
    }
    // `PoE` 1 3.30 `stat_descriptions` has the typo `1|99#`.
    let cleaned = match game {
        Game::Poe1 => remove_hash_after_digit(token),
        Game::Poe2 => token.to_owned(),
    };
    let (low, high) = split_range(&cleaned)?;
    let bound = |part: &str| match part {
        "#" => Some(None),
        _ => parse_int(part).map(Some),
    };
    Some(Limit::Range(bound(low)?, bound(high)?))
}

/// `token:gsub("(%d)#", "%1")`.
fn remove_hash_after_digit(token: &str) -> String {
    let mut out = String::with_capacity(token.len());
    let mut chars = token.chars().peekable();
    while let Some(ch) = chars.next() {
        out.push(ch);
        if ch.is_ascii_digit() && chars.peek() == Some(&'#') {
            let _ = chars.next();
        }
    }
    out
}

/// `token:match("([%d%-#]+)|([%d%-#]+)")`.
fn split_range(token: &str) -> Option<(&str, &str)> {
    let bytes = token.as_bytes();
    let in_bound = |byte: u8| byte.is_ascii_digit() || matches!(byte, b'-' | b'#');
    (0..bytes.len())
        .filter(|&i| in_bound(bytes[i]))
        .find_map(|start| {
            let bar = run_end(bytes, start, in_bound);
            let end = run_end(bytes, bar + 1, in_bound);
            (bytes.get(bar) == Some(&b'|') && end > bar + 1)
                .then(|| (&token[start..bar], &token[bar + 1..end]))
        })
}

/// The value functions after the text, from `special:gmatch("([%w%%_]+)")`.
fn parse_special_ops(special: &str) -> Vec<SpecialOp> {
    let tokens: Vec<&str> = special
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '%'))
        .filter(|token| !token.is_empty())
        .collect();
    let mut ops = Vec::new();
    let mut index = 0;
    while let Some(&key) = tokens.get(index) {
        if key == "canonical_line" {
            ops.push(SpecialOp {
                key: key.to_owned(),
                stat_index: None,
            });
            index += 1;
        } else if let Some(value) = tokens.get(index + 1) {
            ops.push(SpecialOp {
                key: key.to_owned(),
                stat_index: value.parse().ok(),
            });
            index += 2;
        } else {
            index += 1;
        }
    }
    ops
}

/// The text arguments of the `reminderstring` directives after the text. Upstream reads the
/// same tokens as [`parse_special_ops`] and drops the argument.
fn reminder_ids(special: &str) -> Vec<String> {
    let mut tokens = special
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '%'))
        .filter(|token| !token.is_empty());
    let mut ids = Vec::new();
    while let Some(key) = tokens.next() {
        if key == "reminderstring"
            && let Some(id) = tokens.next()
        {
            ids.push(id.to_owned());
        }
    }
    ids
}

/// Ports `escapeGGGString` from upstream `Modules/Common.lua`.
pub(in crate::extract) fn escape_ggg_string(text: &str) -> String {
    let text = replace_tags(text);
    let text = replace_plain_links(&text);
    replace_labeled_links(&text)
}

/// `gsub("<[^>]+>{([^}]+)}", "%1")`.
fn replace_tags(text: &str) -> String {
    gsub(text, |rest| {
        let bytes = rest.as_bytes();
        if bytes.first() != Some(&b'<') {
            return None;
        }
        let close = run_end(bytes, 1, |b| b != b'>');
        if close == 1 || bytes.get(close) != Some(&b'>') || bytes.get(close + 1) != Some(&b'{') {
            return None;
        }
        let inner = close + 2;
        let end = run_end(bytes, inner, |b| b != b'}');
        (end > inner && bytes.get(end) == Some(&b'}')).then(|| (end + 1, &rest[inner..end]))
    })
}

/// `gsub("%[([^|%]]+)%]", "%1")`.
fn replace_plain_links(text: &str) -> String {
    gsub(text, |rest| {
        let bytes = rest.as_bytes();
        if bytes.first() != Some(&b'[') {
            return None;
        }
        let end = run_end(bytes, 1, |b| b != b'|' && b != b']');
        (end > 1 && bytes.get(end) == Some(&b']')).then(|| (end + 1, &rest[1..end]))
    })
}

/// `gsub("%[[^|]+|([^|]+)%]", "%1")`.
fn replace_labeled_links(text: &str) -> String {
    gsub(text, |rest| {
        let bytes = rest.as_bytes();
        if bytes.first() != Some(&b'[') {
            return None;
        }
        let bar = run_end(bytes, 1, |b| b != b'|');
        if bar == 1 || bytes.get(bar) != Some(&b'|') {
            return None;
        }
        let label = bar + 1;
        let label_end = run_end(bytes, label, |b| b != b'|');
        // `[^|]+` gives back bytes until a `]` follows it.
        let close = (label + 1..label_end).rev().find(|&i| bytes[i] == b']')?;
        Some((close + 1, &rest[label..close]))
    })
}

/// Lua `gsub` for a pattern that `at` matches at the start of a string: `at` gives the length of
/// the match and its replacement.
fn gsub<'a>(text: &'a str, at: impl Fn(&'a str) -> Option<(usize, &'a str)>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < text.len() {
        if let Some((len, replacement)) = at(&text[index..]) {
            out.push_str(replacement);
            index += len;
        } else {
            let ch = text[index..].chars().next().unwrap_or_default();
            out.push(ch);
            index += ch.len_utf8();
        }
    }
    out
}

/// `PoE` 2 `text:gsub("\\([^nb])", "\\n%1")`: an escape other than `\n` and `\b` starts a new
/// line.
fn split_poe2_escapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        out.push(ch);
        if ch == '\\' {
            match chars.next() {
                Some(next @ ('n' | 'b')) => out.push(next),
                Some(next) => {
                    out.push('n');
                    out.push(next);
                }
                None => {}
            }
        }
    }
    out
}

/// Text of a variant for describing modifiers (`Export/statdesc.lua`).
pub(in crate::extract) fn describe_text(game: Game, raw: &str) -> String {
    let text = escape_ggg_string(unwrap_whole_line(raw));
    match game {
        Game::Poe1 => text,
        Game::Poe2 => split_poe2_escapes(&text),
    }
}

/// The text in the mark of a whole line, such as `<enchanted>{{{0}% increased Pack size}}`. Only
/// the descriptions of Expedition have it.
fn unwrap_whole_line(raw: &str) -> &str {
    let marked = raw
        .strip_prefix('<')
        .and_then(|rest| rest.split_once(">{{"));
    let text = marked.and_then(|(_, rest)| rest.strip_suffix("}}"));
    text.unwrap_or(raw)
}

/// Text of a variant in an exported stat description file (`Export/Scripts/statdesc.lua`).
pub(in crate::extract) fn scope_text(game: Game, raw: &str) -> String {
    let text = escape_ggg_string(raw);
    match game {
        Game::Poe1 => text,
        Game::Poe2 => split_poe2_escapes(&sanitise_text(&text)),
    }
}

/// Ports `PoE` 2 `sanitiseText` from upstream `Modules/Common.lua`. It works on bytes, as Lua
/// does, so a byte that it does not replace becomes `?`.
pub(crate) fn sanitise_text(text: &str) -> String {
    let bytes = text.as_bytes();
    if !bytes.iter().any(|b| *b >= 128 || *b == b'<') {
        return text.to_owned();
    }
    let mut out = remove_balanced_tags(bytes);
    for (from, to) in [
        ("\u{2010}", "-"),
        ("\u{2011}", "-"),
        ("\u{2012}", "-"),
        ("\u{2013}", "-"),
        ("\u{2014}", "-"),
        ("\u{2015}", "-"),
        ("\u{2212}", "-"),
        ("\u{2022} ", ""),
        ("\u{2022}", ""),
        ("\u{e4}", "a"),
        ("\u{f6}", "o"),
        ("\u{ed}", "i"),
        ("\u{f3}", "o"),
    ] {
        out = replace_bytes(&out, from.as_bytes(), to.as_bytes());
    }
    for (from, to) in [(150, b'-'), (151, b'-'), (228, b'a'), (246, b'o')] {
        out = replace_bytes(&out, &[from], &[to]);
    }
    out.into_iter()
        .map(|b| if b >= 128 { '?' } else { char::from(b) })
        .collect()
}

/// `gsub("%b<>", "")`.
fn remove_balanced_tags(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'<' {
            let mut depth = 0_usize;
            let close = bytes[index..].iter().position(|b| {
                match b {
                    b'<' => depth += 1,
                    b'>' => depth -= 1,
                    _ => {}
                }
                depth == 0
            });
            if let Some(close) = close {
                index += close + 1;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    out
}

fn replace_bytes(bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index..].starts_with(from) {
            out.extend_from_slice(to);
            index += from.len();
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests;
