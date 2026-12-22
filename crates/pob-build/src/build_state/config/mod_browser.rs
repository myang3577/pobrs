//! Mod Browser catalog for the Configuration tab (`Modules/ConfigModBrowser.lua`).
//!
//! Collects supported modifier lines from the passive tree and item modifier pools, deduplicates
//! by numeric template, and sorts alphabetically ignoring numeric values.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use pob_core::Game;
use pob_core::mod_scalability::Roll;
use pob_data_gen::game_data::{AffixSource, GameDataBundle};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use super::BuildState;
use super::mod_lines::is_supported_mod_line;
use crate::evaluate::active_spec;

/// One supported modifier line shown in the Mod Browser, with its source categories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModBrowserEntry {
    /// Display modifier text (with mid-roll `0.5` applied for item affixes).
    pub text: String,
    /// Distinct source categories (for example `Notable Node`, `Item mod`, `Crafted mod`).
    pub sources: Vec<String>,
}

type ModBrowserCacheEntry = ((Game, String), Arc<[ModBrowserEntry]>);

/// Cache of Mod Browser lists keyed by `(game, tree_version)`.
#[derive(Debug)]
pub(crate) struct ModBrowserCache(Mutex<Vec<ModBrowserCacheEntry>>);

impl ModBrowserCache {
    pub(crate) const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    pub(crate) fn clear_game(&self, game: Game) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|((cached_game, _), _)| *cached_game != game);
    }

    fn get(&self, game: Game, tree_version: &str) -> Option<Arc<[ModBrowserEntry]>> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|((g, v), _)| *g == game && v == tree_version)
            .map(|(_, entries)| Arc::clone(entries))
    }

    fn put(&self, game: Game, tree_version: String, entries: Arc<[ModBrowserEntry]>) {
        let mut guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        guard.retain(|((g, v), _)| !(*g == game && *v == tree_version));
        guard.push(((game, tree_version), entries));
    }
}

struct ModAccum {
    text: String,
    sources: BTreeSet<String>,
    supported: bool,
}

/// Replaces numeric ranges and numbers with `#` and lowercases (`getModTemplate`).
pub(super) fn mod_template(text: &str) -> String {
    let ranged = replace_parenthesized_ranges(text);
    replace_numbers(&ranged).to_ascii_lowercase()
}

fn rewrite_tokens(
    text: &str,
    mut match_at: impl FnMut(&[u8], usize, &mut String) -> Option<usize>,
) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if let Some(end) = match_at(bytes, i, &mut out) {
            i = end;
            continue;
        }
        let ch = text[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Replaces `([+-]?)((-?\d+\.?\d*)-(-?\d+\.?\d*))` with `$1#`.
fn replace_parenthesized_ranges(text: &str) -> String {
    rewrite_tokens(text, |bytes, i, out| {
        let sign_offset = usize::from(matches!(bytes[i], b'+' | b'-'));
        if bytes.get(i + sign_offset) == Some(&b'(')
            && let Some(end) = match_range_parens(bytes, i + sign_offset)
        {
            if sign_offset == 1 {
                out.push(char::from(bytes[i]));
            }
            out.push('#');
            return Some(end);
        }
        None
    })
}

/// Matches `(-?\d+\.?\d*--?\d+\.?\d*)` starting at `(` and returns the index after `)`.
fn match_range_parens(bytes: &[u8], open: usize) -> Option<usize> {
    let after_first = scan_signed_number(bytes, open + 1)?;
    if bytes.get(after_first) != Some(&b'-') {
        return None;
    }
    let after_second = scan_signed_number(bytes, after_first + 1)?;
    (bytes.get(after_second) == Some(&b')')).then_some(after_second + 1)
}

fn scan_signed_number(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    if bytes.get(i) == Some(&b'-') {
        i += 1;
    }
    scan_unsigned_number(bytes, i)
}

fn scan_unsigned_number(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    if i == start {
        return None;
    }
    if bytes.get(i) == Some(&b'.') {
        i += 1;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
    }
    Some(i)
}

/// Replaces `%d+%.?%d*` with `#`.
fn replace_numbers(text: &str) -> String {
    rewrite_tokens(text, |bytes, i, out| {
        let end = scan_unsigned_number(bytes, i)?;
        out.push('#');
        Some(end)
    })
}

/// Stripped alphabetical sort key (`template:gsub("#", " "):gsub("[^%a]+", " ")`, trimmed).
pub(super) fn sort_key(template: &str) -> String {
    let mut out = String::with_capacity(template.len());
    let mut in_space = true;
    for ch in template.chars() {
        if ch.is_ascii_alphabetic() {
            out.push(ch);
            in_space = false;
        } else if !in_space {
            out.push(' ');
            in_space = true;
        }
    }
    out.trim().to_owned()
}

fn add_mod_line(set: &mut HashMap<String, ModAccum>, line: &str, source: &str, supported: bool) {
    let template = mod_template(line);
    if let Some(entry) = set.get_mut(&template) {
        entry.sources.insert(source.to_owned());
        if supported && !entry.supported {
            line.clone_into(&mut entry.text);
            entry.supported = true;
        } else if line < entry.text.as_str() && (supported || !entry.supported) {
            line.clone_into(&mut entry.text);
        }
    } else {
        let mut sources = BTreeSet::new();
        sources.insert(source.to_owned());
        set.insert(
            template,
            ModAccum {
                text: line.to_owned(),
                sources,
                supported,
            },
        );
    }
}

fn node_type_label(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Normal => "Normal",
        NodeKind::Notable => "Notable",
        NodeKind::Keystone => "Keystone",
        NodeKind::Mastery => "Mastery",
        NodeKind::JewelSocket => "Socket",
        NodeKind::ClassStart => "ClassStart",
        NodeKind::AscendancyStart => "AscendClassStart",
    }
}

