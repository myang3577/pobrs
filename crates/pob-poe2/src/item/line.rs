//! Item mod lines and the `{...}` annotations that precede them.

use std::collections::BTreeSet;

use super::range::apply_range;

/// Default roll position for ranged lines without a `{range:...}` tag (`defaultItemAffixQuality`).
const DEFAULT_RANGE: f64 = 0.5;

/// Marker on a mod line, written as `{name}` before the line or ` (name)` after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LineFlag {
    /// Added by crafting.
    Crafted,
    /// Custom modifier.
    Custom,
    /// Turned off by the user.
    Disabled,
    /// Enchantment or instilled modifier.
    Enchant,
    /// Fractured modifier.
    Fractured,
    /// Implicit modifier.
    Implicit,
    /// Desecrated modifier.
    Desecrated,
    /// Mutated modifier.
    Mutated,
    /// Granted by a socketed rune or soul core.
    Rune,
    /// Not affected by modifier magnitude effects.
    Unscalable,
    /// Prefix modifier.
    Prefix,
    /// Suffix modifier.
    Suffix,
}

impl LineFlag {
    /// Returns the flag for a lower-case name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "crafted" => Self::Crafted,
            "custom" => Self::Custom,
            "disabled" => Self::Disabled,
            "enchant" => Self::Enchant,
            "fractured" => Self::Fractured,
            "implicit" => Self::Implicit,
            "desecrated" => Self::Desecrated,
            "mutated" => Self::Mutated,
            "rune" => Self::Rune,
            "unscalable" => Self::Unscalable,
            "prefix" => Self::Prefix,
            "suffix" => Self::Suffix,
            _ => return None,
        })
    }
}

/// One modifier line of an item, with annotations removed from the text.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModLine {
    /// Line text. It can hold `(min-max)` ranges.
    pub line: String,
    /// Roll position from `{range:...}`, from 0 to 1.
    pub range: Option<f64>,
    /// Corrupted roll position from `{corruptedRange:...}`.
    pub corrupted_range: Option<f64>,
    /// Flags from `{flag}` and ` (flag)` markers.
    pub flags: BTreeSet<LineFlag>,
    /// Mod tags from `{tags:a,b}`.
    pub tags: Vec<String>,
    /// Variants that show this line, from `{variant:1,2}`. `None` means every variant.
    pub variants: Option<BTreeSet<u32>>,
    /// Versions that show this line, from `{version:1,2}`. `None` means every version.
    pub versions: Option<BTreeSet<u32>>,
    /// Variant groups of this line, from `{group:1,2}`.
    pub groups: Option<BTreeSet<u32>>,
    /// Base variants that show this line, from `{base:1,2}`. `None` means every base variant.
    pub bases: Option<BTreeSet<u32>>,
    /// Augment type of a line rebuilt from the rune tables.
    pub augment_kind: Option<String>,
    /// This bonded line belongs to the augment that unlocks other Idols.
    pub from_idol_unlock_source: bool,
    /// The text with resolved values, from [`super::Item::resolve_values`].
    pub value_text: Option<String>,
    /// Index of the line in the item text. `None` for a line that the text does not hold.
    pub source: Option<usize>,
}

impl ModLine {
    /// Returns `true` when the line carries `flag`.
    #[must_use]
    pub fn has(&self, flag: LineFlag) -> bool {
        self.flags.contains(&flag)
    }

    /// Returns the line text with its ranges resolved at the roll position.
    ///
    /// A line without a `{range:...}` tag uses the default roll of 0.5. Without
    /// [`super::Item::resolve_values`], the values have no magnitude.
    #[must_use]
    pub fn text(&self) -> String {
        self.value_text
            .clone()
            .unwrap_or_else(|| apply_range(&self.line, self.effective_range(), 1.0))
    }

    /// Effective roll position in `[0.0, 1.0]`, defaulting to `0.5`.
    #[must_use]
    pub fn effective_range(&self) -> f64 {
        self.range.unwrap_or(DEFAULT_RANGE)
    }
}

/// Parses a comma-separated list of positive ids, ignoring other characters.
#[must_use]
pub fn parse_id_list(spec: &str) -> BTreeSet<u32> {
    spec.split(|c: char| !c.is_ascii_digit())
        .filter_map(|part| part.parse().ok())
        .collect()
}

/// Applies one `{name:value}` annotation to `line`.
fn apply_annotation(line: &mut ModLine, name: &str, value: &str) {
    match name {
        "variant" => line.variants = Some(parse_id_list(value)),
        "version" => line.versions = Some(parse_id_list(value)),
        "group" => line.groups = Some(parse_id_list(value)),
        "base" => line.bases = Some(parse_id_list(value)),
        "tags" => line.tags.extend(
            value
                .split(|c: char| !(c.is_ascii_alphabetic() || c == '_'))
                .filter(|t| !t.is_empty())
                .map(str::to_owned),
        ),
        "range" => line.range = value.parse().ok(),
        "corruptedRange" => line.corrupted_range = value.parse().ok(),
        _ => {
            if let Some(flag) = LineFlag::from_name(name) {
                line.flags.insert(flag);
            }
        }
    }
}

/// Removes every `{name:value}` annotation from `text` and applies it to `line`.
fn strip_braces(text: &str, line: &mut ModLine) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest.get(open..).and_then(|r| r.find('}')) else {
            break;
        };
        out.push_str(rest.get(..open).unwrap_or_default());
        let inner = rest.get(open + 1..open + close).unwrap_or_default();
        let name_len = inner
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(inner.len());
        let (name, value) = inner.split_at(name_len);
        apply_annotation(line, name, value.strip_prefix(':').unwrap_or(value));
        rest = rest.get(open + close + 1..).unwrap_or_default();
    }
    out.push_str(rest);
    out
}

/// Removes every ` (lowercase)` suffix marker and records the known flags.
fn strip_parens(text: &str, line: &mut ModLine) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find(" (") {
        let after = rest.get(pos + 2..).unwrap_or_default();
        let word_len = after
            .find(|c: char| !c.is_ascii_lowercase())
            .unwrap_or(after.len());
        if word_len > 0 && after.get(word_len..).is_some_and(|r| r.starts_with(')')) {
            out.push_str(rest.get(..pos).unwrap_or_default());
            if let Some(flag) = after.get(..word_len).and_then(LineFlag::from_name) {
                line.flags.insert(flag);
            }
            rest = after.get(word_len + 1..).unwrap_or_default();
        } else {
            out.push_str(rest.get(..pos + 2).unwrap_or_default());
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// Parses an item line into a [`ModLine`], moving `{...}` annotations into fields.
#[must_use]
pub fn parse_mod_line(raw: &str) -> ModLine {
    let mut line = ModLine::default();
    let without_braces = strip_braces(raw, &mut line);
    let mut text = strip_parens(&without_braces, &mut line);
    for suffix in [" - Unscalable Value", " — Unscalable Value"] {
        if let Some(stripped) = text.strip_suffix(suffix) {
            line.flags.insert(LineFlag::Unscalable);
            text = stripped.to_owned();
        }
    }
    if text.contains("(...)") {
        text = text.replace("(...)", "");
    }
    text.trim().clone_into(&mut line.line);
    line
}
