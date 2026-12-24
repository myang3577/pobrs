//! The crafting methods of `PoE` 2. The client description of each item is the rule.

mod currency;
mod desecration;
mod essence;
mod omens;
mod pools;
#[cfg(test)]
mod tests;

pub(crate) use desecration::check_not_desecrated;
pub(crate) use essence::check_not_crafted;
pub(crate) use pools::source_of;

use pob_data_gen::crafting::{BoneDef, CurrencyDef, EssenceDef, OmenDef};
use serde::{Deserialize, Serialize};

use crate::Crafting;
use crate::item::CraftItem;
use crate::method::{Assumptions, Cost, MethodGroup, MethodInfo, NotUsable, Rules};
use crate::step::Step;
use omens::OmenUse;

/// A `PoE` 2 method. The ids are `BaseItemTypes.Id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// An orb.
    Currency {
        /// The orb.
        base_id: String,
        /// The omens that change this use.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        omens: Vec<String>,
    },
    /// An essence or alloy.
    Essence {
        /// The essence.
        base_id: String,
        /// The omens that change this use.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        omens: Vec<String>,
    },
    /// A bone. The method also reveals the modifier.
    Bone {
        /// The bone.
        base_id: String,
        /// The omens that change this use and the reveal.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        omens: Vec<String>,
    },
    /// A Liquid Emotion on a jewel.
    Emotion {
        /// The Liquid Emotion.
        base_id: String,
    },
}

/// The data of the item that a method uses.
#[derive(Debug, Clone, Copy)]
enum Def<'a> {
    Currency(&'a CurrencyDef),
    Essence(&'a EssenceDef),
    Bone(&'a BoneDef),
    Emotion(&'a CurrencyDef),
}

impl Method {
    /// The `BaseItemTypes.Id` of the item that the method uses, without the omens.
    #[must_use]
    pub fn base_id(&self) -> &str {
        match self {
            Self::Currency { base_id, .. }
            | Self::Essence { base_id, .. }
            | Self::Bone { base_id, .. }
            | Self::Emotion { base_id } => base_id,
        }
    }

    /// The `BaseItemTypes.Id` of each omen that the method uses.
    #[must_use]
    pub fn omens(&self) -> &[String] {
        match self {
            Self::Currency { omens, .. }
            | Self::Essence { omens, .. }
            | Self::Bone { omens, .. } => omens,
            Self::Emotion { .. } => &[],
        }
    }

    /// The omens that can change this method. Some of them exclude each other.
    #[must_use]
    pub fn possible_omens<'a>(&self, crafting: &'a Crafting) -> Vec<&'a OmenDef> {
        let usage = self.def(crafting).and_then(Def::omen_use);
        crafting
            .data()
            .omens
            .iter()
            .filter(|omen| omens::effect_of(&omen.base_id).is_some_and(|(of, _)| Some(of) == usage))
            .collect()
    }

    /// The method with the omens of `chosen` that can change it, in place of its own.
    #[must_use]
    pub fn with_omens(mut self, crafting: &Crafting, chosen: &[String]) -> Self {
        let fitting = self.possible_omens(crafting).into_iter();
        let fitting = fitting
            .map(|omen| omen.base_id.clone())
            .filter(|id| chosen.contains(id))
            .collect();
        match &mut self {
            Self::Currency { omens, .. }
            | Self::Essence { omens, .. }
            | Self::Bone { omens, .. } => *omens = fitting,
            Self::Emotion { .. } => {}
        }
        self
    }

    fn def<'a>(&self, crafting: &'a Crafting) -> Option<Def<'a>> {
        let data = crafting.data();
        let id = self.base_id();
        let currency = || data.currencies.iter().find(|def| def.base_id == id);
        match self {
            Self::Currency { .. } => currency()
                .filter(|def| currency::is_supported(&def.action))
                .map(Def::Currency),
            Self::Emotion { .. } => currency()
                .filter(|def| essence::is_emotion(&def.action))
                .map(Def::Emotion),
            Self::Essence { .. } => data
                .essences
                .iter()
                .find(|def| def.base_id == id)
                .map(Def::Essence),
            Self::Bone { .. } => data
                .bones
                .iter()
                .find(|def| def.base_id == id)
                .map(Def::Bone),
        }
    }

    /// The method as a list shows it, or `None` when the class of `item` does not take it.
    fn info(self, crafting: &Crafting, item: &CraftItem) -> Option<MethodInfo> {
        let (group, name, description) = match self.def(crafting)? {
            Def::Currency(def) if def.action == currency::CORRUPT => {
                (MethodGroup::Corruption, &def.name, def.description.clone())
            }
            Def::Currency(def) => (MethodGroup::Currency, &def.name, def.description.clone()),
            Def::Essence(def) => (MethodGroup::Essence, &def.name, String::new()),
            Def::Bone(def) => (MethodGroup::Hidden, &def.name, String::new()),
            Def::Emotion(def) => (MethodGroup::Emotion, &def.name, def.description.clone()),
        };
        let blocked = self
            .steps(crafting, item, &crafting.equal_assumptions())
            .err();
        (blocked != Some(NotUsable::ItemClass)).then(|| MethodInfo {
            group,
            name: name.clone(),
            description,
            art: Some(self.base_id().to_owned()),
            blocked,
            method: crate::method::Method::Poe2(self),
        })
    }
}

impl Def<'_> {
    /// The use that omens name for the item.
    fn omen_use(self) -> Option<OmenUse> {
        match self {
            Def::Currency(def) => currency::omen_use(&def.action),
            Def::Essence(def) => essence::omen_use(def.usage),
            Def::Bone(_) => Some(OmenUse::Desecration),
            Def::Emotion(_) => None,
        }
    }
}

impl Rules for Method {
    fn list(crafting: &Crafting, item: &CraftItem) -> Vec<MethodInfo> {
        let data = crafting.data();
        let currencies = data.currencies.iter().filter_map(|def| {
            let base_id = def.base_id.clone();
            if essence::is_emotion(&def.action) {
                Some(Self::Emotion { base_id })
            } else {
                currency::is_supported(&def.action).then(|| Self::Currency {
                    base_id,
                    omens: Vec::new(),
                })
            }
        });
        let essences = data.essences.iter().map(|def| Self::Essence {
            base_id: def.base_id.clone(),
            omens: Vec::new(),
        });
        let bones = data.bones.iter().map(|def| Self::Bone {
            base_id: def.base_id.clone(),
            omens: Vec::new(),
        });
        currencies
            .chain(essences)
            .chain(bones)
            .filter_map(|method| method.info(crafting, item))
            .collect()
    }

    fn steps(
        &self,
        crafting: &Crafting,
        item: &CraftItem,
        assumptions: &Assumptions,
    ) -> Result<Vec<Step>, NotUsable> {
        let def = self.def(crafting).ok_or(NotUsable::Unknown)?;
        let omens = omens::resolve(crafting, self.omens(), def.omen_use())?;
        match def {
            Def::Currency(def) => currency::steps(crafting, item, def, &omens),
            Def::Essence(def) => essence::essence_steps(crafting, item, def, &omens),
            Def::Bone(def) => desecration::steps(crafting, item, def, &omens, assumptions),
            Def::Emotion(def) => essence::emotion_steps(crafting, item, def),
        }
    }

    fn cost(&self, _crafting: &Crafting) -> Vec<Cost> {
        std::iter::once(self.base_id())
            .chain(self.omens().iter().map(String::as_str))
            .map(|base_id| Cost {
                base_id: base_id.to_owned(),
                count: 1,
            })
            .collect()
    }
}
