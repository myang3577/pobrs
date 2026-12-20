//! Parses `.csd` stat description files from game bundles (`Data/StatDescriptions/*.csd` for
//! `PoE` 2, `Metadata/StatDescriptions/*.csd` for `PoE` 1), matching upstream
//! `Export/statdesc.lua`.

use std::collections::HashMap;

use pob_core::Game;
use pob_game_files::GameFiles;

use crate::extract::tables::decode_utf16_le;

/// Limit matching one stat's minimum value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::extract) enum Limit {
    Not(i32),
    Range(Option<i32>, Option<i32>),
}

impl Limit {
    pub(in crate::extract) const fn matches(self, value: f64) -> bool {
        match self {
            Self::Not(forbidden) => (value - forbidden as f64).abs() > f64::EPSILON,
            Self::Range(min, max) => {
                let above_min = match min {
                    Some(lo) => value >= lo as f64,
                    None => true,
                };
                let below_max = match max {
                    Some(hi) => value <= hi as f64,
                    None => true,
                };
                above_min && below_max
            }
        }
    }
}

/// One transform directive on a stat description line (for example `negate 1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::extract) struct SpecialOp {
    pub(in crate::extract) key: String,
    pub(in crate::extract) stat_index: Option<usize>,
}

/// One wording variant inside a stat descriptor.
#[derive(Debug, Clone)]
pub(in crate::extract) struct Variant {
    pub(in crate::extract) limits: Vec<Limit>,
    pub(in crate::extract) text: String,
    pub(in crate::extract) ops: Vec<SpecialOp>,
}

/// A parsed stat descriptor block (`description` ...).
#[derive(Debug, Clone)]
pub(in crate::extract) struct Descriptor {
    pub(in crate::extract) order: u32,
    pub(in crate::extract) stats: Vec<String>,
    pub(in crate::extract) variants: Vec<Variant>,
}

/// Loaded stat descriptions indexed by stat ID.
pub(in crate::extract) struct StatDescriptorTable {
    pub(in crate::extract) game: Game,
    pub(in crate::extract) descriptors: Vec<Descriptor>,
    pub(in crate::extract) by_stat: HashMap<String, usize>,
}

struct ParseCursor {
    next_order: u32,
    current: Option<usize>,
    in_default_lang: bool,
}

impl StatDescriptorTable {
    /// Loads the `.csd` file and its `include` chain for `game`.
    pub(in crate::extract) fn load(files: &GameFiles, game: Game) -> Result<Self, String> {
        let entry_path = match game {
            Game::Poe1 => "Metadata/StatDescriptions/tincture_stat_descriptions.csd",
            Game::Poe2 => "Data/StatDescriptions/stat_descriptions.csd",
        };
        Self::load_files(files, game, &[entry_path])
    }

    pub(in crate::extract) fn load_files(
        files: &GameFiles,
        game: Game,
        paths: &[&str],
    ) -> Result<Self, String> {
        let mut table = Self {
            game,
            descriptors: Vec::new(),
            by_stat: HashMap::new(),
        };
        for path in paths {
            table.parse_file(files, path, &mut 1)?;
        }
        Ok(table)
    }

    fn parse_file(
        &mut self,
        files: &GameFiles,
        path: &str,
        next_order: &mut u32,
    ) -> Result<(), String> {
        let raw = files
            .read(path)
            .map_err(|err| format!("failed to read {path}: {err}"))?;
        let text =
            decode_utf16_le(&raw).map_err(|err| format!("failed to decode {path}: {err}"))?;
        let mut cursor = ParseCursor {
            next_order: *next_order,
            current: None,
            in_default_lang: false,
        };
        for line in text.lines() {
            if let Some(include_path) = parse_include(line) {
                self.parse_file(files, include_path, &mut cursor.next_order)?;
            } else {
                self.process_line(line, &mut cursor);
            }
        }
        *next_order = cursor.next_order;
        Ok(())
    }

