//! The conditions of a plan.

use serde::{Deserialize, Serialize};

use crate::Crafting;
use crate::item::{CraftItem, Rarity};
use crate::pool::Slot;
use crate::target::Target;

/// How a condition compares a count of the item with its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cmp {
    /// The number or less.
    AtMost,
    /// The number.
    Equal,
    /// The number or more.
    AtLeast,
}

impl Cmp {
    fn holds(self, count: usize, number: u8) -> bool {
        let number = usize::from(number);
        match self {
            Self::AtMost => count <= number,
            Self::Equal => count == number,
            Self::AtLeast => count >= number,
        }
    }
}

/// A state of an item.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    /// The item meets the target.
    Has(Target),
    /// The item has this rarity.
    Rarity(Rarity),
    /// Prefixes that still fit.
    OpenPrefixes(Cmp, u8),
    /// Suffixes that still fit.
    OpenSuffixes(Cmp, u8),
    /// Prefixes and suffixes of the item, also unrevealed ones.
    Mods(Cmp, u8),
    /// Each one holds.
    All(Vec<Self>),
    /// One or more hold.
    Any(Vec<Self>),
    /// It does not hold.
    Not(Box<Self>),
}

impl Condition {
    /// Whether `item` is in this state.
    #[must_use]
    pub fn holds(&self, crafting: &Crafting, item: &CraftItem) -> bool {
        match self {
            Self::Has(target) => target.met(item),
            Self::Rarity(rarity) => item.rarity == *rarity,
            Self::OpenPrefixes(cmp, number) => {
                cmp.holds(crafting.open_slots(item, Slot::Prefix), *number)
            }
            Self::OpenSuffixes(cmp, number) => {
                cmp.holds(crafting.open_slots(item, Slot::Suffix), *number)
            }
            Self::Mods(cmp, number) => cmp.holds(item.mods.len(), *number),
            Self::All(all) => all.iter().all(|one| one.holds(crafting, item)),
            Self::Any(any) => any.iter().any(|one| one.holds(crafting, item)),
            Self::Not(not) => !not.holds(crafting, item),
        }
    }

    /// Calls `visit` with each target, and whether the condition wants it (`true`) or its opposite.
    pub(super) fn for_each_target(&self, visit: &mut dyn FnMut(&Target, bool)) {
        self.visit(true, visit);
    }

    fn visit(&self, wanted: bool, visit: &mut dyn FnMut(&Target, bool)) {
        match self {
            Self::Has(target) => visit(target, wanted),
            Self::All(parts) | Self::Any(parts) => {
                for part in parts {
                    part.visit(wanted, visit);
                }
            }
            Self::Not(not) => not.visit(!wanted, visit),
            Self::Rarity(_) | Self::OpenPrefixes(..) | Self::OpenSuffixes(..) | Self::Mods(..) => {}
        }
    }

    /// Adds what the condition wants to `target`, which chooses the modifiers of reveals.
    pub(super) fn add_wanted_to(&self, target: &mut Target) {
        self.for_each_target(&mut |part, wanted| {
            if wanted {
                target.required.extend_from_slice(&part.required);
                target.blocked.extend_from_slice(&part.blocked);
            }
        });
    }
}
