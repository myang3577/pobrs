//! `PoE` 1 tattoos and runegrafts exported from `Data/TattooPassives.lua`.

use serde::{Deserialize, Serialize};

/// A tattoo or runegraft, which replaces a passive node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TattooDef {
    /// Display name, which is unique.
    pub name: String,
    /// Icon path.
    pub icon: String,
    /// Background effect image path.
    pub active_effect_image: String,
    /// Stat lines that replace the lines of the node.
    pub stats: Vec<String>,
    /// Kind of node that accepts it: `Keystone`, `Mastery`, `Notable`, or `Small <attribute>`.
    pub target_type: String,
    /// Text in the first stat line of a node that accepts it. Empty when it does not matter.
    pub target_value: String,
    /// Fewest links of a node that accepts it.
    pub min_connected: u32,
    /// Whether players cannot get it any more.
    pub legacy: bool,
    /// Upstream `overrideType`: the kind of tattoo, such as `ValakoTattoo`. Each kind is a
    /// multiplier of the number of allocated tattoos of the kind.
    pub override_type: String,
}

/// The `override_type` (`PassiveSkillOverrideTypes.Id`) of the runegrafts, which replace
/// masteries.
const RUNEGRAFT_OVERRIDE_TYPE: &str = "AlternateMastery";

impl TattooDef {
    /// Whether it is a runegraft. The tattoo limit does not count runegrafts.
    #[must_use]
    pub fn is_runegraft(&self) -> bool {
        self.override_type == RUNEGRAFT_OVERRIDE_TYPE
    }
}
