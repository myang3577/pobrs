//! Values of modifier lines: rolls, catalysts, and modifier magnitudes.

use pob_core::item::mod_magnitude::Magnitude;
use pob_core::mod_db::ModType;
use pob_core::mod_scalability::{ModScalability, Roll};
use pob_data_gen::game_data::GameDataBundle;

use crate::mod_parser::ModParser;

use super::range::{apply_corrupted_range, has_range};
use super::spec::to_u32;
use super::{Item, ItemState, LineFlag, ModLine};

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
    /// The value multiplier of the catalyst of the item for `line` (`getCatalystScalar`). It is
    /// above one when `line` has a tag that the catalyst in `data` scales.
    #[must_use]
    pub fn catalyst_scalar(&self, line: &ModLine, data: &GameDataBundle) -> f64 {
        let tags = self
            .catalyst
            .as_deref()
            .and_then(|id| data.catalyst(id))
            .map_or(&[][..], |catalyst| catalyst.tags.as_slice());
        if !line.has(LineFlag::Unscalable) && tags.iter().any(|tag| has_tag(line, tag)) {
            1.0 + self.catalyst_quality.unwrap_or(DEFAULT_CATALYST_QUALITY) / 100.0
        } else {
            1.0
        }
    }

    /// Resolves the rolls of the modifier lines, with the catalyst and the magnitude lines of the
    /// item. The text of each line has the resolved values after this.
    pub fn resolve_values(&mut self, data: &GameDataBundle, parser: &ModParser) {
        let table = &data.mod_scalability;
        let catalyst_scalar = |line: &ModLine| self.catalyst_scalar(line, data);
        let lines = || {
            [
                ("enchant", &self.enchant_lines),
                ("implicit", &self.implicit_lines),
                ("explicit", &self.explicit_lines),
            ]
            .into_iter()
            .flat_map(|(kind, lines)| lines.iter().map(move |line| (kind, line)))
        };
        // Lines that are copied from the game without details have the magnitude in their values.
        let rolled = self.advanced_copy
            || self.is(ItemState::Crafted)
            || lines().any(|(_, line)| has_range(&line.line));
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
