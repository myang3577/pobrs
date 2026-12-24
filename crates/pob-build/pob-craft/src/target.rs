//! What the player wants on the item.

use serde::{Deserialize, Serialize};

use crate::Crafting;
use crate::item::CraftItem;
use crate::pool::AffixId;

/// Modifiers of which the item needs one, for example the tiers of a modifier from a lowest tier
/// up.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Requirement(pub Vec<AffixId>);

impl Requirement {
    /// Whether `item` has one of the modifiers.
    #[must_use]
    pub fn met(&self, item: &CraftItem) -> bool {
        item.affixes()
            .chain(item.implicits.iter().copied())
            .any(|affix| self.0.contains(&affix))
    }
}

/// The modifiers that an item must and must not have.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// Wanted modifiers.
    pub required: Vec<Requirement>,
    /// How many of `required` the item needs.
    pub min_required: usize,
    /// Modifiers that the item must not have.
    pub blocked: Vec<AffixId>,
}

impl Target {
    /// A target that needs all of `required`.
    #[must_use]
    pub const fn all(required: Vec<Requirement>) -> Self {
        Self {
            min_required: required.len(),
            required,
            blocked: Vec::new(),
        }
    }

    /// The number of wanted modifiers on `item`.
    #[must_use]
    pub fn score(&self, item: &CraftItem) -> usize {
        self.required.iter().filter(|need| need.met(item)).count()
    }

    /// Whether `item` has a modifier that it must not have.
    #[must_use]
    pub fn is_blocked(&self, item: &CraftItem) -> bool {
        item.affixes()
            .chain(item.implicits.iter().copied())
            .any(|affix| self.blocked.contains(&affix))
    }

    /// Whether `item` is a success.
    #[must_use]
    pub fn met(&self, item: &CraftItem) -> bool {
        self.score(item) >= self.min_required && !self.is_blocked(item)
    }

    /// The best modifier of a reveal: one that meets a requirement that the item does not meet yet,
    /// else one that is not blocked, else the first.
    #[must_use]
    pub fn choose(&self, item: &CraftItem, shown: &[AffixId]) -> usize {
        let wanted = |affix: &AffixId| {
            !self.blocked.contains(affix)
                && self
                    .required
                    .iter()
                    .any(|need| need.0.contains(affix) && !need.met(item))
        };
        shown
            .iter()
            .position(wanted)
            .or_else(|| shown.iter().position(|affix| !self.blocked.contains(affix)))
            .unwrap_or(0)
    }
}

impl Crafting {
    /// The modifiers of `among` in the tier group of `affix`, from the tier of `affix` up.
    #[must_use]
    pub fn tiers_from(&self, affix: AffixId, among: &[AffixId]) -> Requirement {
        let lowest = self.affix(affix);
        Requirement(
            among
                .iter()
                .copied()
                .filter(|other| {
                    let other = self.affix(*other);
                    other.level >= lowest.level
                        && other.group == lowest.group
                        && other.kind == lowest.kind
                })
                .collect(),
        )
    }
}
