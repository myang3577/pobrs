//! Resolves 2D item art paths from [`ItemArtManifest`].

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::item_art::{ItemArtManifest, ItemCells};

use crate::views::items::BuildItemView;
use crate::views::items::clipboard::game_item::{GameItem, GameItemRarity};
use crate::{BuildSession, Sessions};

/// The orb that shows a captured beast.
const BEAST_ID: &str = "Metadata/Items/Currency/CurrencyItemisedCapturedMonster";

/// Item text and resolved fields used to look up item art.
#[derive(Debug, Clone, Copy)]
pub struct ItemArtSource<'a> {
    /// Raw item text.
    pub raw: &'a str,
    /// Resolved base name, when known.
    pub base_name: Option<&'a str>,
    /// Resolved base item metadata path, when known.
    pub base_id: Option<&'a str>,
    /// Effective 1-based variant index, when known.
    pub selected_variant: Option<u32>,
}

impl<'a> ItemArtSource<'a> {
    /// An item whose art is resolved from its text.
    #[must_use]
    pub const fn text(raw: &'a str) -> Self {
        Self {
            raw,
            base_name: None,
            base_id: None,
            selected_variant: None,
        }
    }
}

impl<'a> From<&'a GameItem> for ItemArtSource<'a> {
    fn from(item: &'a GameItem) -> Self {
        Self {
            base_name: Some(&item.base_type),
            ..Self::text(&item.text)
        }
    }
}

impl<'a> From<&'a BuildItemView> for ItemArtSource<'a> {
    fn from(item: &'a BuildItemView) -> Self {
        Self {
            raw: &item.raw,
            base_name: Some(&item.craft_state.base_name),
            base_id: item.base_id.as_deref(),
            selected_variant: item.controls.selected_variant,
        }
    }
}

/// Information about an item used to look up its 2D art in [`ItemArtManifest`].
#[derive(Debug, Clone, Copy, Default)]
pub struct ItemArtQuery<'a> {
    /// Whether the item is a unique (including relic and foil uniques).
    pub is_unique: bool,
    /// Item title / unique name (for example `Grand Spectrum` or `Bramblejack`).
    pub name: Option<&'a str>,
    /// Base item name (for example `Ruby`, `Crimson Jewel`, or `Shrine Sceptre`).
    pub base_name: Option<&'a str>,
    /// Upstream base item metadata path (for example `Metadata/Items/Rings/Ring1`).
    pub base_id: Option<&'a str>,
    /// Selected variant label, if any (for example `Fire`, `Cold`, or `Lightning`).
    pub variant: Option<&'a str>,
    /// Raw item text, used as a fallback hint for multi-art uniques without a variant header.
    pub raw: Option<&'a str>,
}

/// Resolves the relative item art path (under `assets/<game>/`) for `query` in `manifest`.
///
/// Uniques look up by name first (stripping a `Foulborn ` prefix when needed, then ignoring quote
/// style, Latin diacritics, and ASCII case, then a short alias list); when a unique has
/// several arts in stash order, the art whose distinct filename tokens match the item's base,
/// selected variant, or text wins, falling back to the first art. Uniques absent from
/// `manifest.uniques` fall back to base item art by `base_id`.
#[must_use]
pub fn resolve_item_art<'a>(
    manifest: &'a ItemArtManifest,
    query: &ItemArtQuery<'_>,
) -> Option<&'a str> {
    if query.is_unique
        && let Some(name) = query.name.map(str::trim).filter(|name| !name.is_empty())
        && let Some(arts) = unique_arts(manifest, name)
        && let Some(picked) = pick_unique_art(arts, query)
    {
        return Some(picked);
    }
    query
        .base_id
        .and_then(|id| manifest.bases.get(id))
        .map(String::as_str)
}