    fn process_line(&mut self, line: &str, cursor: &mut ParseCursor) {
        if let Some(stat) = parse_no_description(line) {
            let idx = self.push_descriptor(0);
            self.by_stat.insert(stat.to_owned(), idx);
            return;
        }
        if is_description_header(line) {
            let idx = self.push_descriptor(cursor.next_order);
            cursor.next_order += 1;
            cursor.current = Some(idx);
            cursor.in_default_lang = true;
            return;
        }
        let Some(cur_idx) = cursor.current else {
            return;
        };
        if self.descriptors[cur_idx].stats.is_empty() {
            if let Some(stats) = parse_stat_list(line) {
                for stat in &stats {
                    self.by_stat.insert(stat.clone(), cur_idx);
                }
                self.descriptors[cur_idx].stats = stats;
            }
            return;
        }
        if is_lang_header(line) {
            cursor.in_default_lang = false;
            return;
        }
        if cursor.in_default_lang
            && !line.contains("table_only")
            && let Some(variant) = parse_variant_line(line, self.game)
        {
            self.descriptors[cur_idx].variants.push(variant);
        }
    }

    fn push_descriptor(&mut self, order: u32) -> usize {
        let idx = self.descriptors.len();
        self.descriptors.push(Descriptor {
            order,
            stats: Vec::new(),
            variants: Vec::new(),
        });
        idx
    }

    /// Returns the order of `stat` (used by `PoE` 1 granted-effect ordering).
    pub(in crate::extract) fn stat_order(&self, stat: &str) -> Option<u32> {
        let idx = *self.by_stat.get(stat)?;
        Some(self.descriptors[idx].order)
    }
}

fn parse_include(line: &str) -> Option<&str> {
    line.trim().strip_prefix("include \"")?.strip_suffix('"')
}

fn parse_no_description(line: &str) -> Option<&str> {
    let stat = line
        .split_once("no_description ")?
        .1
        .split_whitespace()
        .next()?;
    (!stat.is_empty()).then_some(stat)
}

fn is_description_header(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.starts_with("handed_description")
        || (trimmed.contains("description") && !trimmed.contains("_description"))
}

fn is_lang_header(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.starts_with("lang \"") && trimmed.ends_with('"')
}

fn parse_stat_list(line: &str) -> Option<Vec<String>> {
    let mut parts = line.split_whitespace();
    let count: usize = parts.next()?.parse().ok()?;
    let stats: Vec<String> = parts.take(count).map(str::to_owned).collect();
    (!stats.is_empty()).then_some(stats)
}

fn parse_variant_line(line: &str, game: Game) -> Option<Variant> {
    let open_quote = line.find('"')?;
    let after_open = &line[open_quote + 1..];
    let close_quote = after_open.find('"')?;
    let prefix = line[..open_quote].trim();
    if prefix.is_empty() {
        return None;
    }
    let raw_text = &after_open[..close_quote];
    let special = after_open[close_quote + 1..].trim();

    let mut limit_tokens: Vec<&str> = prefix.split_whitespace().collect();
    if limit_tokens
        .last()
        .is_some_and(|tok| tok.bytes().all(|b| b.is_ascii_alphabetic() || b == b'_'))
    {
        let _ = limit_tokens.pop();
    }
    if limit_tokens.is_empty() {
        return None;
    }
    let limits = limit_tokens
        .into_iter()
        .map(|tok| parse_limit(tok, game))
        .collect::<Option<Vec<_>>>()?;

    let mut text = escape_ggg_string(raw_text);
    if game == Game::Poe2 {
        text = fix_poe2_escapes(&text);
    }
    let ops = parse_special_ops(special);
    Some(Variant { limits, text, ops })
}

#[derive(Clone, Copy)]
enum Bound {
    Wildcard,
    Value(i32),
}

impl Bound {
    const fn to_option(self) -> Option<i32> {
        match self {
            Self::Wildcard => None,
            Self::Value(v) => Some(v),
        }
    }
}

