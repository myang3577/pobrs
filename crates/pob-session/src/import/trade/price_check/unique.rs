//! The fixed mods of a unique item from the game data. A mod that every copy of the unique item
//! has with the same value stays off; every other explicit mod or implicit mod starts on.

use std::collections::HashSet;

use pob_data_gen::game_data::{BaseItemDef, GameDataBundle, UniqueItemDef};

use super::super::matching::pattern;
use super::known::is_base;
use crate::views::items::clipboard::game_item::{
    GameItem, GameItemModKind, GameItemModLine, GameItemRarity,
};

/// The lines of a unique item that are metadata, not modifiers.
const META_PREFIXES: [&str; 22] = [
    "Rarity:",
    "League:",
    "Source:",
    "Requires ",
    "Variant:",
    "Version:",
    "Selected ",
    "Has Alt",
    "Allow Duplicate",
    "Limited to:",
    "Radius:",
    "Quality:",
    "Sockets:",
    "LevelReq:",
    "Armour:",
    "Evasion:",
    "Energy Shield:",
    "Crafted:",
    "Item Level:",
    "Shaper Item",
    "Elder Item",
    "Fractured Item",
];

/// State lines at the end of a unique item text in the game data.
const STATE_LINES: [&str; 8] = [
    "Corrupted",
    "Mirrored",
    "Split",
    "Shaper Item",
    "Elder Item",
    "Fractured Item",
    "Synthesised Item",
    "Unmodifiable",
];

/// The patterns of the mods that every copy of a unique item has with the same value.
#[derive(Debug)]
pub(super) struct UniqueFixed {
    explicits: HashSet<String>,
    implicits: HashSet<String>,
}

impl UniqueFixed {
    /// Whether `lines` of `kind` belong to every copy of the unique item with the same value.
    pub(super) fn is_fixed(&self, kind: GameItemModKind, lines: &[GameItemModLine]) -> bool {
        let fixed = if kind.is_explicit() {
            &self.explicits
        } else if kind == GameItemModKind::Implicit {
            &self.implicits
        } else {
            return false;
        };
        lines
            .iter()
            .all(|line| fixed.contains(&pattern(&line.text).0))
    }
}

/// The fixed mods of `item`, if `data` has its unique item entry.
pub(super) fn fixed_mods(item: &GameItem, data: Option<&GameDataBundle>) -> Option<UniqueFixed> {
    if item.rarity != GameItemRarity::Unique {
        return None;
    }
    let data = data?;
    let title = item.title.as_deref()?;
    let name = title.strip_prefix("Foulborn ").unwrap_or(title);
    let matches: Vec<&UniqueItemDef> = data
        .uniques
        .iter()
        .filter(|unique| unique.name == name)
        .collect();
    if matches.is_empty() {
        return None;
    }
    let of_base: Vec<&UniqueItemDef> = matches
        .iter()
        .copied()
        .filter(|unique| is_base(&unique.base_name, &item.base_type))
        .collect();
    let uniques = if of_base.is_empty() {
        &matches
    } else {
        &of_base
    };
    let mut explicits = HashSet::new();
    let mut varying = HashSet::new();
    for unique in uniques {
        collect_unique_explicits(unique, &mut explicits, &mut varying);
    }
    explicits.retain(|key| !varying.contains(key));
    let implicits = base_fixed_implicits(&item.base_type, &data.bases);
    Some(UniqueFixed {
        explicits,
        implicits,
    })
}

