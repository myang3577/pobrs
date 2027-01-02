//! The trade stats of the mods of an item.

use std::collections::HashSet;

use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;

use super::super::matching::{StatIndex, StatMatch, pattern, stat_types};
use super::PriceItemKind;
use super::filter::{FilterTarget, PriceFilter};
use super::lower_is_better::lower_is_better;
use crate::views::items::clipboard::game_item::{
    GameItem, GameItemModKind, GameItemModLine, GameItemRarity, GameItemState,
};

/// The number of passives that a cluster jewel adds. The buyer chooses this number: neither a
/// higher one nor a lower one is better.
const CLUSTER_SIZE: &str = "adds # passive skills";

/// The start of the mods of a Mageblood of `PoE` 2. The belt has four, and can have the same one
/// more than once. Each duplicate makes all of them stronger, so it does not matter which one it
/// is.
const LEGACY: &str = "legacy of ";

/// The lines of a mod that the owner of a `PoE` 1 item can still choose.
const VEILED: [&str; 2] = ["Veiled Prefix", "Veiled Suffix"];
/// The lines of a mod that the owner of a `PoE` 2 item can still reveal.
const DESECRATED: [&str; 2] = ["Desecrated Prefix", "Desecrated Suffix"];

/// The number of explicit mods of a rare item with room for one more.
const ROOM_FOR_ONE: usize = 5;

/// The pseudo stats for the room for a prefix or a suffix.
const EMPTY_PREFIX: &str = "pseudo.pseudo_number_of_empty_prefix_mods";
const EMPTY_SUFFIX: &str = "pseudo.pseudo_number_of_empty_suffix_mods";
/// The pseudo stats for a mod of the crafting bench, which a player can remove.
const CRAFTED_PREFIX: &str = "pseudo.pseudo_number_of_crafted_prefix_mods";
const CRAFTED_SUFFIX: &str = "pseudo.pseudo_number_of_crafted_suffix_mods";

/// Whether `line` is a mod that the owner of the item can still choose.
fn is_veiled_line(line: &str) -> bool {
    VEILED.contains(&line) || DESECRATED.contains(&line)
}

/// Whether the owner of `item` can still choose one of its mods.
pub(super) fn has_veiled(item: &GameItem) -> bool {
    let mut lines = item.mods.iter().flat_map(|found| &found.lines);
    lines.any(|line| is_veiled_line(&line.text))
}

/// The number of unrevealed mods of a `PoE` 2 item.
pub(super) fn unrevealed_mods(item: &GameItem) -> u32 {
    let lines = item.mods.iter().flat_map(|found| &found.lines);
    let count = lines
        .filter(|line| DESECRATED.contains(&line.text.as_str()))
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// Whether a player can still craft `item`.
pub(super) fn can_craft(item: &GameItem) -> bool {
    let final_states = [
        GameItemState::Corrupted,
        GameItemState::Mirrored,
        GameItemState::Sanctified,
        GameItemState::Unmodifiable,
    ];
    !final_states.iter().any(|state| item.facts.has(*state))
}

/// The filter for a rare item with room for one more mod. A mod of the crafting bench of `PoE` 1
/// leaves the room, because a player can remove it. Only the advanced format tells the prefixes.
pub(super) fn room_for_mod(game: Game, item: &GameItem) -> Option<PriceFilter> {
    if item.rarity != GameItemRarity::Rare || !can_craft(item) {
        return None;
    }
    let has_bench = game == Game::Poe1;
    let count = |kind: &str| {
        let headers = item.text.lines().filter_map(|line| {
            let title = line.strip_prefix("{ ")?.split('"').next()?;
            let is_removable = has_bench && title.contains("Crafted");
            (title.contains(kind) && !is_removable).then_some(())
        });
        headers.count()
    };
    let (prefixes, suffixes) = (count("Prefix Modifier"), count("Suffix Modifier"));
    if prefixes + suffixes != ROOM_FOR_ONE {
        return None;
    }
    let (text, empty, crafted) = if prefixes < suffixes {
        ("Room for a prefix", EMPTY_PREFIX, CRAFTED_PREFIX)
    } else {
        ("Room for a suffix", EMPTY_SUFFIX, CRAFTED_SUFFIX)
    };
    let crafted = has_bench.then_some(crafted);
    let target = FilterTarget::Stats {
        ids: std::iter::once(empty)
            .chain(crafted)
            .map(str::to_owned)
            .collect(),
        invert: false,
    };
    Some(PriceFilter {
        min: Some(1.0),
        ..PriceFilter::fixed(text, false, target)
    })
}

/// A mod of the item with its trade stat, or the sum of its mods of one stat.
#[derive(Debug)]
pub(super) struct FoundMod {
    pub(super) kind: GameItemModKind,
    text: String,
    pub(super) stat: StatMatch,
    /// The best tier of the mods.
    pub(super) tier: Option<u32>,
    /// How many times the item has the mod. Only a [`LEGACY`] can have more than one.
    count: u32,
    /// Whether the value differs between items with the mod.
    pub(super) rolls: bool,
    /// The lowest and the highest value of the mod on a unique item, when the item text tells them.
    /// Another item can have the mod in a lower tier.
    range: Option<(f64, f64)>,
}

/// The mods of an item.
#[derive(Debug, Default)]
pub(super) struct ItemMods {
    pub(super) known: Vec<FoundMod>,
    /// The lines without a trade stat.
    pub(super) unknown: Vec<String>,
}

/// The types of the trade stats of a mod of `item`, the best one first. `search` is the kind of the
/// price check.
fn types_of(
    game: Game,
    search: PriceItemKind,
    item: &GameItem,
    kind: GameItemModKind,
) -> &'static [&'static str] {
    // A crafting base with the same mod that can change is not worth the same.
    if search == PriceItemKind::Base && kind == GameItemModKind::Fractured {
        return &["fractured", "explicit"];
    }
    // The explicit mods of a relic of the Trial of the Sekhemas or the Sanctum have a type of
    // their own.
    if item.class.ends_with("Relics") && kind.is_explicit() {
        return &["sanctum"];
    }
    stat_types(game, kind)
}

