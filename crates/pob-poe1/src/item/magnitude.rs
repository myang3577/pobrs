//! Modifier magnitude lines such as "50% increased Suffix Modifier magnitudes"
//! (`Item.lua:1218-1320` collects them, `Item.lua:1415-1480` applies them).

use pob_core::item::mod_magnitude::Magnitude;

use super::parse::Parser;
use super::types::{ItemModLine, ItemModTags, ParsedItem};

/// True for lines of skills that an item grants. Their values are levels, not magnitudes.
fn grants_skill(line: &ItemModLine) -> bool {
    let text = line.text.to_lowercase();
    text.starts_with("grants level ") || text.starts_with("trigger level ")
}

fn has_tag(tags: &ItemModTags, name: &str) -> bool {
    tags.tags.iter().any(|t| t == name)
        || match name {
            "unveiled" => tags.unveiled,
            "prefix" => tags.prefix,
            "suffix" => tags.suffix,
            _ => false,
        }
}

impl Parser<'_> {
    /// Applies the magnitude lines of an item to its implicit, explicit, and enchant lines.
    pub(super) fn apply_magnitudes(&mut self) {
        if !(self.item.advanced_copy || self.item.crafted) {
            return;
        }
        let item = &self.item;
        let magnitudes: Vec<Magnitude> = [&item.implicit_mods, &item.explicit_mods, &item.enchants]
            .into_iter()
            .flatten()
            .filter(|line| !line.tags.disabled)
            .filter_map(|line| Magnitude::parse(&item.mod_line_value(line)))
            .collect();
        for magnitude in &magnitudes {
            scale_lines(&mut self.item, magnitude);
        }
    }
}

fn scale_lines(item: &mut ParsedItem, magnitude: &Magnitude) {
    let active: Vec<(bool, bool)> = [&item.implicit_mods, &item.explicit_mods, &item.enchants]
        .into_iter()
        .flatten()
        .map(|line| {
            (
                item.mod_line_variant_count(&line.tags) > 0,
                grants_skill(line),
            )
        })
        .collect();
    let mut index = 0;
    let kinds = [
        ("implicit", &mut item.implicit_mods),
        ("explicit", &mut item.explicit_mods),
        ("enchant", &mut item.enchants),
    ];
    for (kind, lines) in kinds {
        for line in lines.iter_mut() {
            let (variant_active, grants) = active[index];
            index += 1;
            if !variant_active
                || line.tags.unscalable
                || grants
                || !magnitude.applies(kind, |tag| has_tag(&line.tags, tag))
            {
                continue;
            }
            let scalar = line.tags.value_scalar.unwrap_or(1.0);
            line.tags.value_scalar = Some(magnitude.scale(scalar));
        }
    }
}
