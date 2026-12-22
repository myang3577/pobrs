//! Items from the inventory slots of a build planner file. The format has the name of a unique and
//! free text. Sites write the base and the modifiers of a rare item in the text, one on each line.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::build_xml::{ItemSet, RawItem, SlotAssignment, Unmodeled};
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};
use pob_poe2::calc::reads_item_line;
use pob_poe2::mod_parser::ModParser;
use serde_json::Value;

use super::wire;
use crate::build_state::base_items::new_item_lines;
use crate::build_state::items::new_raw_item;
use crate::export::{planner_slot_name, set_slot_note};

/// The item types whose items with modifiers are magic, not rare.
const MAGIC_TYPES: [&str; 3] = ["Charm", "Flask", "Prospero's Coin"];

/// An item that a slot describes.
struct FoundItem {
    text: String,
    /// Whether the item has all that the text of the slot tells.
    is_complete: bool,
}

/// The content of one inventory slot of a file.
struct SlotEntry {
    name: &'static str,
    /// Name of the unique, or empty.
    unique: String,
    /// The text without markup, or empty.
    text: String,
}

impl SlotEntry {
    /// `None` when `PoB` does not have the slot.
    fn read(entry: &Value) -> Option<Self> {
        let slot_x = entry["slot_x"].as_u64().unwrap_or(0);
        let text = entry["additional_text"].as_str().unwrap_or_default();
        Some(Self {
            name: planner_slot_name(entry["inventory_id"].as_str()?, slot_x)?,
            unique: entry["unique_name"]
                .as_str()
                .unwrap_or("")
                .trim()
                .to_owned(),
            text: wire::strip_markup(text).trim().to_owned(),
        })
    }

    fn item(&self, data: &GameDataBundle, parser: &ModParser) -> Option<FoundItem> {
        if self.unique.is_empty() {
            return item_of_text(data, parser, &self.text);
        }
        unique_item(data, &self.unique).map(|text| FoundItem {
            text,
            is_complete: self.text.is_empty(),
        })
    }

