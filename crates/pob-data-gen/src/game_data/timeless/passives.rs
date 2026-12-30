//! The conquerors of the timeless jewels, and the passives that each Legion passive changes.

use super::{LegionNodeDef, TimelessJewelTypeDef};

/// A conqueror that the seed line of a timeless jewel names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelessConquerorDef {
    /// The name in lower case, for example `doryani`.
    pub name: &'static str,
    /// The `AlternateTreeVersions` id of the jewel type, for example `Vaal`.
    pub jewel_type: &'static str,
    /// The `ConquerorIndex` and `ConquerorVersion` of the keystone that the conqueror gives in
    /// `AlternatePassiveSkills`.
    pub keystone: (u8, u8),
    /// False for a conqueror that no new jewel has.
    pub is_current: bool,
}

/// The tree passives that a Legion passive replaces or adds to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegionTarget {
    /// Keystones.
    Keystone,
    /// Notables outside the ascendancies.
    Notable,
    /// Notables of an ascendancy.
    AscendancyNotable,
    /// The small passives that give one attribute.
    AttributePassive,
    /// Small passives. When the jewel type also has a Legion passive for the attribute passives,
    /// only the other ones.
    SmallPassive,
}

impl LegionNodeDef {
    /// The tree passives that the Legion passive changes. Its id names them.
    #[must_use]
    pub fn target(&self) -> LegionTarget {
        let has = |part: &str| self.id.contains(part);
        if has("_keystone") {
            LegionTarget::Keystone
        } else if has("_ascendancy_notable") {
            LegionTarget::AscendancyNotable
        } else if has("_notable") {
            LegionTarget::Notable
        } else if has("_small") {
            LegionTarget::SmallPassive
        } else {
            // `templar_devotion_node` is the only one without `_attribute` in its id.
            LegionTarget::AttributePassive
        }
    }
}

impl TimelessJewelTypeDef {
    /// Whether `def` belongs to the jewel type.
    #[must_use]
    pub fn has_passive(&self, def: &LegionNodeDef) -> bool {
        let keystone = self.keystones.first();
        let family = keystone.and_then(|keystone| keystone.passive.split_once("_keystone"));
        match family {
            Some((family, _)) => def.id.starts_with(family),
            // Zorath, the only jewel type without a keystone, is `AbyssSpecial`.
            None => def.id.replace('_', "").starts_with(&self.id.to_lowercase()),
        }
    }
}
