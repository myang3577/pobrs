//! Result types of structural build and tree spec comparisons.

use serde::{Deserialize, Serialize};

/// How an entry differs between the base and the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffKind {
    /// The entry is only in the target.
    Added,
    /// The entry is only in the base.
    Removed,
    /// The entry is in both, with different values.
    Changed,
}

impl DiffKind {
    /// Returns the kind for an entry that is present in the base, the target, or both. `None`
    /// when the entry is in neither.
    #[must_use]
    pub const fn of(in_base: bool, in_target: bool) -> Option<Self> {
        match (in_base, in_target) {
            (true, true) => Some(Self::Changed),
            (true, false) => Some(Self::Removed),
            (false, true) => Some(Self::Added),
            (false, false) => None,
        }
    }
}

/// A mastery node whose selected effect differs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MasteryChange {
    /// Mastery node ID.
    pub node_id: u32,
    /// Effect ID in the base.
    pub from_effect: u32,
    /// Effect ID in the target.
    pub to_effect: u32,
}

/// Node changes in one `PoE` 2 weapon set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeaponSetDiff {
    /// Weapon set number, as in `TreeSpec::weapon_sets`.
    pub set_number: u32,
    /// Nodes in the target set only, ascending.
    pub added_nodes: Vec<u32>,
    /// Nodes in the base set only, ascending.
    pub removed_nodes: Vec<u32>,
}

/// Differences between two passive tree specs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeSpecDiff {
    /// Nodes allocated in the target only, ascending.
    pub added_nodes: Vec<u32>,
    /// Nodes allocated in the base only, ascending.
    pub removed_nodes: Vec<u32>,
    /// Count of nodes allocated in both.
    pub shared_node_count: usize,
    /// `(node, effect)` mastery selections in the target only, by node ascending.
    pub added_masteries: Vec<(u32, u32)>,
    /// `(node, effect)` mastery selections in the base only, by node ascending.
    pub removed_masteries: Vec<(u32, u32)>,
    /// Mastery nodes in both with different effects, by node ascending.
    pub changed_masteries: Vec<MasteryChange>,
    /// Nodes allocated in both whose attribute, tattoo, or runegraft differs, ascending.
    pub changed_overrides: Vec<u32>,
    /// Jewel sockets allocated in both with another jewel, or with a jewel in one only, ascending.
    pub changed_jewels: Vec<u32>,
    /// Weapon sets with node changes, by set number ascending.
    pub weapon_set_diffs: Vec<WeaponSetDiff>,
    /// Whether the class IDs differ.
    pub class_changed: bool,
    /// Whether the ascendancy or secondary ascendancy IDs differ.
    pub ascendancy_changed: bool,
}

impl TreeSpecDiff {
    /// Returns whether the specs have no differences.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.added_nodes.is_empty()
            && self.removed_nodes.is_empty()
            && self.added_masteries.is_empty()
            && self.removed_masteries.is_empty()
            && self.changed_masteries.is_empty()
            && self.changed_overrides.is_empty()
            && self.changed_jewels.is_empty()
            && self.weapon_set_diffs.is_empty()
            && !self.class_changed
            && !self.ascendancy_changed
    }
}

/// Identity of an equipped item in a slot diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemDiffSummary {
    /// Item ID in its build.
    pub item_id: u32,
    /// Item name from the item text. `None` when the build has no item with the ID.
    pub name: Option<String>,
    /// Base type name. Normal and magic items use the name line.
    pub base_name: Option<String>,
    /// Rarity, for example `RARE`.
    pub rarity: Option<String>,
    /// Whether the item text differs from the item on the other side of the diff.
    pub raw_text_changed: bool,
}

/// An equipment slot or tree jewel socket whose item or active state differs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemSlotDiff {
    /// Slot name, for example `Weapon 1` or `Jewel Socket 26725`.
    pub slot: String,
    /// How the slot differs.
    pub kind: DiffKind,
    /// Item in the base. `None` when the slot is empty there.
    pub base_summary: Option<ItemDiffSummary>,
    /// Item in the target. `None` when the slot is empty there.
    pub target_summary: Option<ItemDiffSummary>,
    /// Active state in the base item set. `None` when empty or for a tree jewel socket.
    pub base_active: Option<bool>,
    /// Active state in the target item set. `None` when empty or for a tree jewel socket.
    pub target_active: Option<bool>,
}

/// A gem that differs within a skill group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GemDiff {
    /// Gem name (`nameSpec`).
    pub name: String,
    /// How the gem differs.
    pub kind: DiffKind,
    /// Level in the base.
    pub base_level: Option<u32>,
    /// Level in the target.
    pub target_level: Option<u32>,
    /// Quality in the base.
    pub base_quality: Option<u32>,
    /// Quality in the target.
    pub target_quality: Option<u32>,
    /// Enabled state in the base. `None` when the gem is not in the base.
    pub base_enabled: Option<bool>,
    /// Enabled state in the target. `None` when the gem is not in the target.
    pub target_enabled: Option<bool>,
}

/// A skill group that differs, matched by position in the active skill sets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillGroupDiff {
    /// 1-based position of the group, as `mainSocketGroup` counts.
    pub index: usize,
    /// Group label, or the first gem name, or `Group <index>`.
    pub label: String,
    /// How the group differs.
    pub kind: DiffKind,
    /// Enabled state in the base. `None` when the group is not in the base.
    pub base_enabled: Option<bool>,
    /// Enabled state in the target. `None` when the group is not in the target.
    pub target_enabled: Option<bool>,
    /// Full DPS inclusion in the base.
    pub base_full_dps: Option<bool>,
    /// Full DPS inclusion in the target.
    pub target_full_dps: Option<bool>,
    /// Gems that differ, matched by name. Base order first, then added gems in target order.
    pub gem_diffs: Vec<GemDiff>,
}

/// A config option or character choice that differs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigInputDiff {
    /// Option name, for example `usePowerCharges` or `bandit`.
    pub key: String,
    /// How the option differs.
    pub kind: DiffKind,
    /// Value in the base.
    pub base_value: Option<String>,
    /// Value in the target.
    pub target_value: Option<String>,
}

/// Change in one numeric stat.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatDelta {
    /// Stat name, for example `Life`.
    pub key: String,
    /// Value in the base. A missing stat is 0.
    pub base_value: f64,
    /// Value in the target. A missing stat is 0.
    pub target_value: f64,
    /// Difference `target_value - base_value`.
    pub delta: f64,
    /// `delta / base_value`. `None` when the base is not positive or the ratio is not finite.
    pub relative_delta: Option<f64>,
}

/// Structural and numeric differences between two builds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildDiff {
    /// Whether both builds belong to the same game.
    pub same_game: bool,
    /// Character level of the base.
    pub level_base: u32,
    /// Character level of the target.
    pub level_target: u32,
    /// Whether the base active item set uses the second weapon set.
    pub use_second_weapon_set_base: bool,
    /// Whether the target active item set uses the second weapon set.
    pub use_second_weapon_set_target: bool,
    /// Differences between the active tree specs.
    pub tree: TreeSpecDiff,
    /// Active item set slots and tree jewel sockets that differ, by slot name.
    pub items: Vec<ItemSlotDiff>,
    /// Groups of the active skill sets that differ, by position.
    pub skills: Vec<SkillGroupDiff>,
    /// Character choices, then options of the active config sets by name, that differ.
    pub config: Vec<ConfigInputDiff>,
    /// Finite numeric stats that differ, by name.
    pub stats: Vec<StatDelta>,
}