/// Adds the fixed and varying explicit line patterns of `unique` to `fixed` and `varying`.
fn collect_unique_explicits(
    unique: &UniqueItemDef,
    fixed: &mut HashSet<String>,
    varying: &mut HashSet<String>,
) {
    let lines: Vec<&str> = unique.raw.lines().collect();
    let versions = lines
        .iter()
        .filter(|line| line.starts_with("Version: "))
        .count();
    let current_variants: HashSet<usize> = lines
        .iter()
        .filter_map(|line| line.strip_prefix("Variant: "))
        .enumerate()
        .filter(|(_, name)| !is_legacy_variant(name))
        .map(|(index, _)| index + 1)
        .collect();

    for line in explicit_lines(&lines) {
        if STATE_LINES.contains(line) {
            continue;
        }
        let is_current_version = versions == 0
            || brace_numbers(line, "version").is_none_or(|vers| vers.contains(&versions));
        let is_variant = current_variants.len() > 1
            && brace_numbers(line, "variant")
                .is_some_and(|ids| !current_variants.iter().all(|id| ids.contains(id)));
        let clean = strip_braces(line);
        if clean.is_empty() {
            continue;
        }
        let key = pattern(clean).0;
        if is_variant || has_range(clean) {
            if is_current_version {
                varying.insert(key);
            }
        } else {
            fixed.insert(key);
        }
    }
}

/// The explicit mod lines of a unique item text in `data.uniques`.
fn explicit_lines<'a, 'b>(lines: &'b [&'a str]) -> &'b [&'a str] {
    if let Some(pos) = lines
        .iter()
        .position(|line| line.starts_with("Implicits: "))
    {
        let count = lines[pos]
            .strip_prefix("Implicits: ")
            .and_then(|count| count.trim().parse::<usize>().ok())
            .unwrap_or(0);
        let start = (pos + 1 + count).min(lines.len());
        return &lines[start..];
    }
    let mut start = 3.min(lines.len());
    while start < lines.len()
        && (META_PREFIXES
            .iter()
            .any(|prefix| lines[start].starts_with(prefix))
            || lines[start] == "Synthesised Item")
    {
        start += 1;
    }
    &lines[start..]
}

/// Whether a `Variant:` label names an older game version rather than a current item variant.
fn is_legacy_variant(name: &str) -> bool {
    if name.starts_with("Pre ")
        || name.starts_with("Pre.")
        || name.contains(" Pre ")
        || name.contains("(Pre ")
    {
        return true;
    }
    let mut parts = name.split('.');
    parts.clone().count() >= 2
        && parts.all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
}

/// The numbers inside `{tag:1,2,3}` in `line`, if the tag is present.
fn brace_numbers(line: &str, tag: &str) -> Option<Vec<usize>> {
    let prefix = format!("{{{tag}:");
    let (_, rest) = line.split_once(&prefix)?;
    let (nums, _) = rest.split_once('}')?;
    Some(
        nums.split(',')
            .filter_map(|num| num.trim().parse().ok())
            .collect(),
    )
}

/// Removes leading `{...}` metadata tags from a game data mod line.
fn strip_braces(mut line: &str) -> &str {
    while let Some(rest) = line.strip_prefix('{') {
        let Some((_, after)) = rest.split_once('}') else {
            break;
        };
        line = after;
    }
    line.trim()
}

/// Whether a game data mod line has a numeric roll range such as `(10-20)` or `(-35-35)`.
fn has_range(mut line: &str) -> bool {
    while let Some((_, after)) = line.split_once('(') {
        let Some((inside, rest)) = after.split_once(')') else {
            break;
        };
        if inside.contains('-') && !inside.contains(char::is_alphabetic) {
            return true;
        }
        line = rest;
    }
    false
}

/// The non-rolling implicit line patterns present on every base matching `base_type`.
fn base_fixed_implicits(base_type: &str, bases: &[BaseItemDef]) -> HashSet<String> {
    let mut matching = bases.iter().filter(|base| is_base(&base.name, base_type));
    let Some(first) = matching.next() else {
        return HashSet::new();
    };
    let fixed_of = |base: &BaseItemDef| -> HashSet<String> {
        base.implicit
            .as_deref()
            .into_iter()
            .flat_map(str::lines)
            .map(str::trim)
            .filter(|line| !line.is_empty() && !has_range(line))
            .map(|line| pattern(line).0)
            .collect()
    };
    let mut common = fixed_of(first);
    for base in matching {
        let next = fixed_of(base);
        common.retain(|key| next.contains(key));
    }
    common
}