fn unique_arts<'a>(manifest: &'a ItemArtManifest, name: &str) -> Option<&'a [String]> {
    let names = [Some(name), name.strip_prefix("Foulborn ")];
    let exact = || {
        names
            .iter()
            .flatten()
            .find_map(|name| manifest.uniques.get(*name))
    };
    // Manifest keys use the game's spelling (`Emperor’s Vigilance`, `Mjölner`, `Bound By Destiny`),
    // and PoB names use ASCII (`Emperor's Vigilance`, `Mjolner`, `Bound by Destiny`).
    let folded = || {
        names.iter().flatten().find_map(|name| {
            manifest
                .uniques
                .iter()
                .find(|(key, _)| is_same_name(key, name))
                .map(|(_, arts)| arts)
        })
    };
    let aliased = || {
        names.iter().flatten().find_map(|name| {
            UNIQUE_ART_ALIASES
                .iter()
                .find(|(pob, _)| pob == name)
                .and_then(|(_, key)| manifest.uniques.get(*key))
        })
    };
    exact()
        .or_else(folded)
        .or_else(aliased)
        .filter(|arts| !arts.is_empty())
        .map(Vec::as_slice)
}

/// Unique names (as `PoB` spells them) whose art the game files store under another name
/// (typos or renames in the game data).
const UNIQUE_ART_ALIASES: &[(&str, &str)] = &[
    ("The Goddess Unleashed", "The GoddessUnleashed"),
    ("The Broken Elegy", "Broken Elegy"),
    ("Byrnabas", "Brynabas"),
    ("Splinter of Lorrata", "Splinter of Loratta"),
    ("The Road Warrior", "The Immortan"),
];

/// Whether two spellings of the name of an item are the same name. The game data has the names in
/// ASCII, and the game writes some with accents.
pub(crate) fn is_same_name(one: &str, other: &str) -> bool {
    fold_name(one).eq(fold_name(other))
}

/// Folds typographic quotes to `'`, Latin letters with diacritics to ASCII, and ASCII case.
fn fold_name(name: &str) -> impl Iterator<Item = char> + '_ {
    name.chars().map(|ch| match ch {
        '\u{2018}' | '\u{2019}' => '\'',
        '\u{c0}'..='\u{c5}' | '\u{e0}'..='\u{e5}' => 'a',
        '\u{c7}' | '\u{e7}' => 'c',
        '\u{c8}'..='\u{cb}' | '\u{e8}'..='\u{eb}' => 'e',
        '\u{cc}'..='\u{cf}' | '\u{ec}'..='\u{ef}' => 'i',
        '\u{d1}' | '\u{f1}' => 'n',
        '\u{d2}'..='\u{d6}' | '\u{f2}'..='\u{f6}' => 'o',
        '\u{d9}'..='\u{dc}' | '\u{f9}'..='\u{fc}' => 'u',
        '\u{dd}' | '\u{fd}' | '\u{ff}' => 'y',
        _ => ch.to_ascii_lowercase(),
    })
}

fn pick_unique_art<'a>(arts: &'a [String], query: &ItemArtQuery<'_>) -> Option<&'a str> {
    if arts.len() <= 1 {
        return arts.first().map(String::as_str);
    }
    let stems: Vec<Vec<String>> = arts.iter().map(|path| stem_tokens(path)).collect();
    let distinct: Vec<Vec<&str>> = stems
        .iter()
        .map(|tokens| {
            tokens
                .iter()
                .map(String::as_str)
                .filter(|token| {
                    token.len() >= 2
                        && token.bytes().all(|byte| byte.is_ascii_alphabetic())
                        && !stems.iter().all(|other| other.iter().any(|t| t == token))
                })
                .collect()
        })
        .collect();

    for source in [query.base_name, query.variant, query.raw] {
        let Some(text) = source.filter(|text| !text.is_empty()) else {
            continue;
        };
        let words = text_words(text);
        let best = distinct
            .iter()
            .enumerate()
            .filter_map(|(index, tokens)| {
                let score = tokens
                    .iter()
                    .filter(|token| words.iter().any(|word| word == *token))
                    .count();
                (score > 0).then_some((score, index))
            })
            .max_by(|(score_a, idx_a), (score_b, idx_b)| {
                score_a.cmp(score_b).then_with(|| idx_b.cmp(idx_a))
            });
        if let Some((_, index)) = best {
            return Some(arts[index].as_str());
        }
    }
    arts.first().map(String::as_str)
}

