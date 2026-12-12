//! Stores parsed mod lines in the item mod lists (end of the `ParseRaw` line loop).

use crate::mod_parser::parse_cached;

use super::parse::{Parser, Stage};
use super::types::{ItemModLine, ItemModTags};

impl Parser<'_> {
    /// True when the mod parser understood at least part of the line (`modList` is not `nil`).
    fn is_parsed(text: &str) -> bool {
        let result = parse_cached(text);
        !result.mods.is_empty() || result.is_complete()
    }

    /// Upstream keeps an unparsed line only in some stages: flavour text and usage hints after
    /// the last separator (`DONE`) are dropped.
    fn keeps_unparsed(&self, text: &str) -> bool {
        if !self.game_mode {
            return self.found_explicit || self.stage == Stage::Explicit;
        }
        match self.stage {
            Stage::Implicit | Stage::Explicit => true,
            Stage::FindImplicit => !self.is_base_line(text),
            Stage::FindExplicit | Stage::Done => false,
        }
    }

    /// The name or base lines of the item header are not mods.
    fn is_base_line(&self, text: &str) -> bool {
        self.options.get(text).is_some()
            || self.item.name == text
            || text.contains("Two-Toned")
            || self.base.as_ref().is_some_and(|base| {
                text == base.item_type
                    || base
                        .sub_type
                        .as_ref()
                        .is_some_and(|sub| text == format!("{sub} {}", base.item_type))
            })
    }

    pub(super) fn store_mod_line(&mut self, raw: &str, text: String, tags: ItemModTags) {
        let parsed = Self::is_parsed(&text);
        if !parsed {
            if self.game_mode && self.stage == Stage::FindExplicit {
                self.stage = Stage::Done;
            }
            if !self.keeps_unparsed(&text) {
                return;
            }
        }
        let target = self.target_list(&tags, &text);
        let modline = ItemModLine {
            raw: raw.to_owned(),
            text,
            tags,
            source: self.line_numbers.get(self.pos).copied(),
        };
        if let Some(sources) = &mut self.mod_sources {
            sources.push(ModSource {
                line: self.pos,
                target,
                craft_group: super::finish::craft_group(&modline),
            });
        }
        match target {
            Target::Enchant => self.item.enchants.push(modline),
            Target::Scourge => self.item.scourge_mods.push(modline),
            Target::Class => self.item.class_requirement_mods.push(modline),
            Target::Implicit => self.item.implicit_mods.push(modline),
            Target::Crucible => self.item.crucible_mods.push(modline),
            Target::Explicit => self.item.explicit_mods.push(modline),
        }
        if parsed {
            self.advance_stage_after_parsed();
        }
    }

    fn advance_stage_after_parsed(&mut self) {
        if !self.game_mode {
            self.found_explicit = true;
            return;
        }
        match self.stage {
            Stage::FindImplicit => self.stage = Stage::Implicit,
            Stage::FindExplicit => {
                self.found_explicit = true;
                self.stage = Stage::Explicit;
            }
            Stage::Explicit => self.found_explicit = true,
            Stage::Implicit | Stage::Done => {}
        }
    }

    fn target_list(&self, tags: &ItemModTags, text: &str) -> Target {
        let item = &self.item;
        let placed = item.enchants.len() + item.implicit_mods.len();
        if tags.enchant || (tags.crafted && placed < self.implicit_lines) {
            Target::Enchant
        } else if tags.scourge {
            Target::Scourge
        } else if text.contains("Requires Class") {
            Target::Class
        } else if tags.implicit
            || (!tags.crafted && placed + item.scourge_mods.len() < self.implicit_lines)
        {
            Target::Implicit
        } else if tags.crucible {
            Target::Crucible
        } else {
            Target::Explicit
        }
    }
}

/// The list a mod line goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Target {
    Enchant,
    Scourge,
    Implicit,
    Explicit,
    Crucible,
    Class,
}

/// A saved modifier and its position in the parser's text.
pub(super) struct ModSource {
    pub(super) line: usize,
    pub(super) target: Target,
    pub(super) craft_group: u8,
}
