//! Line-by-line item parser.

use std::ops::Range;

use pob_core::item::variant::parse_group_selection;

use crate::mod_parser::parse_shared;

use super::line::parse_mod_line;
use super::spec::{parse_spec, spec_damage_pairs, spec_number};
use super::stage::StageTracker;
use super::{Affix, CATALYSTS, Catalyst, Item, ItemState, LineFlag, ModLine, Rarity, Requirements};

/// Line between item sections in the in-game copy format.
const SEPARATOR: &str = "--------";

/// Spec name of the implicit line count. Written in two parts because the `typos` fixer rewrites
/// the whole word.
const IMPLICIT_COUNT_SPEC: &str = concat!("Implicit", "s");

/// Name suffixes of the five alternate variant specs.
const ALT_VARIANT_SUFFIXES: [&str; 5] = ["", " Two", " Three", " Four", " Five"];

/// Default affix roll position when a `Prefix:` or `Suffix:` line has none.
const DEFAULT_AFFIX_RANGE: f64 = 0.5;

/// Spec names that carry no data the parser keeps.
const IGNORED_SPECS: &[&str] = &[
    "Limited to",
    "Radius",
    "Source",
    "Note",
    "Upgrade",
    "Unreleased",
    "Implicit",
    "Chaos Damage",
    "Fire Damage",
    "Cold Damage",
    "Lightning Damage",
    "Critical Hit Range",
    "Weapon Range",
    "Reload Time",
];

/// Parses `PoE` 2 item text, in the in-game copy format or the `PoB` export format.
#[must_use]
pub fn parse_item(raw: &str) -> Item {
    parse_item_seeded(raw, Item::default())
}

/// Parses item text into `seed`, which holds selections from outside the text.
pub(super) fn parse_item_seeded(raw: &str, seed: Item) -> Item {
    parse_with_sources(raw, seed, None)
}

pub(super) fn parse_with_sources(
    raw: &str,
    seed: Item,
    sources: Option<&mut Vec<ModSource>>,
) -> Item {
    let (line_numbers, lines): (Vec<usize>, Vec<&str>) = raw
        .lines()
        .map(str::trim)
        .enumerate()
        .filter(|(_, line)| !line.is_empty())
        .unzip();
    let mut parser = Parser {
        sections: lines.contains(&SEPARATOR),
        lines: &lines,
        line_numbers: &line_numbers,
        pos: 0,
        item: seed,
        stage: StageTracker::new(),
        item_level_seen: false,
        implicit_count: None,
        skipped_runes: 0,
        sources,
    };
    parser.parse_header();
    parser.parse_body();
    parser.finish()
}

/// Parser state.
struct Parser<'a, 's> {
    lines: &'a [&'a str],
    /// Index in the item text of each entry of `lines`.
    line_numbers: &'a [usize],
    pos: usize,
    item: Item,
    stage: StageTracker,
    /// The text uses `--------` separators (in-game copy format).
    sections: bool,
    item_level_seen: bool,
    /// Count from the implicit count spec.
    implicit_count: Option<usize>,
    skipped_runes: usize,
    sources: Option<&'s mut Vec<ModSource>>,
}