/// Splits the filename stem of `path` on non-alphanumeric delimiters and CamelCase boundaries.
fn stem_tokens(path: &str) -> Vec<String> {
    let stem = Path::new(path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(path);
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut prev_lower = false;
    for ch in stem.chars() {
        if !ch.is_ascii_alphanumeric() {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
            prev_lower = false;
            continue;
        }
        if ch.is_ascii_uppercase() && prev_lower && !current.is_empty() {
            tokens.push(std::mem::take(&mut current));
        }
        prev_lower = ch.is_ascii_lowercase();
        current.push(ch.to_ascii_lowercase());
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn text_words(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

/// Header and variant fields read from raw item text for art lookup.
struct ParsedArtHeader<'a> {
    is_unique: bool,
    name: Option<&'a str>,
    base_name: Option<&'a str>,
    saved_base_id: Option<&'a str>,
    variant: Option<&'a str>,
}

#[derive(Default)]
struct ArtHeaderAcc<'a> {
    is_unique: bool,
    one_line_rarity: bool,
    header_lines: Vec<&'a str>,
    in_header: bool,
    variants: Vec<&'a str>,
    selected_variant: Option<usize>,
    saved_base_id: Option<&'a str>,
    variant_base_ids: Vec<(usize, &'a str)>,
}

impl<'a> ArtHeaderAcc<'a> {
    fn feed_line(&mut self, line: &'a str) {
        if line == "--------" {
            if !self.header_lines.is_empty() {
                self.in_header = false;
            }
            return;
        }
        if self.feed_header_meta(line) || self.feed_variant_meta(line) {
            return;
        }
        if self.in_header && self.header_lines.len() < 2 && !line.contains(':') {
            self.header_lines.push(line);
        } else {
            self.in_header = false;
        }
    }

    fn feed_header_meta(&mut self, line: &'a str) -> bool {
        if let Some(rarity) = line.strip_prefix("Rarity:") {
            let value = rarity.trim().to_ascii_uppercase();
            self.is_unique = matches!(value.as_str(), "UNIQUE" | "RELIC");
            self.one_line_rarity = matches!(value.as_str(), "NORMAL" | "MAGIC");
            return true;
        }
        line.starts_with("Item Class:")
    }

    fn feed_variant_meta(&mut self, line: &'a str) -> bool {
        if let Some(value) = line.strip_prefix("Variant:") {
            let trimmed = value.trim();
            let label = trimmed
                .strip_prefix('{')
                .and_then(|rest| rest.split_once('}'))
                .map_or(trimmed, |(_, name)| name.trim());
            self.variants.push(label);
            self.in_header = false;
            return true;
        }
        if let Some(value) = line.strip_prefix("Selected Variant:") {
            self.selected_variant = value.trim().parse::<usize>().ok().filter(|&n| n > 0);
            self.in_header = false;
            return true;
        }
        if let Some(id) = line.strip_prefix("BaseTypeId:") {
            self.saved_base_id = Some(id.trim());
            self.in_header = false;
            return true;
        }
        if let Some((variant_list, id)) = parse_variant_base_id(line) {
            for variant in variant_list {
                self.variant_base_ids.push((variant, id));
            }
            self.in_header = false;
            return true;
        }
        false
    }

    fn finish(self, selected_variant: Option<u32>) -> ParsedArtHeader<'a> {
        let active = selected_variant
            .and_then(|index| usize::try_from(index).ok())
            .or(self.selected_variant)
            .unwrap_or(self.variants.len());
        let variant = active
            .checked_sub(1)
            .and_then(|idx| self.variants.get(idx).copied());
        let saved_base_id = self.saved_base_id.or_else(|| {
            (active > 0)
                .then(|| {
                    self.variant_base_ids
                        .iter()
                        .find(|(idx, _)| *idx == active)
                        .map(|(_, id)| *id)
                })
                .flatten()
        });
        let name = self.header_lines.first().copied();
        let base_name = if self.one_line_rarity {
            name
        } else {
            self.header_lines.get(1).copied().or(name)
        };
        ParsedArtHeader {
            is_unique: self.is_unique,
            name,
            base_name,
            saved_base_id,
            variant,
        }
    }
}

fn parse_art_header(raw: &str, selected_variant: Option<u32>) -> ParsedArtHeader<'_> {
    let mut acc = ArtHeaderAcc {
        in_header: true,
        ..ArtHeaderAcc::default()
    };
    for line in raw.lines().map(str::trim).filter(|line| !line.is_empty()) {
        acc.feed_line(line);
    }
    acc.finish(selected_variant)
}

fn parse_variant_base_id(line: &str) -> Option<(Vec<usize>, &str)> {
    let rest = line.strip_prefix("{variant:")?;
    let (nums, tail) = rest.split_once('}')?;
    let id = tail.trim().strip_prefix("BaseTypeId:")?.trim();
    let indices: Vec<usize> = nums
        .split(',')
        .filter_map(|num| num.trim().parse::<usize>().ok())
        .collect();
    (!indices.is_empty() && !id.is_empty()).then_some((indices, id))
}

fn strip_paren_suffix(name: &str) -> &str {
    match name.find(" (") {
        Some(start) if name.ends_with(')') => &name[..start],
        _ => name,
    }
}

/// The art of an item, with the inventory size of its base when the base is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemArt {
    /// Relative path of the art under `assets/<game>/`.
    pub path: String,
    /// Inventory size of the base item.
    pub cells: Option<ItemCells>,
    /// Art paths of the socketed runes, by rune name.
    pub runes: BTreeMap<String, String>,
    /// Art path of the catalyst.
    pub catalyst: Option<String>,
}

