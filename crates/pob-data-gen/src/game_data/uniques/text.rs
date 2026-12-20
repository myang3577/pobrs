//! Item text block reader, text sanitization, tag helpers, and base item index.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use crate::game_data::BaseItemDef;

pub(super) struct UniqueSource {
    pub(super) path: PathBuf,
    pub(super) raw: String,
}

impl UniqueSource {
    pub(super) fn new(path: impl Into<PathBuf>, raw: String) -> Self {
        Self {
            path: path.into(),
            raw,
        }
    }
}

/// Returns trimmed, non-empty lines from `text`.
pub(super) fn non_empty_lines(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect()
}

/// Reads blank-line-separated item blocks from a `.txt` source file, ignoring `#` comments.
pub(super) fn read_item_blocks(path: &Path) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(path)
        .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    Ok(parse_item_blocks(&text))
}

/// Splits blank-line-separated item blocks from `text`, ignoring `#` comment lines.
pub(super) fn parse_item_blocks(text: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.starts_with('#') {
            continue;
        }
        if line.is_empty() {
            if !current.is_empty() {
                blocks.push(current.join("\n"));
                current.clear();
            }
        } else {
            current.push(line);
        }
    }
    if !current.is_empty() {
        blocks.push(current.join("\n"));
    }
    blocks
}

/// Upstream `Common.lua` `sanitiseText`: strips `<...>` markup and replaces non-ASCII punctuation
/// and accented vowels used in item titles and bases.
pub(super) fn sanitise_text(text: &str) -> String {
    if !text.bytes().any(|b| b >= 0x80 || b == b'<') {
        return text.to_owned();
    }
    let stripped = strip_angle_brackets(text);
    let mut out = String::with_capacity(stripped.len());
    for ch in stripped.chars() {
        match ch {
            '\u{2010}'..='\u{2015}' | '\u{2212}' => out.push('-'),
            '\u{200B}' => {}
            '\u{00E4}' => out.push('a'),
            '\u{00F6}' => out.push('o'),
            c if c.is_ascii() => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

/// Removes balanced `<...>` spans (matching Lua `%b<>`).
fn strip_angle_brackets(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth = 0_usize;
    let mut start = None;
    for (idx, ch) in text.char_indices() {
        match ch {
            '<' => {
                if depth == 0 {
                    start = Some(idx);
                }
                depth += 1;
            }
            '>' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    start = None;
                }
            }
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    if let Some(unclosed) = start {
        out.push_str(&text[unclosed..]);
    }
    out
}

/// Removes all `{...}` tag prefixes from a line (matching Lua `line:gsub("{[^}]*}", "")`).
pub(super) fn strip_brace_tags(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_brace = false;
    for ch in line.chars() {
        match ch {
            '{' => in_brace = true,
            '}' if in_brace => in_brace = false,
            _ if !in_brace => out.push(ch),
            _ => {}
        }
    }
    out
}

/// Returns whether `line` contains a numeric value range `(min-max)`.
pub(super) fn has_value_range(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'('
            && let Some(len) = range_body_len(&bytes[i + 1..])
            && bytes.get(i + 1 + len) == Some(&b')')
        {
            return true;
        }
        i += 1;
    }
    false
}

fn range_body_len(bytes: &[u8]) -> Option<usize> {
    let n1 = signed_number_len(bytes)?;
    if bytes.get(n1) != Some(&b'-') {
        return None;
    }
    let n2 = signed_number_len(&bytes[n1 + 1..])?;
    Some(n1 + 1 + n2)
}

fn signed_number_len(bytes: &[u8]) -> Option<usize> {
    let sign = usize::from(bytes.first() == Some(&b'-'));
    let mut pos = sign;
    let mut digits = 0;
    while let Some(&b) = bytes.get(pos) {
        if b.is_ascii_digit() {
            digits += 1;
            pos += 1;
        } else if b == b'.' && digits > 0 {
            pos += 1;
        } else {
            break;
        }
    }
    (digits > 0).then_some(pos)
}

/// Fast base item lookup index matching [`crate::game_data::GameDataBundle`].
pub(super) struct BaseIndex<'a> {
    by_name: HashMap<String, Vec<&'a BaseItemDef>>,
    by_id: HashMap<String, &'a BaseItemDef>,
    all_names_desc: Vec<String>,
}

impl<'a> BaseIndex<'a> {
    /// Indexes `bases` (and optional `PoE` 2 `renamed_bases`), ordering duplicate names with the
    /// default base first.
    pub(super) fn new(bases: &'a [BaseItemDef], renamed_bases: &BTreeMap<String, String>) -> Self {
        let mut by_name: HashMap<String, Vec<&'a BaseItemDef>> =
            HashMap::with_capacity(bases.len());
        let mut by_id: HashMap<String, &'a BaseItemDef> = HashMap::with_capacity(bases.len());
        for base in bases {
            let group = by_name.entry(base.name.clone()).or_default();
            let pos = group.partition_point(|other| other.is_default_over(base));
            group.insert(pos, base);
            if let Some(id) = &base.base_id {
                by_id.insert(id.clone(), base);
            }
        }
        for (old_name, new_name) in renamed_bases {
            if let Some(group) = by_name.get(new_name).cloned() {
                by_name.insert(old_name.clone(), group);
            }
        }
        let mut all_names_desc: Vec<String> = by_name.keys().cloned().collect();
        all_names_desc.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        Self {
            by_name,
            by_id,
            all_names_desc,
        }
    }

    pub(super) fn default_by_name(&self, name: &str) -> Option<&'a BaseItemDef> {
        self.by_name.get(name)?.first().copied()
    }

    pub(super) fn all_by_name(&self, name: &str) -> &[&'a BaseItemDef] {
        self.by_name.get(name).map_or(&[], Vec::as_slice)
    }

    pub(super) fn by_id(&self, id: &str) -> Option<&'a BaseItemDef> {
        self.by_id.get(id).copied()
    }

    pub(super) fn has_name(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }

    /// Finds the longest known base name contained in `text` (for magic items without a separate
    /// base line).
    pub(super) fn longest_in(&self, text: &str) -> Option<&'a BaseItemDef> {
        self.all_names_desc
            .iter()
            .find(|name| text.contains(name.as_str()))
            .and_then(|name| self.default_by_name(name))
    }
}