impl<'a> Parser<'a, '_> {
    fn peek(&self) -> Option<&'a str> {
        self.lines.get(self.pos).copied()
    }

    fn skip_separator(&mut self) {
        if self.peek() == Some(SEPARATOR) {
            self.pos += 1;
        }
    }

    fn parse_header(&mut self) {
        if let Some(class) = self.peek().and_then(|l| l.strip_prefix("Item Class:")) {
            self.item.item_class = Some(class.trim().to_owned());
            self.pos += 1;
        }
        if let Some(name) = self.peek().and_then(|l| l.strip_prefix("Rarity:")) {
            if let Some(rarity) = Rarity::from_name(name.trim()) {
                self.item.rarity = rarity;
            }
            self.pos += 1;
        }
        self.skip_separator();
        let Some(name) = self.peek().map(str::to_owned) else {
            return;
        };
        self.pos += 1;
        let unidentified = self.lines.contains(&"Unidentified");
        self.item.base_name = match self.item.rarity {
            Rarity::Normal => Some(name.clone()),
            Rarity::Magic => None,
            _ if unidentified => Some(name.clone()),
            _ => self.take_base_line(),
        };
        self.item.name = name;
        if self.item.rarity == Rarity::Unique
            && self.lines.iter().any(|l| l.contains("Foil Unique"))
        {
            self.item.rarity = Rarity::Relic;
        }
    }

    /// Takes the base type line of a rare or unique item, if the next line is one.
    fn take_base_line(&mut self) -> Option<String> {
        let line = self.peek()?;
        if line == SEPARATOR || line.starts_with('{') || parse_spec(line).is_some() {
            return None;
        }
        self.pos += 1;
        Some(line.to_owned())
    }

    fn parse_body(&mut self) {
        while let Some(line) = self.peek().map(str::to_owned) {
            self.pos += 1;
            self.handle_line(&line);
        }
    }

    fn handle_line(&mut self, line: &str) {
        if self.handle_marker(line) || line.starts_with("{ ") {
            return;
        }
        if line.starts_with('(') && line.chars().nth(1).is_some_and(char::is_alphabetic) {
            self.skip_reminder_text(line);
            return;
        }
        self.stage.on_content_line(line, self.item_level_seen);
        if line == "Prefixes:" {
            self.stage.on_explicit_marker();
        }
        if let Some((name, value)) = parse_spec(line) {
            if self.apply_spec(name, value) {
                return;
            }
            // Upstream treats any other `Name: value` line as an explicit modifier.
            self.stage.on_explicit_marker();
        }
        self.add_mod_line(line);
    }

    /// Skips a reminder text block `(...)` that can span lines.
    fn skip_reminder_text(&mut self, first: &str) {
        let mut last = first;
        while !last.ends_with(')') {
            let Some(next) = self.peek() else { return };
            last = next;
            self.pos += 1;
        }
    }

    fn handle_marker(&mut self, line: &str) -> bool {
        match line {
            "Sanctified" => self.item.states.insert(ItemState::Sanctified),
            "Mirrored" => self.item.states.insert(ItemState::Mirrored),
            "Corrupted" => self.item.states.insert(ItemState::Corrupted),
            "Twice Corrupted" => {
                self.item.states.insert(ItemState::Corrupted);
                self.item.states.insert(ItemState::DoubleCorrupted)
            }
            "Desecrated Prefix" | "Desecrated Suffix" => {
                self.item.states.insert(ItemState::Desecrated)
            }
            SEPARATOR => {
                self.stage.on_separator();
                true
            }
            "Requirements:" | "Unidentified" => true,
            _ => return false,
        };
        true
    }

    fn apply_spec(&mut self, name: &str, value: &str) -> bool {
        self.apply_basic_spec(name, value)
            || self.apply_stat_spec(name, value)
            || self.apply_variant_spec(name, value)
            || self.apply_catalyst_spec(name, value)
            || IGNORED_SPECS.contains(&name)
    }

    fn apply_basic_spec(&mut self, name: &str, value: &str) -> bool {
        let item = &mut self.item;
        match name {
            "Item Level" => {
                item.item_level = spec_number(value).map(to_u32);
                self.item_level_seen = true;
            }
            "Quality" => item.quality = spec_number(value),
            "Sockets" => {
                // Each line adds sockets (`Item.lua:817`).
                item.sockets += u32::try_from(value.matches('S').count()).unwrap_or(0);
                item.jewel_sockets += u32::try_from(value.matches('J').count()).unwrap_or(0);
            }
            "Rune" => item.runes.push(value.to_owned()),
            "Spirit" => item.spirit = spec_number(value),
            "Charm Slots" => item.charm_slots = spec_number(value).map(to_u32),
            "LevelReq" | "Requires Level" => item.requirements.level = to_u32_or_zero(value),
            // Imported levels are not trusted, so they never replace a real requirement.
            "Level" if item.requirements.level == 0 => {
                item.requirements.level = to_u32_or_zero(value);
            }
            "Level" => {}
            "Requires" | "Requires Str" | "Requires Dex" | "Requires Int" => {
                parse_requirements(
                    &format!("{} {value}", name.trim_start_matches("Requires")),
                    &mut item.requirements,
                );
            }
            "Requires Class" | "Class" => item.class_restriction = Some(value.to_owned()),
            "League" => item.league = Some(value.to_owned()),
            "Unique ID" => item.unique_id = Some(value.to_owned()),
            "Crafted" => {
                item.states.insert(ItemState::Crafted);
            }
            IMPLICIT_COUNT_SPEC => {
                self.stage.on_implicit_count();
                self.implicit_count = Some(spec_number(value).map_or(0, to_usize));
            }
            "Prefix" => item.prefixes.push(parse_affix(value)),
            "Suffix" => item.suffixes.push(parse_affix(value)),
            _ => return false,
        }
        true
    }

    fn apply_catalyst_spec(&mut self, name: &str, value: &str) -> bool {
        let position = |matches: &dyn Fn(&Catalyst) -> bool| CATALYSTS.iter().position(matches);
        let item = &mut self.item;
        if let Some(descriptor) = name.strip_prefix("Quality (") {
            let descriptor = descriptor.strip_suffix(" Modifiers)");
            item.catalyst = position(&|c| Some(c.descriptor) == descriptor).or(item.catalyst);
            item.catalyst_quality = spec_number(value);
            return true;
        }
        match name {
            "Catalyst" => {
                item.catalyst = position(&|c| c.name == value).or(item.catalyst);
            }
            "CatalystQuality" => item.catalyst_quality = spec_number(value),
            _ => return false,
        }
        true
    }

    fn apply_stat_spec(&mut self, name: &str, value: &str) -> bool {
        let item = &mut self.item;
        match name {
            "Armour" => item.defences.armour = spec_number(value),
            "Evasion Rating" | "Evasion" => item.defences.evasion = spec_number(value),
            "Energy Shield" => item.defences.energy_shield = spec_number(value),
            "Ward" | "Runic Ward" => item.defences.ward = spec_number(value),
            "Block Chance" | "Block chance" | "Chance to Block" => {
                item.block_chance = spec_number(value);
            }
            "Physical Damage" => item.weapon.physical = spec_damage_pairs(value).first().copied(),
            "Elemental Damage" => item.weapon.elemental = spec_damage_pairs(value),
            "Critical Hit Chance" => item.weapon.crit_chance = spec_number(value),
            "Attacks per Second" => item.weapon.attacks_per_second = spec_number(value),
            _ => return false,
        }
        true
    }

    fn apply_variant_spec(&mut self, name: &str, value: &str) -> bool {
        let item = &mut self.item;
        match name {
            "Variant" => {
                // Old items write `{id}name`. Keep the name.
                let name = value.rsplit_once('}').map_or(value, |(_, name)| name);
                item.variants.push(name.to_owned());
            }
            "Version" => item.versions.push(value.to_owned()),
            "Base Variant" => {
                item.base_variants.push(value.to_owned());
                item.selected_base.get_or_insert(1);
            }
            "Base Type Id" => match value.split_once('=') {
                Some((variant, id)) => {
                    if let Some(variant) = spec_to_id(variant) {
                        item.variant_base_ids.insert(variant, id.to_owned());
                    }
                }
                None => item.base_id = Some(value.to_owned()),
            },
            "Selected Variant" => item.selected_variant = spec_number(value).map(to_u32),
            "Selected Version" => item.variant_selection.selected_version = spec_to_id(value),
            "Selected Base Variant" => item.selected_base = spec_to_id(value),
            "Selected Variant Group" => {
                if let Some((group, variant)) = parse_group_selection(value) {
                    item.variant_selection
                        .group_selections
                        .insert(group, variant);
                }
            }
            _ => return Self::apply_alt_variant_spec(item, name, value),
        }
        true
    }

    /// `Has Alt Variant` and `Selected Alt Variant`, with the `Two` to `Five` forms.
    fn apply_alt_variant_spec(item: &mut Item, name: &str, value: &str) -> bool {
        let alt_index = |prefix: &str| {
            let suffix = name.strip_prefix(prefix)?;
            ALT_VARIANT_SUFFIXES
                .iter()
                .position(|s| *s == suffix)
                .or_else(|| {
                    suffix
                        .trim()
                        .parse::<usize>()
                        .ok()
                        .filter(|n| (2..=5).contains(n))
                        .map(|n| n - 1)
                })
        };
        if let Some(i) = alt_index("Has Alt Variant") {
            item.has_alt_variant[i] = true;
        } else if let Some(i) = alt_index("Alt Variant") {
            item.has_alt_variant[i] = true;
            if let Some(id) = spec_number(value).map(to_u32) {
                item.selected_variant_alt[i] = Some(id);
            }
        } else if let Some(i) = alt_index("Selected Alt Variant") {
            if let Some(id) = spec_number(value).map(to_u32) {
                item.selected_variant_alt[i] = Some(id);
            }
        } else {
            return false;
        }
        true
    }

    /// Returns `true` when an unflagged line can be a modifier line.
    fn can_be_mod_line(&self) -> bool {
        !self.sections || self.item_level_seen || self.implicit_count.is_some()
    }

    fn add_mod_line(&mut self, raw: &str) {
        let mut line = parse_mod_line(raw);
        if line.line.is_empty() || (line.flags.is_empty() && !self.can_be_mod_line()) {
            return;
        }
        let start = self.pos - 1;
        line.source = self.line_numbers.get(start).copied();
        self.join_wrapped(&mut line);
        if !self.stage_keeps(&line) {
            return;
        }
        for (flag, state) in [
            (LineFlag::Desecrated, ItemState::Desecrated),
            (LineFlag::Fractured, ItemState::Fractured),
            (LineFlag::Mutated, ItemState::Mutated),
        ] {
            if line.has(flag) {
                self.item.states.insert(state);
            }
        }
        let section = self.section_for(&line);
        if let Some(sources) = self.sources.as_mut() {
            sources.push(ModSource {
                lines: start..self.pos,
                section,
            });
        }
        let is_bonded = line.line.starts_with("Bonded:") && !line.has(LineFlag::Disabled);
        if line.has(LineFlag::Rune) && is_bonded {
            self.skipped_runes += 1;
            self.item.bonded_lines.push(line);
            return;
        }
        let item = &mut self.item;
        match section {
            ModSection::Enchant => &mut item.enchant_lines,
            ModSection::Implicit => &mut item.implicit_lines,
            ModSection::Explicit => &mut item.explicit_lines,
            ModSection::Rune => &mut item.rune_lines,
        }
        .push(line);
    }

    /// Joins a line that does not parse alone with the next line when the pair parses fully
    /// (`Item.lua:1258-1270`). Only the single next line is tried. The joined line keeps the line
    /// break, as upstream does.
    fn join_wrapped(&mut self, line: &mut ModLine) {
        if parse_shared(&line.text()).is_complete() {
            return;
        }
        let Some(next) = self.peek().filter(|next| *next != SEPARATOR) else {
            return;
        };
        let next = parse_mod_line(next);
        let mut joined = line.clone();
        joined.line = format!("{} {}", line.line, next.line);
        if parse_shared(&joined.text()).is_complete() {
            joined.line = format!("{}\n{}", line.line, next.line);
            *line = joined;
            self.pos += 1;
        }
    }

    /// Picks the list for a line. The implicit count includes enchant and rune lines.
    fn section_for(&self, line: &ModLine) -> ModSection {
        let item = &self.item;
        let placed = item.rune_lines.len()
            + self.skipped_runes
            + item.enchant_lines.len()
            + item.implicit_lines.len();
        if line.has(LineFlag::Rune) {
            ModSection::Rune
        } else if line.has(LineFlag::Enchant) {
            ModSection::Enchant
        } else if line.has(LineFlag::Implicit) || self.implicit_count.is_some_and(|n| placed < n) {
            ModSection::Implicit
        } else {
            ModSection::Explicit
        }
    }

    /// Updates the section stage and returns `false` for flavour or usage text after the last
    /// section. Only in-game text has sections.
    fn stage_keeps(&mut self, line: &ModLine) -> bool {
        if [LineFlag::Implicit, LineFlag::Enchant, LineFlag::Rune]
            .into_iter()
            .any(|flag| line.has(flag))
        {
            self.stage.on_implicit_line();
        }
        if !parse_shared(&line.text()).mods.is_empty() {
            self.stage.on_parsed_line();
            return true;
        }
        !self.sections || self.stage.keeps_unparsed()
    }

    fn finish(mut self) -> Item {
        if self.item.selected_variant.is_none() && !self.item.variants.is_empty() {
            self.item.selected_variant = u32::try_from(self.item.variants.len()).ok();
        }
        self.item.resolve_variant_selection();
        self.item
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ModSection {
    Enchant,
    Implicit,
    Explicit,
    Rune,
}

pub(super) struct ModSource {
    pub(super) lines: Range<usize>,
    pub(super) section: ModSection,
}

/// Truncates a spec number to `u32`. Negative and huge values become 0 or `u32::MAX`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "saturating cast of a parsed spec value"
)]
fn to_u32(value: f64) -> u32 {
    value as u32
}

