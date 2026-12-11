//! Items that another item or a passive disables (`CalcSetup.lua:957-1019`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{Mod, ModValue};

use super::SlotItem;

/// The slot that a modifier disables. `item_type` gives the type of the item in a slot. The
/// modifier can ignore a type.
fn disabled_slot(m: &Mod, item_type: impl Fn(&str) -> Option<String>) -> Option<&str> {
    let ModValue::ListEntry(fields) = &m.value else {
        return None;
    };
    let text = |key: &str| match fields.get(key) {
        Some(ModValue::Text(text)) => Some(text.as_str()),
        _ => None,
    };
    let slot = text("slotName").filter(|_| m.name == "CanNotUseItem")?;
    let ignored =
        text("excludeItemType").is_some_and(|kind| item_type(slot).as_deref() == Some(kind));
    (!ignored).then_some(slot)
}

/// Slots of the items that count as not worn. `node_mods` are modifiers of passives. A disabled
/// item does not disable other items. `flask_type` gives the type of the item in a flask slot.
pub(in crate::calc) fn disabled_slots<T>(
    items: &[(SlotItem, T, Vec<Mod>)],
    node_mods: &[Mod],
    flask_type: impl Fn(&str) -> Option<String>,
) -> BTreeSet<String> {
    let item_type = |slot: &str| {
        let item = items.iter().find(|(item, _, _)| item.slot == slot);
        item.map(|(item, _, _)| item.item_type.clone())
            .or_else(|| flask_type(slot))
    };
    let of_nodes = node_mods
        .iter()
        .map(|m| (m.source.as_deref().unwrap_or_default(), m));
    let of_items = items
        .iter()
        .flat_map(|(item, _, mods)| mods.iter().map(|m| (item.slot.as_str(), m)));
    let pairs = of_nodes
        .chain(of_items)
        .filter_map(|(source, m)| Some((source, disabled_slot(m, item_type)?)));
    disable(pairs)
}

/// Follows the chains of `(disabler, slot)` pairs. Every other link of a chain is disabled.
fn disable<'m>(pairs: impl Iterator<Item = (&'m str, &'m str)>) -> BTreeSet<String> {
    let mut disables = BTreeMap::new();
    let mut disabled_by = BTreeMap::new();
    for (disabler, slot) in pairs {
        disables.insert(disabler, slot);
        disabled_by.insert(slot, disabler);
    }
    let mut visited = BTreeSet::new();
    let mut unworn = BTreeSet::new();
    for &disabler in disables.keys() {
        if visited.contains(disabler) {
            continue;
        }
        let mut link = disabler;
        // In a cycle, upstream starts at the first key of `pairs(itemDisablers)`, and LuaJIT's
        // order of string keys changes between processes. `pobrs` starts at the first disabler
        // in slot-name order, so the choice is fixed.
        let mut chain = BTreeSet::from([link]);
        while let Some(&previous) = disabled_by.get(link) {
            link = previous;
            if !chain.insert(link) {
                break;
            }
        }
        let mut next = Some(link);
        while let Some(link) = next.filter(|link| visited.insert(*link)) {
            let Some(&slot) = disables.get(link) else {
                break;
            };
            visited.insert(slot);
            unworn.insert(slot.to_owned());
            next = disables.get(slot).copied();
        }
    }
    unworn
}

#[cfg(test)]
mod tests {
    use super::disable;

    fn disabled(pairs: &[(&'static str, &'static str)]) -> Vec<String> {
        disable(pairs.iter().copied()).into_iter().collect()
    }

    #[test]
    fn a_disabled_item_disables_nothing() {
        assert_eq!(disabled(&[("Helmet", "Body Armour")]), ["Body Armour"]);
        let chain = [("Tree:Node", "Helmet"), ("Helmet", "Body Armour")];
        assert_eq!(disabled(&chain), ["Helmet"]);
    }

    #[test]
    fn of_two_items_that_disable_each_other_a_fixed_one_is_disabled() {
        // Upstream disables either ring, at random for each process. `pobrs` always keeps the
        // first ring in slot-name order.
        let cycle = [("Ring 1", "Ring 2"), ("Ring 2", "Ring 1")];
        assert_eq!(disabled(&cycle), ["Ring 2"]);
        let reversed = [("Ring 2", "Ring 1"), ("Ring 1", "Ring 2")];
        assert_eq!(disabled(&reversed), ["Ring 2"]);
    }
}