/// The art paths of the `Rune:` lines of `raw`, by rune name.
fn rune_arts(
    manifest: &ItemArtManifest,
    data: Option<&GameDataBundle>,
    raw: &str,
) -> BTreeMap<String, String> {
    let Some(data) = data else {
        return BTreeMap::new();
    };
    raw.lines()
        .filter_map(|line| line.trim().strip_prefix("Rune:"))
        .filter_map(|name| {
            let rune = data.runes.iter().find(|rune| rune.name == name.trim())?;
            let path = manifest.bases.get(&rune.base_id)?;
            Some((rune.name.clone(), path.clone()))
        })
        .collect()
}

/// The art path of the catalyst that `raw` names, or whose quality line it has, for an item of
/// `item_type`.
fn catalyst_art(
    manifest: &ItemArtManifest,
    data: Option<&GameDataBundle>,
    raw: &str,
    item_type: Option<&str>,
) -> Option<String> {
    let data = data?;
    // The last line wins, as in the calculation and the card text.
    let catalyst = raw.lines().rev().find_map(|line| {
        let (label, value) = line.trim().split_once(':')?;
        if label == "Catalyst" {
            data.catalyst_by_name(value)
        } else {
            data.catalysts
                .iter()
                .find(|catalyst| catalyst.quality_line == label)
        }
    })?;
    manifest.bases.get(catalyst.base_id_for(item_type)).cloned()
}

/// Resolves the item art for raw item text using `manifest` and optional `data`.
#[must_use]
pub fn resolve_item_art_from_raw(
    manifest: &ItemArtManifest,
    data: Option<&GameDataBundle>,
    source: ItemArtSource<'_>,
) -> Option<ItemArt> {
    let parsed = parse_art_header(source.raw, source.selected_variant);
    let base_name = source
        .base_name
        .filter(|name| !name.is_empty())
        .or(parsed.base_name)
        .map(strip_paren_suffix);
    let base = data.and_then(|data| {
        base_name
            .and_then(|name| data.base_by_name(name))
            .or_else(|| {
                parsed
                    .name
                    .and_then(|name| data.longest_base_name_in(name))
                    .and_then(|name| data.base_by_name(name))
            })
    });
    let base_id = source
        .base_id
        .filter(|id| !id.is_empty())
        .or(parsed.saved_base_id)
        .or_else(|| base?.base_id.as_deref());
    let path = resolve_item_art(
        manifest,
        &ItemArtQuery {
            is_unique: parsed.is_unique,
            name: parsed.name,
            base_name,
            base_id,
            variant: parsed.variant,
            raw: Some(source.raw),
        },
    )?;
    Some(ItemArt {
        path: path.to_owned(),
        cells: base_id.and_then(|id| manifest.cells.get(id)).copied(),
        runes: rune_arts(manifest, data, source.raw),
        catalyst: catalyst_art(
            manifest,
            data,
            source.raw,
            base.map(|base| base.item_type.as_str()),
        ),
    })
}