fn node_source(node: &TreeNode, bloodlines: &HashSet<&str>) -> String {
    let prefix = match node.ascendancy_name.as_deref() {
        Some(name) if bloodlines.contains(name) => "Bloodline ",
        Some(_) => "Ascendancy ",
        None => "",
    };
    format!("{prefix}{} Node", node_type_label(node.kind))
}

fn collect_node_stats(
    parser: &crate::GameModParser,
    stats: &[String],
    source: &str,
    set: &mut HashMap<String, ModAccum>,
) {
    let lines: Vec<&str> = stats
        .iter()
        .flat_map(|stat| stat.lines())
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let mut start = 0;
    while let Some(&first) = lines.get(start) {
        let mut next = start + 1;
        let mut text = first.to_owned();
        let mut supported = is_supported_mod_line(parser, &text);
        if !supported {
            let mut combined = text.clone();
            for (offset, tail) in lines[next..].iter().enumerate() {
                combined.push(' ');
                combined.push_str(tail);
                if is_supported_mod_line(parser, &combined) {
                    text = combined;
                    supported = true;
                    next += offset + 1;
                    break;
                }
            }
        }
        add_mod_line(set, &text, source, supported);
        start = next;
    }
}

fn collect_mastery_mods(
    parser: &crate::GameModParser,
    tree: &PassiveTreeData,
    effect_ids: &[u32],
    set: &mut HashMap<String, ModAccum>,
) {
    for &effect_id in effect_ids {
        let Some(stats) = tree.mastery_effect_stats(effect_id) else {
            continue;
        };
        for stat_line in stats {
            let supported = is_supported_mod_line(parser, stat_line);
            add_mod_line(set, stat_line, "Mastery Node", supported);
        }
    }
}

fn collect_tree_mods(
    parser: &crate::GameModParser,
    tree: &PassiveTreeData,
    set: &mut HashMap<String, ModAccum>,
) {
    let bloodlines: HashSet<&str> = tree
        .alternate_ascendancies
        .iter()
        .flat_map(|alt| [alt.upstream_id.as_str(), alt.name.as_str()])
        .collect();
    for node in &tree.nodes {
        if node.kind == NodeKind::Mastery && !node.mastery_effect_ids.is_empty() {
            collect_mastery_mods(parser, tree, &node.mastery_effect_ids, set);
        } else {
            let source = node_source(node, &bloodlines);
            collect_node_stats(parser, &node.stats, &source, set);
        }
    }
}

