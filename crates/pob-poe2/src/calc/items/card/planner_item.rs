//! The item order and saved rolls used by `BuildExportPoE2.ItemAdditionalText`.

use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::{GameDataBundle, PlannerModOrder};

use crate::item::{Item, LineFlag, ModLine, Rarity};

fn normalise(line: &str) -> String {
    let mut key = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            while chars.next_if(char::is_ascii_digit).is_some() {}
            if chars.next_if_eq(&'.').is_some() {
                while chars.next_if(char::is_ascii_digit).is_some() {}
            }
            key.push('#');
        } else {
            key.push(c);
        }
    }
    key.replace("(#-#)", "#").replace("(-#-#)", "#")
}

fn order(line: &str, orders: &PlannerModOrder) -> f64 {
    let key = line.to_ascii_lowercase().replace('\n', " ");
    orders
        .exact
        .get(&key)
        .or_else(|| orders.normalised.get(&normalise(&key)))
        .copied()
        .unwrap_or(f64::INFINITY)
}

fn modifier_group(line: &ModLine) -> u8 {
    if line.has(LineFlag::Crafted) || line.has(LineFlag::Custom) {
        3
    } else if line.has(LineFlag::Fractured) {
        1
    } else {
        2
    }
}

pub(super) fn planner_item(raw: &RawItem, data: &GameDataBundle) -> Item {
    let mut item = Item::parse_raw_item(raw, Some(data));
    let advanced = raw.text.contains("{range:") || raw.text.lines().any(|l| l.starts_with("{ "));
    if advanced {
        let use_order = matches!(item.rarity, Rarity::Unique | Rarity::Relic)
            && !item.uses_versioned_or_grouped_variants();
        item.explicit_lines.sort_by_cached_key(|line| {
            let group = modifier_group(line);
            let stat_order = use_order && group < 3;
            let order = if stat_order {
                order(&line.line, &data.planner_mod_order)
            } else {
                0.0
            };
            (group, order.to_bits())
        });
    }
    // ItemsTab:Load applies legacy roll IDs after ParseRaw sorts the explicit lines.
    item.apply_mod_ranges(&raw.mod_ranges);
    item.resolve_values(&data.mod_scalability);
    item
}