    fn note(&self) -> String {
        [self.unique.as_str(), &self.text]
            .into_iter()
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// What the import of the slots leaves out.
#[derive(Default)]
struct Report {
    unknown_slots: usize,
    /// Slots whose item does not have all modifiers.
    partial: Vec<&'static str>,
}

impl Report {
    fn into_warnings(self, set: &ItemSet) -> Vec<String> {
        let missing: Vec<_> = (set.slots.iter())
            .filter(|slot| slot.item_id == 0)
            .map(|slot| slot.name.as_str())
            .collect();
        let mut warnings = Vec::new();
        if self.unknown_slots != 0 {
            warnings.push(format!(
                "{} unknown item slot(s) were skipped.",
                self.unknown_slots
            ));
        }
        if !missing.is_empty() {
            warnings.push(format!(
                "No item was added for {}. See the slot notes.",
                missing.join(", ")
            ));
        }
        if !self.partial.is_empty() {
            warnings.push(format!(
                "Some modifiers of {} weren't recognized. See the slot notes.",
                self.partial.join(", ")
            ));
        }
        warnings
    }
}

/// Adds the items of `file` to `items` and equips them in `set`. A slot keeps its text as a note
/// when the item does not have all of it. Returns the warnings of the import.
pub(super) fn read(
    data: &GameDataBundle,
    parser: &ModParser,
    file: &Value,
    set: &mut ItemSet,
    items: &mut Vec<RawItem>,
) -> Vec<String> {
    let mut report = Report::default();
    let mut notes: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for entry in wire::final_entries(&file["inventory_slots"]) {
        let Some(entry) = SlotEntry::read(entry) else {
            report.unknown_slots += 1;
            continue;
        };
        let note = entry.note();
        if note.is_empty() {
            continue;
        }
        let index = slot_index(set, entry.name);
        let slot = &mut set.slots[index];
        // A second entry of a slot is an alternative to its first item.
        let item = (slot.item_id == 0)
            .then(|| entry.item(data, parser))
            .flatten();
        if !item.as_ref().is_some_and(|item| item.is_complete) {
            notes.entry(index).or_default().push(note);
        }
        if let Some(item) = item {
            slot.item_id = item_id(items, &item.text);
            slot.active = true;
            if !item.is_complete && entry.unique.is_empty() {
                report.partial.push(entry.name);
            }
        }
    }
    for (index, notes) in notes {
        set_slot_note(&mut set.slots[index], Some(notes.join("\n\n")));
    }
    report.into_warnings(set)
}

fn slot_index(set: &mut ItemSet, name: &str) -> usize {
    if let Some(index) = set.slots.iter().position(|slot| slot.name == name) {
        return index;
    }
    set.slots.push(SlotAssignment {
        name: name.to_owned(),
        item_id: 0,
        active: false,
        unmodeled: Unmodeled::default(),
    });
    set.slots.len() - 1
}

/// The ID of the item with `text`. Loadouts share the items that they have in common.
fn item_id(items: &mut Vec<RawItem>, text: &str) -> u32 {
    if let Some(item) = items.iter().find(|item| item.text == text) {
        return item.id;
    }
    let id = items.last().map_or(1, |item| item.id + 1);
    items.push(new_raw_item(id, text));
    id
}

fn unique_item(data: &GameDataBundle, name: &str) -> Option<String> {
    data.uniques
        .iter()
        .find(|unique| unique.name.eq_ignore_ascii_case(name))
        .map(|unique| unique.raw.trim().to_owned())
}

/// The item of a text with a base name on its first line, or with an item name and then a base
/// name, as the item text that `PoB` generates.
fn item_of_text(data: &GameDataBundle, parser: &ModParser, text: &str) -> Option<FoundItem> {
    let lines: Vec<&str> = text
        .lines()
        .map(entry_text)
        .filter(|line| !line.is_empty())
        .collect();
    let (&first, rest) = lines.split_first()?;
    if let Some(base) = data.base_by_name(first) {
        return Some(crafted_item(data, parser, base, None, rest));
    }
    if let Some(unique) = unique_item(data, first) {
        return Some(FoundItem {
            text: unique,
            is_complete: rest.is_empty(),
        });
    }
    let (&second, rest) = rest.split_first()?;
    let base = data.base_by_name(second)?;
    Some(crafted_item(data, parser, base, Some(first), rest))
}

/// A line without its list number or bullet.
fn entry_text(line: &str) -> &str {
    let line = line.trim();
    let number = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let after_number = (number.len() < line.len())
        .then(|| number.strip_prefix(['.', ')'])?.strip_prefix(' '))
        .flatten();
    let after_bullet = || line.strip_prefix(['-', '*', '•'])?.strip_prefix(' ');
    after_number
        .or_else(after_bullet)
        .map_or(line, str::trim_start)
}

/// `line` with each number or range of numbers as `#`.
fn number_form(line: &str) -> String {
    let mut form = String::new();
    for c in line.chars() {
        match c {
            '(' | ')' => {}
            '0'..='9' | '.' | '-' if form.ends_with('#') => {}
            '0'..='9' => form.push('#'),
            c => form.push(c),
        }
    }
    form
}

/// Moves the implicit modifiers of `base` from `lines` to the end of `item`, which has them with
/// the range of each value.
fn use_listed_implicits(base: &BaseItemDef, item: &mut [String], lines: &mut Vec<&str>) {
    let implicits: Vec<_> = base.implicit.iter().flat_map(|text| text.lines()).collect();
    for (implicit, item_line) in implicits.iter().rev().zip(item.iter_mut().rev()) {
        let form = number_form(implicit);
        if let Some(index) = lines.iter().position(|line| number_form(line) == form) {
            *item_line = item_line.replace(implicit, lines.remove(index));
        }
    }
}

fn crafted_item(
    data: &GameDataBundle,
    parser: &ModParser,
    base: &BaseItemDef,
    name: Option<&str>,
    lines: &[&str],
) -> FoundItem {
    let mut text = if MAGIC_TYPES.contains(&base.item_type.as_str()) {
        vec!["Rarity: MAGIC".to_owned()]
    } else {
        vec![
            "Rarity: RARE".to_owned(),
            name.unwrap_or("New Item").to_owned(),
        ]
    };
    text.push(base.name.clone());
    if data.bases_by_name(&base.name).count() > 1 {
        text.extend(
            base.base_id
                .as_ref()
                .map(|id| format!("Base Type Id: {id}")),
        );
    }
    text.extend(new_item_lines(Game::Poe2, base));
    let mut lines = lines.to_vec();
    // Only the text that `PoB` generates has the item name and the implicit modifiers.
    if name.is_some() {
        use_listed_implicits(base, &mut text, &mut lines);
    }
    let mut is_complete = true;
    for line in lines {
        let is_read = reads_item_line(line, data, parser);
        is_complete &= is_read;
        // A line with a rolled number is a modifier that the calculation does not read. Other
        // text is advice, for example `+# to maximum Life` or `Life > Resistances`.
        if is_read || (line.contains(|c: char| c.is_ascii_digit()) && !line.contains('#')) {
            text.push(line.to_owned());
        }
    }
    FoundItem {
        text: text.join("\n"),
        is_complete,
    }
}

#[cfg(test)]
mod tests {
    use super::{entry_text, number_form, use_listed_implicits};
    use crate::export::planner_test_data;

    #[test]
    fn a_listed_implicit_replaces_the_range_of_the_base() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut base = planner_test_data()?.data.bases[0].clone();
        base.implicit = Some("+(10-15) to Strength\n(5-8)% increased Armour".to_owned());
        let mut item = [
            "Implicits: 2",
            "{tags:attribute}+(10-15) to Strength",
            "(5-8)% increased Armour",
        ]
        .map(str::to_owned);
        let mut lines = vec!["+15 to Strength", "+33 to Strength", "+9 to maximum Life"];
        use_listed_implicits(&base, &mut item, &mut lines);
        assert_eq!(
            item,
            [
                "Implicits: 2",
                "{tags:attribute}+15 to Strength",
                "(5-8)% increased Armour",
            ]
        );
        assert_eq!(lines, ["+33 to Strength", "+9 to maximum Life"]);
        Ok(())
    }

    #[test]
    fn a_line_loses_only_its_list_number_or_bullet() {
        let cases = [
            ("1. +120 to maximum Life", "+120 to maximum Life"),
            (" 12) +5% to Fire Resistance ", "+5% to Fire Resistance"),
            (
                "- 35% increased Movement Speed",
                "35% increased Movement Speed",
            ),
            (
                "23.1 Life Regeneration per second",
                "23.1 Life Regeneration per second",
            ),
            ("80% increased Armour", "80% increased Armour"),
            ("-5% to Fire Resistance", "-5% to Fire Resistance"),
        ];
        for (line, expected) in cases {
            assert_eq!(entry_text(line), expected);
        }
    }

    #[test]
    fn a_rolled_line_has_the_form_of_its_range() {
        assert_eq!(
            number_form("+(5-7) to all Attributes"),
            number_form("+6 to all Attributes")
        );
        assert_eq!(
            number_form("(10-20.5)% increased Armour"),
            number_form("12.5% increased Armour")
        );
        assert_ne!(
            number_form("+6 to Strength"),
            number_form("+6 to Dexterity")
        );
    }
}