fn apply_mid_range(game: Game, line: &str) -> String {
    match game {
        Game::Poe1 => pob_poe1::item::apply_range(line, Roll::One(0.5), 1.0, None),
        Game::Poe2 => pob_poe2::item::apply_range(line, 0.5, 1.0),
    }
}

/// Returns the source label of an affix pool, or `None` for the pools that upstream does not
/// list. Essences and Liquid Emotions are modifiers of `ModExplicit.lua` (`PoE` 1) and
/// `ModJewel.lua` (`PoE` 2), which upstream lists.
fn affix_source_label(game: Game, source: AffixSource) -> Option<&'static str> {
    match (game, source) {
        (_, AffixSource::ClusterJewel | AffixSource::Necropolis)
        // `PoE` 2 skips `itemMods.Item` (`ModItem.lua`), the source of its essences.
        | (
            Game::Poe2,
            AffixSource::Explicit | AffixSource::RuneInfluenced | AffixSource::Essence,
        ) => None,
        (_, AffixSource::Master) => Some("Crafted mod"),
        (_, AffixSource::Veiled) => Some("Veiled mod"),
        _ => Some("Item mod"),
    }
}

fn collect_item_mods(
    parser: &crate::GameModParser,
    data: &GameDataBundle,
    set: &mut HashMap<String, ModAccum>,
) {
    let game = parser.game();
    let mut ranged_cache: HashMap<String, (String, bool)> = HashMap::new();
    let mut add_line = |raw: &str, source: &str| {
        let (ranged, supported) = if let Some(hit) = ranged_cache.get(raw) {
            hit
        } else {
            let ranged = apply_mid_range(game, raw);
            let supported = is_supported_mod_line(parser, &ranged);
            ranged_cache
                .entry(raw.to_owned())
                .or_insert((ranged, supported))
        };
        add_mod_line(set, ranged, source, *supported);
    };
    for affix in &data.item_affixes {
        let Some(source) = affix_source_label(game, affix.source) else {
            continue;
        };
        for line in &affix.lines {
            add_line(line, source);
        }
    }
    for foulborn in &data.foulborn {
        for line in &foulborn.mutated {
            add_line(line, "Item mod");
        }
    }
}

/// Builds the sorted Mod Browser entries from `tree`, `data`, and `parser`.
pub(super) fn build_mod_browser_entries(
    parser: &crate::GameModParser,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
) -> Vec<ModBrowserEntry> {
    let mut set = HashMap::new();
    collect_tree_mods(parser, tree, &mut set);
    collect_item_mods(parser, data, &mut set);
    let mut rows: Vec<(String, String, ModBrowserEntry)> = set
        .into_iter()
        .filter(|(_, accum)| accum.supported)
        .map(|(template, accum)| {
            let key = sort_key(&template);
            let entry = ModBrowserEntry {
                text: accum.text,
                sources: accum.sources.into_iter().collect(),
            };
            (key, template, entry)
        })
        .collect();
    rows.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.text.cmp(&b.2.text))
    });
    rows.into_iter().map(|(_, _, entry)| entry).collect()
}

impl BuildState {
    /// Lists the supported modifiers of `game` for the Mod Browser popup. Returns an empty list
    /// when the game data of `game` is not loaded.
    #[must_use]
    pub fn list_mod_browser_entries(&self, game: Game) -> Vec<ModBrowserEntry> {
        let Some(game_data) = self.game_data(game) else {
            return Vec::new();
        };
        let tree = self
            .active_build()
            .filter(|doc| doc.game == game)
            .and_then(|doc| active_spec(doc).and_then(|spec| spec.tree_version.as_deref()))
            .and_then(|version| game_data.tree_for_version(Some(version)).ok())
            .unwrap_or(&game_data.tree);
        if let Some(cached) = self.mod_browser_cache.get(game, &tree.tree_version) {
            return cached.to_vec();
        }
        let entries = build_mod_browser_entries(&game_data.mod_parser, tree, &game_data.data);
        let shared: Arc<[ModBrowserEntry]> = Arc::from(entries);
        self.mod_browser_cache
            .put(game, tree.tree_version.clone(), Arc::clone(&shared));
        shared.to_vec()
    }
}