impl ItemMods {
    /// The mods of `item` for a price check of the kind `search`. A mod can have more than one
    /// line, and so can a trade stat: the longest run of lines that a stat has wins.
    pub(super) fn find(
        game: Game,
        search: PriceItemKind,
        item: &GameItem,
        index: &StatIndex,
        data: Option<&GameDataBundle>,
    ) -> Self {
        let has_ranges = item
            .mods
            .iter()
            .flat_map(|found| &found.lines)
            .any(|line| line.rolls);
        let rolls = if has_ranges {
            HashSet::new()
        } else {
            rolls_of_unique(item, data)
        };
        let mut mods = Self::default();
        for found in &item.mods {
            let types = types_of(game, search, item, found.kind);
            let mut lines = found.lines.as_slice();
            while let Some(first) = lines.first() {
                let run = (1..=lines.len()).rev().find_map(|count| {
                    let text = join(&lines[..count]);
                    let stat = index.find(types, &text)?;
                    Some((count, text, stat))
                });
                let Some((count, text, stat)) = run else {
                    if !is_veiled_line(&first.text) {
                        mods.unknown.push(first.text.clone());
                    }
                    lines = &lines[1..];
                    continue;
                };
                let can_roll = lines[..count]
                    .iter()
                    .any(|line| line.rolls || rolls.contains(&pattern(&line.text).0));
                let range = (item.rarity == GameItemRarity::Unique)
                    .then(|| range_of(&lines[..count], &stat, |text| index.find(types, text)))
                    .flatten();
                mods.add(FoundMod {
                    kind: found.kind,
                    text,
                    stat,
                    tier: found.tier,
                    count: 1,
                    rolls: can_roll,
                    range,
                });
                lines = &lines[count..];
            }
        }
        mods
    }

    /// The filter for the duplicates of the [`LEGACY`] mods. `None` without a duplicate.
    pub(super) fn duplicate_legacies(&self) -> Option<PriceFilter> {
        let legacies = || {
            let known = self.known.iter();
            known.filter(|found| found.stat.pattern.starts_with(LEGACY))
        };
        let duplicates = legacies().map(|found| found.count - 1).sum();
        let target = FilterTarget::Duplicates {
            ids: legacies()
                .flat_map(|found| found.stat.ids.clone())
                .collect(),
            slots: legacies().map(|found| found.count).sum(),
        };
        (duplicates > 0).then(|| PriceFilter::count("Duplicate Legacies", true, duplicates, target))
    }

    /// Removes the mods with one of `patterns`, also those without a trade stat.
    pub(super) fn remove(&mut self, patterns: &[&str]) {
        self.known
            .retain(|found| !patterns.contains(&found.stat.pattern.as_str()));
        self.unknown
            .retain(|line| !patterns.contains(&pattern(line).0.as_str()));
    }

