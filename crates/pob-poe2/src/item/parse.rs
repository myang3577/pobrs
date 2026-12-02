//! Line-by-line item parser.

use super::line::parse_mod_line;
use super::spec::{parse_spec, spec_damage_pairs, spec_number};
use super::{Affix, Item, ItemState, LineFlag, ModLine, Rarity, Requirements};

/// Line between item sections in the in-game copy format.
const SEPARATOR: &str = "--------";

/// Spec name of the implicit line count. Written in two parts because the `typos` fixer rewrites
/// the whole word.
const IMPLICIT_COUNT_SPEC: &str = concat!("Implicit", "s");

/// Default affix roll position when a `Prefix:` or `Suffix:` line has none.
const DEFAULT_AFFIX_RANGE: f64 = 0.5;

/// Spec names that carry no data the parser keeps.
const IGNORED_SPECS: &[&str] = &[
    "Version",
    "Base Variant",
    "Selected Version",
    "Selected Base Variant",
    "Selected Variant Group",
    "Limited to",
    "Radius",
    "Source",
    "Note",
    "Upgrade",
    "Unreleased",
    "Implicit",
    "Has Alt Variant",
    "Selected Alt Variant",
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
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let mut parser = Parser {
        sections: lines.contains(&SEPARATOR),
        lines: &lines,
        pos: 0,
        item: Item::default(),
        item_level_seen: false,
        implicit_count: None,
        skipped_runes: 0,
    };
    parser.parse_header();
    parser.parse_body();
    parser.finish()
}

/// Parser state.
struct Parser<'a> {
    lines: &'a [&'a str],
    pos: usize,
    item: Item,
    /// The text uses `--------` separators (in-game copy format).
    sections: bool,
    item_level_seen: bool,
    /// Count from the implicit count spec.
    implicit_count: Option<usize>,
    skipped_runes: usize,
}

impl<'a> Parser<'a> {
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
        self.item.base_name = match self.item.rarity {
            Rarity::Normal => Some(name.clone()),
            Rarity::Magic => None,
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
        if let Some((name, value)) = parse_spec(line)
            && self.apply_spec(name, value)
        {
            return;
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
            SEPARATOR | "Requirements:" => true,
            _ => return false,
        };
        true
    }

    fn apply_spec(&mut self, name: &str, value: &str) -> bool {
        self.apply_basic_spec(name, value)
            || self.apply_stat_spec(name, value)
            || self.apply_variant_spec(name, value)
            || name.starts_with("Quality (")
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
            "Sockets" => item.sockets = u32::try_from(value.matches('S').count()).unwrap_or(0),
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
                self.implicit_count = Some(spec_number(value).map_or(0, to_usize));
            }
            "Prefix" => item.prefixes.push(parse_affix(value)),
            "Suffix" => item.suffixes.push(parse_affix(value)),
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
        match name {
            "Variant" => {
                // Old items write `{id}name`. Keep the name.
                let name = value.rsplit_once('}').map_or(value, |(_, name)| name);
                self.item.variants.push(name.to_owned());
            }
            "Selected Variant" => self.item.selected_variant = spec_number(value).map(to_u32),
            _ => return false,
        }
        true
    }

    /// Returns `true` when an unflagged line can be a modifier line.
    fn can_be_mod_line(&self) -> bool {
        !self.sections || self.item_level_seen || self.implicit_count.is_some()
    }

    fn add_mod_line(&mut self, raw: &str) {
        let line = parse_mod_line(raw);
        if line.line.is_empty() || (line.flags.is_empty() && !self.can_be_mod_line()) {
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
        let is_bonded = line.line.starts_with("Bonded:") && !line.has(LineFlag::Disabled);
        if line.has(LineFlag::Rune) && is_bonded {
            self.skipped_runes += 1;
            return;
        }
        self.list_for(&line).push(line);
    }

    /// Picks the list for a line. The implicit count includes enchant and rune lines.
    fn list_for(&mut self, line: &ModLine) -> &mut Vec<ModLine> {
        let item = &self.item;
        let placed = item.rune_lines.len()
            + self.skipped_runes
            + item.enchant_lines.len()
            + item.implicit_lines.len();
        let item = &mut self.item;
        if line.has(LineFlag::Rune) {
            &mut item.rune_lines
        } else if line.has(LineFlag::Enchant) {
            &mut item.enchant_lines
        } else if line.has(LineFlag::Implicit) || self.implicit_count.is_some_and(|n| placed < n) {
            &mut item.implicit_lines
        } else {
            &mut item.explicit_lines
        }
    }

    fn finish(mut self) -> Item {
        if self.item.selected_variant.is_none() && !self.item.variants.is_empty() {
            self.item.selected_variant = u32::try_from(self.item.variants.len()).ok();
        }
        self.item
    }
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
