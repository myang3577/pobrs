//! Items that another item or a passive disables (`CalcSetup.lua:957-1019`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{Mod, ModValue};

use super::SlotItem;

/// The slot that a modifier disables. The item in it can have a type that the modifier ignores.
fn disabled_slot<'m>(m: &'m Mod, items: &[(&str, &str)]) -> Option<&'m str> {
    let ModValue::ListEntry(fields) = &m.value else {
        return None;
    };
    let text = |key: &str| match fields.get(key) {
        Some(ModValue::Text(text)) => Some(text.as_str()),
        _ => None,
    };
    let slot = text("slotName").filter(|_| m.name == "CanNotUseItem")?;
    let item = items.iter().find(|(name, _)| *name == slot);
    let ignored = item.is_some_and(|(_, kind)| text("excludeItemType") == Some(kind));
    (!ignored).then_some(slot)
}

/// Slots of the items that count as not worn. `node_mods` are modifiers of passives. A disabled
/// item does not disable other items.
pub(in crate::calc) fn disabled_slots<T>(
    items: &[(SlotItem, T, Vec<Mod>)],
    node_mods: &[Mod],
) -> BTreeSet<String> {
    let types: Vec<(&str, &str)> = items
        .iter()
        .map(|(item, _, _)| (item.slot.as_str(), item.item_type.as_str()))
        .collect();
    let of_nodes = node_mods
        .iter()
        .map(|m| (m.source.as_deref().unwrap_or_default(), m));
    let of_items = items
        .iter()
        .flat_map(|(item, _, mods)| mods.iter().map(|m| (item.slot.as_str(), m)));
    let pairs = of_nodes
        .chain(of_items)
        .filter_map(|(source, m)| Some((source, disabled_slot(m, &types)?)));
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
    fn of_two_items_that_disable_each_other_one_stays() {
        let cycle = [("Ring 1", "Ring 2"), ("Ring 2", "Ring 1")];
        assert_eq!(disabled(&cycle).len(), 1);
    }
}