impl BuildSession {
    /// Resolves the item art (under `assets/<game>/`) of an item of `game`.
    ///
    /// Returns `None` silently when the game has no item art manifest (for example `PoE` 1 before
    /// art export) or when the item has no art in the manifest.
    #[must_use]
    pub fn resolve_item_art(&self, game: Game, source: ItemArtSource<'_>) -> Option<ItemArt> {
        let manifest = self.assets.item_art_manifest(game).ok().flatten()?;
        let data = self
            .game_data
            .games()
            .iter()
            .find(|loaded| loaded.game == game)
            .map(|loaded| &loaded.data);
        resolve_item_art_from_raw(&manifest, data, source)
    }
}

/// The short trade IDs of the currencies of most prices, with their names.
const PRICE_CURRENCIES: [(&str, &str); 14] = [
    ("alch", "Orb of Alchemy"),
    ("alt", "Orb of Alteration"),
    ("annul", "Orb of Annulment"),
    ("aug", "Orb of Augmentation"),
    ("chance", "Orb of Chance"),
    ("chaos", "Chaos Orb"),
    ("divine", "Divine Orb"),
    ("exalted", "Exalted Orb"),
    ("fusing", "Orb of Fusing"),
    ("gcp", "Gemcutter's Prism"),
    ("mirror", "Mirror of Kalandra"),
    ("regal", "Regal Orb"),
    ("transmute", "Orb of Transmutation"),
    ("vaal", "Vaal Orb"),
];

impl Sessions {
    /// The path of the art of an item that the game copied (under `assets/<game>/`). It needs no
    /// open build. `None` when the item has no art.
    #[must_use]
    pub fn game_item_art(&self, game: Game, item: &GameItem) -> Option<String> {
        if let Some(path) = self.currency_name_art(game, &item.base_type) {
            return Some(path);
        }
        let manifest = self.assets().item_art_manifest(game).ok().flatten()?;
        if item.is_beast() {
            return manifest.bases.get(BEAST_ID).cloned();
        }
        let games = self.game_data().games();
        let data = games.iter().find(|loaded| loaded.game == game);
        let data = data.map(|loaded| &loaded.data);
        if item.rarity == GameItemRarity::Gem {
            let gem = data?.gem_by_name(&item.base_type)?;
            return manifest.bases.get(&gem.game_id).cloned();
        }
        let art = resolve_item_art_from_raw(&manifest, data, item.into())?;
        Some(art.path)
    }

    /// The path of the art of the currency with the short trade ID `id` (under `assets/<game>/`).
    /// `None` for a currency that few prices use.
    #[must_use]
    pub fn currency_art(&self, game: Game, id: &str) -> Option<String> {
        let (_, name) = PRICE_CURRENCIES.iter().find(|(known, _)| *known == id)?;
        self.currency_name_art(game, name)
    }

    /// The path of the art of the currency with `name` (under `assets/<game>/`).
    pub(crate) fn currency_name_art(&self, game: Game, name: &str) -> Option<String> {
        let data_dir = self.assets().data_dir(game);
        let trade = self.game_data().trade(game, data_dir.as_deref()).ok()?;
        let manifest = self.assets().item_art_manifest(game).ok().flatten()?;
        let mut names = trade.currency_names.iter();
        let (id, _) = names.find(|(_, known)| *known == name)?;
        manifest.bases.get(id).cloned()
    }
}