    /// Adds a mod. The trade site adds up the mods of one stat.
    fn add(&mut self, new: FoundMod) {
        if new.stat.pattern.starts_with(LEGACY) {
            let mut known = self.known.iter_mut();
            if let Some(same) = known.find(|known| known.stat.ids == new.stat.ids) {
                same.count += 1;
                return;
            }
        }
        let same = self.known.iter_mut().find(|known| {
            known.stat.ids == new.stat.ids
                && known.stat.option.is_none()
                && known.stat.value.is_some()
        });
        let Some(same) = same else {
            self.known.push(new);
            return;
        };
        let value = new.stat.value.unwrap_or(0.0);
        let same_value = same.stat.value.unwrap_or(0.0);
        let sign = if same.stat.invert == new.stat.invert {
            1.0
        } else {
            -1.0
        };
        if same.range.is_some() || new.range.is_some() {
            let (low, high) = same.range.unwrap_or((same_value, same_value));
            let (new_low, new_high) = new.range.unwrap_or((value, value));
            let ends = (sign * new_low, sign * new_high);
            same.range = Some((low + ends.0.min(ends.1), high + ends.0.max(ends.1)));
        }
        same.stat.value = Some(same_value + sign * value);
        same.tier = same.tier.into_iter().chain(new.tier).min();
        same.rolls |= new.rolls;
        same.text = format!("{} + {}", same.text, new.text);
    }
}

impl FoundMod {
    /// The filter for the mod.
    pub(super) fn into_filter(self, on: bool) -> PriceFilter {
        let is_lower_better = lower_is_better(&self.stat);
        let StatMatch {
            mut ids,
            pattern,
            value,
            invert,
            option,
        } = self.stat;
        if let Some(value) = option {
            let id = ids.swap_remove(0);
            return PriceFilter::fixed(self.text, on, FilterTarget::StatValue { id, value });
        }
        let target = FilterTarget::Stats { ids, invert };
        match value {
            Some(value) if pattern == CLUSTER_SIZE => {
                PriceFilter::exactly(self.text, on, value, target)
            }
            Some(value) => {
                let filter = PriceFilter::as_good_as(self.text, on, value, is_lower_better, target);
                match self.range {
                    Some(range) => filter.with_rolls(range),
                    None => filter,
                }
            }
            None => PriceFilter::fixed(self.text, on, target),
        }
    }
}

fn join(lines: &[GameItemModLine]) -> String {
    let lines: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    lines.join(" ")
}

/// The lowest and the highest value of `stat`, the trade stat of `lines`. `None` when the text has
/// no range of numbers.
fn range_of(
    lines: &[GameItemModLine],
    stat: &StatMatch,
    find: impl Fn(&str) -> Option<StatMatch>,
) -> Option<(f64, f64)> {
    if lines.iter().all(|line| line.ends.is_none()) {
        return None;
    }
    let value_at = |end: usize| {
        let texts = lines.iter().map(|line| {
            let ends = line.ends.as_ref();
            ends.map_or(line.text.as_str(), |ends| ends[end].as_str())
        });
        let found = find(&texts.collect::<Vec<_>>().join(" "))?;
        let is_same = found.ids == stat.ids && found.invert == stat.invert;
        found.value.filter(|_| is_same)
    };
    let (first, last) = (value_at(0)?, value_at(1)?);
    Some((first.min(last), first.max(last)))
}

/// The patterns of the lines of a unique item that have a range in the game data. The simple
/// format of the game has no ranges.
fn rolls_of_unique(item: &GameItem, data: Option<&GameDataBundle>) -> HashSet<String> {
    let title = item.title.as_deref().unwrap_or_default();
    let name = title.strip_prefix("Foulborn ").unwrap_or(title);
    let uniques = data.map_or(&[][..], |data| data.uniques.as_slice());
    uniques
        .iter()
        .filter(|unique| unique.name == name)
        .flat_map(|unique| unique.raw.lines())
        .filter_map(range_pattern)
        .collect()
}

/// The pattern of a line of the game data such as `{tags:life}+(50-60) to maximum Life`. `None`
/// without a range.
fn range_pattern(line: &str) -> Option<String> {
    let (_, mut rest) = line.rsplit_once('}').unwrap_or(("", line));
    let mut text = String::new();
    let mut has_range = false;
    while let Some((before, after)) = rest.split_once('(') {
        let range = after
            .split_once(')')
            .filter(|(range, _)| range.contains('-') && !range.contains(char::is_alphabetic));
        text.push_str(before);
        if let Some((_, after)) = range {
            has_range = true;
            text.push('1');
            rest = after;
        } else {
            text.push('(');
            rest = after;
        }
    }
    has_range.then(|| pattern(&(text + rest)).0)
}
