//! `PoE` 2 trade-hash stat lookup, inverse-mod swapping, special cases, and tokenizing.

use std::collections::HashMap;

use super::super::api::TradeSiteStat;
use super::super::{find_number_token, matches_expires_rate, replace_word_before};

/// Pre-indexed trade-hash lookup for one trade stats category (`explicit`, `implicit`, `enchant`,
/// `rune`).
pub(super) struct HashLookup<'a> {
    by_hash: HashMap<u32, &'a TradeSiteStat>,
    by_option: HashMap<&'a str, &'a TradeSiteStat>,
}

impl<'a> HashLookup<'a> {
    pub(super) fn build(entries: &'a [TradeSiteStat]) -> Self {
        let mut by_hash = HashMap::with_capacity(entries.len());
        let mut by_option = HashMap::new();
        for entry in entries {
            for hash in extract_stat_hashes(&entry.id) {
                by_hash.entry(hash).or_insert(entry);
            }
            if let Some((_, id)) = entry.id.split_once(".stat_")
                && id.contains('|')
            {
                by_option.entry(id).or_insert(entry);
            }
        }
        Self { by_hash, by_option }
    }

    pub(super) fn find(&self, id: &str) -> Option<&'a TradeSiteStat> {
        if let Ok(hash) = id.parse() {
            self.by_hash.get(&hash).copied()
        } else {
            self.by_option.get(id).copied()
        }
    }
}

/// Extracts every integer token from `id:gsub(".+..stat_", "") .. "|"`, matching upstream `PoE` 2
/// `getTradeMod`.
pub(in crate::extract::data_files::trade) fn extract_stat_hashes(id: &str) -> Vec<u32> {
    let tail = match id.rfind("stat_") {
        Some(pos) if pos >= 3 => &id[pos + "stat_".len()..],
        _ => id,
    };
    let mut out = Vec::new();
    let mut current: Option<u32> = None;
    for byte in tail.bytes() {
        if byte.is_ascii_digit() {
            let digit = u32::from(byte - b'0');
            current = Some(
                current
                    .unwrap_or(0)
                    .saturating_mul(10)
                    .saturating_add(digit),
            );
        } else if let Some(val) = current.take() {
            out.push(val);
        }
    }
    if let Some(val) = current {
        out.push(val);
    }
    out
}

pub(super) fn resolve_mod_type(kind: Option<&str>) -> Option<&str> {
    match kind? {
        "Prefix" | "Suffix" => Some("Explicit"),
        "SpecialCorrupted" => Some("Corrupted"),
        other => Some(other),
    }
}

pub(super) fn apply_special_cases(raw_line: &str) -> (String, Option<String>, Option<String>) {
    match raw_line {
        "You can apply an additional Curse" => (
            "You can apply 1 additional Curses".to_owned(),
            Some(raw_line.to_owned()),
            None,
        ),
        "Bow Attacks fire an additional Arrow" => (
            "Bow Attacks fire 1 additional Arrows".to_owned(),
            Some(raw_line.to_owned()),
            None,
        ),
        _ if raw_line.contains("Charm Slots") => (
            raw_line.replace("Slots", "Slot"),
            None,
            Some("+# Charm Slots".to_owned()),
        ),
        _ => (raw_line.to_owned(), None, None),
    }
}

/// Port of `PoE` 2 `swapInverse` (swaps antonyms without prepending `-`).
pub(in crate::extract::data_files::trade) fn swap_inverse(mod_line: &str) -> String {
    if mod_line.contains("increased") {
        replace_word_before(mod_line, "increased", "", "reduced")
    } else if mod_line.contains("reduced") {
        replace_word_before(mod_line, "reduced", "", "increased")
    } else if mod_line.contains("more") {
        replace_word_before(mod_line, "more", "", "less")
    } else if mod_line.contains("less") {
        replace_word_before(mod_line, "less", "", "more")
    } else if matches_expires_rate(mod_line, "slower") {
        replace_word_before(mod_line, "slower", "", "faster")
    } else if matches_expires_rate(mod_line, "faster") {
        replace_word_before(mod_line, "faster", "", "slower")
    } else {
        mod_line.to_owned()
    }
}

/// Finds the next `[+-]?#` in `text` at or after `from_byte`, returning `(start, end_exclusive)`.
fn find_signed_pound(text: &str, from_byte: usize) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    for pos in from_byte..bytes.len() {
        match bytes[pos] {
            b'#' => return Some((pos, pos + 1)),
            b'+' | b'-' if bytes.get(pos + 1) == Some(&b'#') => return Some((pos, pos + 2)),
            _ => {}
        }
    }
    None
}

/// Tokenizes numeric placeholders in `mod_line` guided by `[+-]?#` in `trade_text`.
pub(super) fn tokenize(trade_text: &str, mod_line: &str, invert: bool) -> Option<(Vec<f64>, bool)> {
    let mut tokens = Vec::new();
    let mut search_from = 0usize;
    let mut tokenize_offset = 0usize;
    let mut saw_plus = false;
    while let Some((pound_start, pound_end)) = find_signed_pound(trade_text, search_from) {
        search_from = pound_end;
        let tok = find_number_token(mod_line, pound_start + tokenize_offset)?;
        tokenize_offset += tok.end - tok.start - 1;
        let negative_sign = tok.sign == "-";
        let (min, max) = if invert ^ negative_sign {
            (-tok.max, -tok.min)
        } else {
            (tok.min, tok.max)
        };
        if tok.sign == "+" {
            saw_plus = true;
        }
        tokens.push(min);
        tokens.push(max);
    }
    Some((tokens, saw_plus))
}
