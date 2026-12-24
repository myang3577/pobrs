//! The methods for an item, as the lists of the app show them.

use super::subject::Subject;
use super::{Method, currency, fossil, influence};
use crate::Crafting;
use crate::item::{CraftItem, Influence};
use crate::method::{self, MethodGroup, MethodInfo, NotUsable, Rules};

/// A method before the check of the item.
struct Entry {
    method: Method,
    group: MethodGroup,
    name: String,
    description: String,
    art: Option<String>,
}

/// Every method that the base of `item` takes. Fossils stand alone: [`Method::fossils`] combines
/// them.
pub(super) fn list(crafting: &Crafting, item: &CraftItem) -> Vec<MethodInfo> {
    let assumptions = crafting.equal_assumptions();
    if Subject::new(crafting, item, &assumptions).is_err() {
        return Vec::new();
    }
    currencies(crafting)
        .into_iter()
        .chain(essences(crafting))
        .chain(fossils(crafting, item))
        .chain(harvest(crafting))
        .chain(bench(crafting))
        .filter_map(|entry| {
            let blocked = entry.method.steps(crafting, item, &assumptions).err();
            (blocked != Some(NotUsable::ItemClass)).then_some(MethodInfo {
                method: method::Method::Poe1(entry.method),
                group: entry.group,
                name: entry.name,
                description: entry.description,
                art: entry.art,
                blocked,
            })
        })
        .collect()
}

fn currencies(crafting: &Crafting) -> Vec<Entry> {
    let mut entries = Vec::new();
    for def in &crafting.data().currencies {
        let entry = |method, group, name| Entry {
            method,
            group,
            name,
            description: def.description.clone(),
            art: Some(def.base_id.clone()),
        };
        if def.action == influence::AWAKENER {
            entries.extend(Influence::ALL.map(|donor| {
                let name = format!("{} ({})", def.name, donor.name());
                entry(Method::Awakener(donor), MethodGroup::Influence, name)
            }));
        } else if let Some(group) = currency::group(&def.action) {
            let name = if def.action == "corrupt_item" {
                format!("{}: implicit outcome", def.name)
            } else {
                def.name.clone()
            };
            entries.push(entry(Method::Currency(def.base_id.clone()), group, name));
        }
    }
    entries.push(Entry {
        method: Method::Unveil,
        group: MethodGroup::Hidden,
        name: "Unveil".to_owned(),
        description: "Choose one of three modifiers for a veiled modifier".to_owned(),
        art: None,
    });
    entries
}

fn essences(crafting: &Crafting) -> impl Iterator<Item = Entry> {
    crafting.data().essences.iter().map(|def| Entry {
        method: Method::Essence(def.base_id.clone()),
        group: MethodGroup::Essence,
        name: def.name.clone(),
        description: String::new(),
        art: Some(def.base_id.clone()),
    })
}

fn fossils(crafting: &Crafting, item: &CraftItem) -> impl Iterator<Item = Entry> {
    let resonator = fossil::resonator(crafting, item, 1);
    crafting.data().fossils.iter().filter_map(move |def| {
        Some(Entry {
            method: Method::Fossils {
                resonator: resonator?.base_id.clone(),
                fossils: vec![def.base_id.clone()],
            },
            group: MethodGroup::Fossil,
            name: def.name.clone(),
            description: def.descriptions.join("\n"),
            art: Some(def.base_id.clone()),
        })
    })
}

fn harvest(crafting: &Crafting) -> impl Iterator<Item = Entry> {
    crafting.data().harvest.iter().map(|def| Entry {
        method: Method::Harvest(def.id.clone()),
        group: MethodGroup::Harvest,
        name: def.description.clone(),
        description: def.description.clone(),
        art: first_cost(&def.cost),
    })
}

/// The name of a bench option is the client id of its modifier. The app shows the modifier text
/// ([`Method::bench_affix`]).
fn bench(crafting: &Crafting) -> impl Iterator<Item = Entry> {
    let options = crafting.data().bench.iter().map(|def| Entry {
        method: Method::Bench(def.affix_id.clone()),
        group: MethodGroup::Bench,
        name: def.mod_id.clone(),
        description: String::new(),
        art: first_cost(&def.cost),
    });
    let remove = Entry {
        method: Method::RemoveCrafted,
        group: MethodGroup::Bench,
        name: "Remove crafted modifiers".to_owned(),
        description: String::new(),
        art: Method::RemoveCrafted
            .cost(crafting)
            .into_iter()
            .next()
            .map(|cost| cost.base_id),
    };
    options.chain([remove])
}

fn first_cost(cost: &[(String, u32)]) -> Option<String> {
    cost.first().map(|(base_id, _)| base_id.clone())
}