fn to_usize(value: f64) -> usize {
    to_u32(value) as usize
}

fn spec_to_id(value: &str) -> Option<u32> {
    spec_number(value).map(to_u32)
}

fn to_u32_or_zero(value: &str) -> u32 {
    spec_number(value).map_or(0, to_u32)
}

/// Parses a `Prefix:` or `Suffix:` value such as `{range:0.5}IncreasedLife3`.
fn parse_affix(value: &str) -> Affix {
    let (fractured, value) = value
        .strip_prefix("{fractured}")
        .map_or((false, value), |rest| (true, rest));
    let (range, mod_id) = value
        .strip_prefix("{range:")
        .and_then(|rest| rest.split_once('}'))
        .map_or((None, value), |(range, id)| {
            (range.split(',').next().and_then(|r| r.parse().ok()), id)
        });
    Affix {
        mod_id: mod_id.to_owned(),
        range: range.or((mod_id != "None").then_some(DEFAULT_AFFIX_RANGE)),
        fractured,
    }
}

/// Parses requirement text such as `Level 52, 65 (augmented) Str, Dex 20`.
fn parse_requirements(text: &str, req: &mut Requirements) {
    for part in text.split(',') {
        let words: Vec<&str> = part
            .split_whitespace()
            .filter(|w| !w.starts_with('('))
            .collect();
        let number = words
            .iter()
            .find_map(|w| w.parse::<f64>().ok())
            .map_or(0, to_u32);
        for word in &words {
            match *word {
                "Level" => req.level = number,
                "Str" => req.strength = number,
                "Dex" => req.dexterity = number,
                "Int" => req.intelligence = number,
                _ => {}
            }
        }
    }
}