fn parse_limit(token: &str, game: Game) -> Option<Limit> {
    if token == "#" {
        return Some(Limit::Range(None, None));
    }
    if let Some(neg) = token.strip_prefix('!') {
        return neg.parse::<i32>().ok().map(Limit::Not);
    }
    if let Some((left, right)) = token.split_once('|') {
        let lo = parse_bound(clean_poe1_typo(left, game))?.to_option();
        let hi = parse_bound(clean_poe1_typo(right, game))?.to_option();
        return Some(Limit::Range(lo, hi));
    }
    let exact = token.parse::<i32>().ok()?;
    Some(Limit::Range(Some(exact), Some(exact)))
}

/// `PoE` 1 3.30 `stat_descriptions` has the typo `1|99#`.
fn clean_poe1_typo(part: &str, game: Game) -> &str {
    if game == Game::Poe1 && part.len() > 1 && part.ends_with('#') {
        &part[..part.len() - 1]
    } else {
        part
    }
}

fn parse_bound(part: &str) -> Option<Bound> {
    if part == "#" {
        Some(Bound::Wildcard)
    } else {
        part.parse::<i32>().ok().map(Bound::Value)
    }
}

fn parse_special_ops(special: &str) -> Vec<SpecialOp> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for ch in special.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '%' {
            current.push(ch);
        } else if !current.is_empty() {
            tokens.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    let mut ops = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let key = tokens[i].clone();
        if key == "canonical_line" {
            ops.push(SpecialOp {
                key,
                stat_index: None,
            });
            i += 1;
        } else if let Some(value) = tokens.get(i + 1) {
            ops.push(SpecialOp {
                key,
                stat_index: value.parse::<usize>().ok(),
            });
            i += 2;
        } else {
            i += 1;
        }
    }
    ops
}

/// Ports `escapeGGGString` from upstream `Modules/Common.lua`.
pub(in crate::extract) fn escape_ggg_string(text: &str) -> String {
    strip_square_links(&strip_angle_brace_tags(text))
}

fn strip_angle_brace_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(lt) = rest.find('<') {
        let after_lt = &rest[lt + 1..];
        if let Some(gt) = after_lt.find('>')
            && let Some(after_brace) = after_lt[gt + 1..].strip_prefix('{')
            && let Some(close) = after_brace.find('}')
        {
            out.push_str(&rest[..lt]);
            out.push_str(&after_brace[..close]);
            rest = &after_brace[close + 1..];
            continue;
        }
        out.push_str(&rest[..=lt]);
        rest = &rest[lt + 1..];
    }
    out.push_str(rest);
    out
}

fn strip_square_links(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let after_open = &rest[open + 1..];
        if let Some(close) = after_open.find(']') {
            let inner = &after_open[..close];
            out.push_str(&rest[..open]);
            out.push_str(inner.split_once('|').map_or(inner, |(_, label)| label));
            rest = &after_open[close + 1..];
            continue;
        }
        out.push_str(&rest[..=open]);
        rest = &rest[open + 1..];
    }
    out.push_str(rest);
    out
}

/// Ports `PoE` 2 `text:gsub("\\([^nb])", "\\n%1")`.
fn fix_poe2_escapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\'
            && let Some(&next) = chars.peek()
            && next != 'n'
            && next != 'b'
        {
            out.push_str("\\n");
            continue;
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_ggg_markup() {
        assert_eq!(
            escape_ggg_string("+{0} to <enchanted>{[MaximumLife|maximum Life]}"),
            "+{0} to maximum Life"
        );
        assert_eq!(
            escape_ggg_string("Grants [Fire] [Damage|damage]"),
            "Grants Fire damage"
        );
    }

    #[test]
    fn parses_poe1_typo_limit_and_negated_limit() {
        assert_eq!(
            parse_limit("1|99#", Game::Poe1),
            Some(Limit::Range(Some(1), Some(99)))
        );
        assert_eq!(parse_limit("!0", Game::Poe2), Some(Limit::Not(0)));
        assert_eq!(parse_limit("#", Game::Poe2), Some(Limit::Range(None, None)));
    }
}
