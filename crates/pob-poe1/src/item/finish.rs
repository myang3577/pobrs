//! Post-processing after all lines are read (end of `ItemClass:ParseRaw`).

use super::base::strip_parenthetical;
use super::parse::Parser;
use super::types::{ItemModLine, ItemRarity, ItemSocketGroup, ParsedItem, SocketColor};

impl Parser<'_> {
    /// Applies the final fix-ups and returns the item.
    pub(super) fn finish(mut self) -> ParsedItem {
        if self.has_headers && self.item.explicit_mods.len() > 1 {
            self.item.explicit_mods.sort_by_key(craft_group);
        }
        self.apply_magnitudes();
        self.finish_requirements();
        self.finish_sockets();
        self.finish_crafted();
        self.finish_variants();
        self.finish_names();
        self.finish_quality();
        self.finish_class_restriction();
        self.item
    }

    fn base_known(&self) -> bool {
        self.base.is_some() || (self.options.bases.is_empty() && self.item.base_name.is_some())
    }

    fn finish_requirements(&mut self) {
        let has_sockets = !self.item.sockets.is_empty();
        if let Some(base) = &self.base {
            if has_sockets {
                // In-game totals include socketed gems. Use the base and local mods instead.
                (self.item.str_req, self.item.dex_req, self.item.int_req) =
                    (base.req_str, base.req_dex, base.req_int);
            }
            if self.item.level_req.is_none() {
                self.item.level_req = match self.imported_level_req {
                    Some(level) if !has_sockets => Some(level),
                    _ => Some(base.req_level),
                };
            }
        } else if self.item.level_req.is_none() && self.base_known() && !has_sockets {
            self.item.level_req = self.imported_level_req;
        }
    }

    fn finish_sockets(&mut self) {
        let Some(limit) = self.base.as_ref().and_then(|b| b.socket_limit) else {
            return;
        };
        if self.item.sockets.is_empty() {
            let color = self.default_socket_color();
            let count = usize::try_from(limit).unwrap_or(0);
            self.item.sockets.push(ItemSocketGroup {
                sockets: vec![color; count],
            });
        }
    }

    fn default_socket_color(&self) -> SocketColor {
        let (str_req, dex_req, int_req) = self
            .base
            .as_ref()
            .map_or((0, 0, 0), |b| (b.req_str, b.req_dex, b.req_int));
        let max = str_req.max(dex_req).max(int_req);
        if max == dex_req {
            SocketColor::G
        } else if max == int_req {
            SocketColor::B
        } else {
            SocketColor::R
        }
    }

    /// Crafting needs an affix table. Only magic and rare items with a base can be crafted.
    fn finish_crafted(&mut self) {
        let craftable = matches!(self.item.rarity, ItemRarity::Magic | ItemRarity::Rare);
        self.item.crafted = self.item.crafted && craftable && self.base_known();
    }

    fn finish_variants(&mut self) {
        let item = &mut self.item;
        if item.variant_selection.uses_variant_groups {
            item.normalise_variant_selections();
        } else if !item.variant_list.is_empty() {
            let len = u32::try_from(item.variant_list.len()).unwrap_or(u32::MAX);
            item.selected_variant = Some(len.min(item.selected_variant.unwrap_or(len)));
            for i in 0..5 {
                if item.has_alt_variant[i] {
                    item.selected_variant_alt[i] =
                        Some(len.min(item.selected_variant_alt[i].unwrap_or(len)));
                }
            }
        }
    }

    fn finish_names(&mut self) {
        let item = &mut self.item;
        item.foulborn = item.explicit_mods.iter().any(|line| line.tags.mutated);
        if let Some(title) = item.title.take() {
            let has_prefix = title.to_lowercase().starts_with("foulborn ");
            item.title = Some(match (item.foulborn, has_prefix) {
                (true, false) => format!("Foulborn {title}"),
                (false, true) => title.replace("Foulborn ", "").replace("foulborn ", ""),
                _ => title,
            });
        }
        if let (Some(base), Some(title)) = (&item.base_name, &item.title) {
            item.name = format!("{title}, {}", strip_parenthetical(base));
        }
    }

    /// `NormaliseQuality`. Runs twice for pasted items (`highQuality`).
    fn finish_quality(&mut self) {
        if self.item.quality.is_some() {
            return;
        }
        let rounds = if self.options.high_quality { 2 } else { 1 };
        let Some(base) = self.base.as_ref().filter(|b| b.has_quality) else {
            return;
        };
        let item = &mut self.item;
        for _ in 0..rounds {
            match item.quality {
                None => item.quality = Some(0),
                Some(q)
                    if item.unique_id.is_none()
                        && !item.corrupted
                        && !item.split
                        && !item.mirrored
                        && q < 20 =>
                {
                    item.quality = Some(20);
                }
                Some(_) => {}
            }
        }
        let _ = base;
    }

    /// The last active `Requires Class` variant line wins (`BuildModList`).
    fn finish_class_restriction(&mut self) {
        let item = &self.item;
        let restriction = item
            .class_requirement_mods
            .iter()
            .filter(|line| !line.tags.disabled && item.mod_line_variant_count(&line.tags) > 0)
            .filter_map(class_of)
            .next_back();
        if restriction.is_some() {
            self.item.class_restriction = restriction;
        }
    }
}

fn class_of(line: &ItemModLine) -> Option<String> {
    let (_, class) = line.text.split_once("Requires Class ")?;
    Some(class.to_owned())
}

/// Sort group for advanced copy explicit lines: fractured, normal, crafted.
pub(super) fn craft_group(line: &ItemModLine) -> u8 {
    if line.tags.crafted || line.tags.custom {
        3
    } else if line.tags.fractured {
        1
    } else {
        2
    }
}
