//! Values of modifier lines: rolls, catalysts, and modifier magnitudes.

use pob_core::item::mod_magnitude::Magnitude;
use pob_core::mod_db::ModType;
use pob_core::mod_scalability::{ModScalability, Roll};

use crate::mod_parser::ModParser;

use super::range::{apply_corrupted_range, has_range};
use super::spec::to_u32;
use super::{Item, ItemState, LineFlag, ModLine};

/// A catalyst, which scales the modifiers that have one of its tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Catalyst {
    /// Name in item text, for example `Flesh`.
    pub name: &'static str,
    /// Word of the in-game `Quality (<descriptor> Modifiers)` line.
    pub descriptor: &'static str,
    /// Modifier tags that the catalyst scales.
    pub tags: &'static [&'static str],
}

const fn catalyst(
    name: &'static str,
    descriptor: &'static str,
    tags: &'static [&'static str],
) -> Catalyst {
    Catalyst {
        name,
        descriptor,
        tags,
    }
}

/// The catalysts, in upstream order.
pub const CATALYSTS: [Catalyst; 13] = [
    catalyst("Flesh", "Life", &["life"]),
    catalyst("Neural", "Mana", &["mana"]),
    catalyst(
        "Carapace",
        "Defence",
        &["defences", "armour", "evasion", "energy_shield"],
    ),
    catalyst("Uul-Netol's", "Physical", &["physical"]),
    catalyst("Xoph's", "Fire", &["fire"]),
    catalyst("Tul's", "Cold", &["cold"]),
    catalyst("Esh's", "Lightning", &["lightning"]),
    catalyst("Chayula's", "Chaos", &["chaos"]),
    catalyst("Reaver", "Attack", &["attack"]),
    catalyst("Sibilant", "Caster", &["caster"]),
    catalyst("Skittering", "Speed", &["speed"]),
    catalyst("Adaptive", "Attribute", &["attribute"]),
    catalyst("Necrotic", "Minion", &["minion"]),
];

/// Catalyst quality of an item that does not give it.
const DEFAULT_CATALYST_QUALITY: f64 = 20.0;

fn has_tag(line: &ModLine, name: &str) -> bool {
    line.tags.iter().any(|tag| tag == name)
        || match name {
            "desecrated" => line.has(LineFlag::Desecrated),
            "prefix" => line.has(LineFlag::Prefix),
            "suffix" => line.has(LineFlag::Suffix),
            _ => false,
        }
}

/// True for lines of skills that an item grants. Their values are levels, not magnitudes.
fn grants_skill(line: &ModLine) -> bool {
    let text = line.line.to_lowercase();
    text.starts_with("grants skill:") || text.starts_with("trigger level ")
}

fn value_text(line: &ModLine, scalar: f64, table: &ModScalability) -> String {
    let roll = line.effective_range();
    let corrupted = line.corrupted_range.unwrap_or(1.0);
    table
        .apply_range(&line.line, Roll::One(roll), scalar, corrupted)
        .unwrap_or_else(|| apply_corrupted_range(&line.line, roll, scalar, corrupted))
}

impl Item {
    /// Resolves the rolls of the modifier lines, with the catalyst and the magnitude lines of the
    /// item. The text of each line has the resolved values after this.
    pub fn resolve_values(&mut self, table: &ModScalability, parser: &ModParser) {
        let catalyst_tags = self.catalyst.map_or(&[][..], |id| CATALYSTS[id].tags);
        let quality = self.catalyst_quality.unwrap_or(DEFAULT_CATALYST_QUALITY);
        let catalyst_scalar = |line: &ModLine| {
            let scaled = !line.has(LineFlag::Unscalable)
                && catalyst_tags.iter().any(|tag| has_tag(line, tag));
            if scaled { 1.0 + quality / 100.0 } else { 1.0 }
        };
        let lines = || {
            [
                ("enchant", &self.enchant_lines),
                ("implicit", &self.implicit_lines),
                ("explicit", &self.explicit_lines),
            ]
            .into_iter()
            .flat_map(|(kind, lines)| lines.iter().map(move |line| (kind, line)))
        };
        // Lines that are copied from the game have the magnitude in their values.
        let rolled = self.is(ItemState::Crafted) || lines().any(|(_, line)| has_range(&line.line));
        let magnitudes: Vec<Magnitude> = if rolled {
            lines()
                .filter(|(_, line)| !line.has(LineFlag::Disabled))
                .filter_map(|(_, line)| {
                    Magnitude::parse(&value_text(line, catalyst_scalar(line), table))
                })
                .collect()
        } else {
            Vec::new()
        };
        let texts: Vec<String> = lines()
            .map(|(kind, line)| {
                let scalable = !line.has(LineFlag::Unscalable)
                    && !grants_skill(line)
                    && self.is_line_active(line);
                let scalar = magnitudes
                    .iter()
                    .filter(|m| scalable && m.applies(kind, |tag| has_tag(line, tag)))
                    .fold(catalyst_scalar(line), |scalar, m| m.scale(scalar));
                value_text(line, scalar, table)
            })
            .collect();
        let targets = self
            .enchant_lines
            .iter_mut()
            .chain(&mut self.implicit_lines)
            .chain(&mut self.explicit_lines);
        for (line, text) in targets.zip(texts) {
            line.value_text = Some(text);
        }
        self.infer_socket_count(parser);
    }

    /// Infers augment sockets from active `SocketCount` modifiers when the item has no explicit
    /// `Sockets:` line (`Item.lua:3168-3172`).
    pub(super) fn infer_socket_count(&mut self, parser: &ModParser) {
        if self.sockets > 0 && self.inferred_sockets.is_none() {
            return;
        }
        let total: f64 = self
            .active_lines()
            .into_iter()
            .filter(|line| !line.has(LineFlag::Disabled))
            .flat_map(|line| parser.parse_shared(&line.text()).mods.clone())
            .filter(|m| m.name == "SocketCount" && m.mod_type == ModType::Base)
            .filter_map(|m| m.value.as_number())
            .sum();
        let count = to_u32(total.max(0.0)).min(6);
        if count > 0 {
            self.inferred_sockets = Some(count);
            self.sockets = count;
        } else {
            self.inferred_sockets = None;
            self.sockets = 0;
        }
    }
}
