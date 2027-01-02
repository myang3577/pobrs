//! What the client rolls the conquests of `PoE` 2 timeless jewels from.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::LegionNodeDef;

/// The input of the notable conquests of the `PoE` 2 timeless jewels. The app rolls them like the
/// client. `PoE` 1 has lookup tables.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotableConquest {
    /// The notables that each jewel type ([`super::TimelessJewelTypeDef::row`]) gives, in
    /// `AlternatePassiveSkills` row order.
    pub pools: BTreeMap<u8, Vec<PoolNotable>>,
    /// The targets of `One Conquered Notable Passive Skill becomes <name>`.
    pub overrides: Vec<OverrideNotable>,
    /// The values of the tree notables that an override can replace, by passive id. They decide
    /// where the override lands.
    pub override_inputs: BTreeMap<u32, OverrideInput>,
    /// The passive ids of `PassiveJewelSlots` in row order. The row of a socket is an input of its
    /// conquests.
    pub jewel_slots: Vec<u32>,
}

/// A notable that a jewel type gives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoolNotable {
    /// The Legion passive id.
    pub id: String,
    /// The spawn weight.
    pub weight: u32,
}

/// A notable of a desecrated timeless jewel line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverrideNotable {
    /// `PassiveSkillNodeId` of the notable.
    pub hash: u32,
    /// The name and stats of the notable.
    pub passive: LegionNodeDef,
}

/// The values of a tree notable in `PassiveSkills`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverrideInput {
    /// The number of stats.
    pub stat_count: u32,
    /// `Stat2`.
    pub stat2: i32,
    /// `Stat3`.
    pub stat3: i32,
    /// `Stat5`.
    pub stat5: i32,
}

impl NotableConquest {
    /// Whether the game has no such conquest (`PoE` 1).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pools.is_empty()
    }

    /// The `PassiveJewelSlots` row of a socket.
    #[must_use]
    pub fn slot_index(&self, socket: u32) -> Option<u32> {
        let row = self.jewel_slots.iter().position(|slot| *slot == socket)?;
        u32::try_from(row).ok()
    }

    /// The override notable with a name, without regard to case.
    #[must_use]
    pub fn override_by_name(&self, name: &str) -> Option<&OverrideNotable> {
        self.overrides
            .iter()
            .find(|notable| notable.passive.name.eq_ignore_ascii_case(name))
    }
}
