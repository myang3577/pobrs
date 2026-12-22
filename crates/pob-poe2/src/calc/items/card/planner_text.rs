//! The text that the in-game build planner shows for an item
//! (`BuildExportPoE2.ItemAdditionalText`).

use pob_core::build_xml::RawItem;
use pob_core::item::card::is_zero_line;
use pob_data_gen::game_data::GameDataBundle;

use super::super::find_base;
use super::super::runes::RuneScaling;
use crate::item::{Item, LineFlag, ModLine, Rarity};
use crate::mod_parser::ModParser;

/// Upstream `colorCodes` of the item text, as `RRGGBB` (`Data/Global.lua`).
mod color {
    pub(super) const NORMAL: &str = "C8C8C8";
    pub(super) const MAGIC: &str = "8888FF";
    pub(super) const RARE: &str = "FFFF77";
    pub(super) const UNIQUE: &str = "AF6025";
    pub(super) const RELIC: &str = "60C060";
    pub(super) const CRAFTED: &str = "B8DAF1";
    pub(super) const ENCHANTED: &str = "B8DAF1";
    pub(super) const CUSTOM: &str = "5CF0BB";
    pub(super) const DISABLED: &str = "7F7F7F";
    pub(super) const FRACTURED: &str = "A29160";
    pub(super) const MUTATED: &str = "AE2E3B";
}

/// The build planner markup of a color (`colorCodeToMarkupColour`).
fn markup(color: &str) -> String {
    let channel = |at: usize| u8::from_str_radix(color.get(at..at + 2).unwrap_or("00"), 16);
    let [red, green, blue] = [0, 2, 4].map(|at| channel(at).unwrap_or_default());
    format!("<rgb({red}, {green}, {blue})>")
}

const fn rarity_color(rarity: Rarity) -> &'static str {
    match rarity {
        Rarity::Normal => color::NORMAL,
        Rarity::Magic => color::MAGIC,
        Rarity::Rare => color::RARE,
        Rarity::Unique => color::UNIQUE,
        Rarity::Relic => color::RELIC,
    }
}

/// The color of a line that the user did not turn off (`itemLib.formatModLine`).
fn line_color(line: &ModLine, is_enchant: bool) -> &'static str {
    if line.has(LineFlag::Fractured) {
        color::FRACTURED
    } else if line.has(LineFlag::Crafted) {
        color::CRAFTED
    } else if is_enchant {
        color::ENCHANTED
    } else if line.has(LineFlag::Mutated) {
        color::MUTATED
    } else if line.has(LineFlag::Custom) && !line.has(LineFlag::Desecrated) {
        color::CUSTOM
    } else {
        color::MAGIC
    }
}

/// Upstream `item.name`: `Title, Base` for an item with a title, else its name line.
fn item_name(item: &Item) -> String {
    match &item.base_name {
        Some(base) if matches!(item.rarity, Rarity::Rare | Rarity::Unique | Rarity::Relic) => {
            let base = base
                .split_once(" (")
                .map_or(base.as_str(), |(base, _)| base);
            format!("{}, {base}", item.name)
        }
        _ => item.name.clone(),
    }
}

/// Removes the `^xRRGGBB` color codes of a text.
fn strip_color_codes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("^x") {
        let code = rest.get(at + 2..at + 8);
        out.push_str(&rest[..at]);
        if code.is_some_and(|code| code.len() == 6 && code.chars().all(|c| c.is_ascii_hexdigit())) {
            rest = &rest[at + 8..];
        } else {
            out.push_str("^x");
            rest = &rest[at + 2..];
        }
    }
    out.push_str(rest);
    out
}

/// Whether upstream gives the line a modifier list, and so the default roll (`Item.lua:1367`). The
/// parser of upstream gives none when it finds no form of modifier in the line.
fn has_mod_list(line: &ModLine, parser: &ModParser) -> bool {
    let text = line.text();
    let result = parser.parse_mod(&text);
    let unread = result.unparsed_remainder.as_deref().unwrap_or_default();
    let lower = text.to_lowercase();
    !result.mods.is_empty() || !unread.split_whitespace().eq(lower.split_whitespace())
}

/// The build planner text of an item: its name in the color of its rarity, then its enchant,
/// rune, implicit, and explicit lines, each in its color. The text has no braces of its own, as
/// the markup uses them.
#[must_use]
pub fn build_planner_item_text(raw: &RawItem, data: &GameDataBundle, parser: &ModParser) -> String {
    let mut item = Item::from_raw_item(raw, Some(data), parser);
    item.sort_explicit_mods(&raw.text, data);
    item.resolve_values(&data.mod_scalability, parser);
    let scaling = RuneScaling::new(&item, find_base(data, &item).map(|base| (base, data)));
    let header = format!(
        "{}{{<b>{{{}}}}}\n",
        markup(rarity_color(item.rarity)),
        item_name(&item).replace(", ", "\n")
    );
    let active = |lines: &[ModLine]| -> Vec<usize> {
        (0..lines.len())
            .filter(|&index| item.is_line_active(&lines[index]))
            .collect()
    };
    let enchants = active(&item.enchant_lines).into_iter();
    let implicits = active(&item.implicit_lines).into_iter();
    let explicits = active(&item.explicit_lines).into_iter();
    let lines = enchants
        .map(|index| (&item.enchant_lines[index], true))
        .chain(
            scaling
                .rune_lines(&item)
                .into_iter()
                .map(|line| (line, true)),
        )
        .chain(implicits.map(|index| (&item.implicit_lines[index], false)))
        .chain(explicits.map(|index| (&item.explicit_lines[index], false)));
    let mut parts = vec![header];
    for (line, is_enchant) in lines {
        let text = scaling.display_text(line, has_mod_list(line, parser));
        if line.line.is_empty() || is_zero_line(&text) {
            continue;
        }
        let color = if line.has(LineFlag::Disabled) {
            color::DISABLED
        } else {
            line_color(line, is_enchant || line.has(LineFlag::Enchant))
        };
        let text = strip_color_codes(&text).replace(['{', '}'], "");
        parts.push(format!("{}{{{text}}}", markup(color)));
    }
    parts.join("\n")
}
