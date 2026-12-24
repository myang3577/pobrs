//! The crafting methods of `PoE` 1. The client description of each item is the rule.
//!
//! Assumptions, because the client does not say it:
//! - Currency and Harvest obey the crafted modifiers that protect one side or exclude modifiers
//!   ([`protection`]). Essences, fossils, and the Awakener's Orb do not.
//! - Every method takes an item with "a modifier that affects mod outcomes". The client has an
//!   error for this, and one for veiled items, but does not name the currency.
//! - Essences and bench options do not need the level of the modifier that they add.

mod bench;
mod currency;
mod essence;
mod fossil;
mod harvest;
mod implicits;
mod influence;
mod list;
mod protection;
mod subject;
#[cfg(test)]
mod tests;

pub(crate) use bench::check_crafted;
pub(crate) use subject::sources_of;

use pob_data_gen::crafting::BenchDef;
use serde::{Deserialize, Serialize};

use crate::Crafting;
use crate::item::{CraftItem, Influence};
use crate::method::{Assumptions, Cost, MethodInfo, NotUsable, Rules};
use crate::pool::AffixId;
use crate::step::Step;
use subject::Subject;

/// A `PoE` 1 method.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// A currency item, by `BaseItemTypes.Id`.
    Currency(String),
    /// An Awakener's Orb that takes this influence from another item.
    Awakener(Influence),
    /// An essence, by `BaseItemTypes.Id`.
    Essence(String),
    /// Fossils in a resonator, by `BaseItemTypes.Id`.
    Fossils {
        /// The resonator. It needs one fossil in each socket.
        resonator: String,
        /// The fossils.
        fossils: Vec<String>,
    },
    /// A Harvest craft, by `HarvestCraftOptions.Id`.
    Harvest(String),
    /// A crafting bench option, by `BenchDef::affix_id`.
    Bench(String),
    /// Removes the crafted modifiers at the crafting bench.
    RemoveCrafted,
    /// Reveals a veiled modifier.
    Unveil,
}

impl Method {
    /// The method that uses `fossils` on `item`, with the resonator that has a socket for each.
    #[must_use]
    pub fn fossils(crafting: &Crafting, item: &CraftItem, fossils: Vec<String>) -> Option<Self> {
        let resonator = fossil::resonator(crafting, item, fossils.len())?;
        Some(Self::Fossils {
            resonator: resonator.base_id.clone(),
            fossils,
        })
    }

    /// The modifier that a bench option adds. Its text is the name of the option.
    #[must_use]
    pub fn bench_affix(&self, crafting: &Crafting) -> Option<AffixId> {
        match self {
            Self::Bench(id) => bench::affix(crafting, id),
            _ => None,
        }
    }
}

impl Rules for Method {
    fn list(crafting: &Crafting, item: &CraftItem) -> Vec<MethodInfo> {
        list::list(crafting, item)
    }

    fn steps(
        &self,
        crafting: &Crafting,
        item: &CraftItem,
        assumptions: &Assumptions,
    ) -> Result<Vec<Step>, NotUsable> {
        let subject = Subject::new(crafting, item, assumptions)?;
        match self {
            Self::Currency(id) => {
                let def = by_id(&crafting.data().currencies, |def| &def.base_id, id)?;
                currency::steps(&subject, def)
            }
            Self::Awakener(donor) => influence::awakener(&subject, *donor),
            Self::Essence(id) => {
                let def = by_id(&crafting.data().essences, |def| &def.base_id, id)?;
                essence::steps(&subject, def)
            }
            Self::Fossils { resonator, fossils } => fossil::steps(&subject, resonator, fossils),
            Self::Harvest(id) => {
                let def = by_id(&crafting.data().harvest, |def| &def.id, id)?;
                harvest::steps(&subject, &def.action)
            }
            Self::Bench(id) => bench::steps(&subject, bench_def(crafting, id)?),
            Self::RemoveCrafted => bench::remove_crafted(&subject),
            Self::Unveil => currency::unveil(&subject),
        }
    }

    fn cost(&self, crafting: &Crafting) -> Vec<Cost> {
        let one = |base_id: &str| Cost {
            base_id: base_id.to_owned(),
            count: 1,
        };
        let with_action = |action: &str| {
            crafting
                .data()
                .currencies
                .iter()
                .find(|def| def.action == action)
                .map(|def| one(&def.base_id))
                .into_iter()
                .collect()
        };
        match self {
            Self::Currency(id) | Self::Essence(id) => vec![one(id)],
            Self::Awakener(_) => with_action(influence::AWAKENER),
            Self::Fossils { resonator, fossils } => [resonator]
                .into_iter()
                .chain(fossils)
                .map(|id| one(id))
                .collect(),
            Self::Harvest(id) => by_id(&crafting.data().harvest, |def| &def.id, id)
                .map_or_default(|def| costs(&def.cost)),
            Self::Bench(id) => bench_def(crafting, id).map_or_default(|def| costs(&def.cost)),
            // `CraftingBenchOptions`: "Remove Crafted Mods" costs one Orb of Scouring.
            Self::RemoveCrafted => with_action("convert_to_normal"),
            Self::Unveil => Vec::new(),
        }
    }
}

fn costs(cost: &[(String, u32)]) -> Vec<Cost> {
    cost.iter()
        .map(|(base_id, count)| Cost {
            base_id: base_id.clone(),
            count: *count,
        })
        .collect()
}

fn bench_def<'a>(crafting: &'a Crafting, id: &str) -> Result<&'a BenchDef, NotUsable> {
    by_id(&crafting.data().bench, |def| &def.affix_id, id)
}

fn by_id<'a, T>(defs: &'a [T], key: impl Fn(&T) -> &String, id: &str) -> Result<&'a T, NotUsable> {
    defs.iter()
        .find(|def| key(def) == id)
        .ok_or(NotUsable::Unknown)
}
