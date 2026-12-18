//! Explicit modifier order of saved advanced item text.

use pob_data_gen::game_data::{GameDataBundle, PlannerModOrder};

use super::{Item, LineFlag, ModLine, Rarity};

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

impl Item {
    pub(crate) fn sort_explicit_mods(&mut self, text: &str, data: &GameDataBundle) {
        let advanced = text.contains("{range:") || text.lines().any(|l| l.starts_with("{ "));
        if !advanced {
            return;
        }
        let use_order = matches!(self.rarity, Rarity::Unique | Rarity::Relic)
            && !self.uses_versioned_or_grouped_variants();
        self.explicit_lines.sort_by_cached_key(|line| {
            let group = modifier_group(line);
            let order = if use_order && group < 3 {
                order(&line.line, &data.planner_mod_order)
            } else {
                0.0
            };
            (group, order.to_bits())
        });
    }
}
