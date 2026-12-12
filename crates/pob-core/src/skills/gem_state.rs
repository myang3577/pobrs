//! The level and the quality of a gem of a build, and why it does nothing.

use serde::{Deserialize, Serialize};

/// Where a level or quality bonus comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GemBonusSource {
    /// The corruption of the gem (`PoE` 2).
    Corruption,
    /// Modifiers of items and passives.
    Modifiers,
    /// The color of the socket (`PoE` 1).
    Socket,
    /// Support gems.
    Supports,
}

/// A bonus to the level or the quality of a gem. It can be negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GemBonus {
    /// Where the bonus comes from.
    pub source: GemBonusSource,
    /// Levels, or quality in percent.
    pub amount: i32,
}

/// Why a gem does nothing (`SkillsTab.lua`, `AddSocketGroupTooltip`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InactiveGem {
    /// The game data does not have the gem.
    Unsupported,
    /// The user disabled the gem.
    Disabled,
    /// The user disabled the skill group.
    GroupDisabled,
    /// The skill group is in the weapon set that the build does not use.
    WeaponSet,
    /// The equipped items cannot use the skill.
    Unusable,
    /// Another support gem of the group replaces the gem.
    Superseded,
    /// The gem cannot support an active skill of the group.
    CannotApply,
}

/// The state of a gem of a skill group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GemState {
    /// Level with the bonuses, inside the levels of the skill.
    pub level: u32,
    /// Quality with the bonuses.
    pub quality: u32,
    /// Bonuses to the level of the gem itself.
    pub level_bonuses: Vec<GemBonus>,
    /// Bonuses to the quality of the gem itself.
    pub quality_bonuses: Vec<GemBonus>,
    /// Why the gem does nothing. `None` for a gem that does something.
    pub inactive: Option<InactiveGem>,
    /// Indices of the active skills in this group that this gem supports, in skill choice order.
    pub supporting: Vec<usize>,
}

/// The bonuses of `amounts` that are not zero.
#[must_use]
pub fn gem_bonuses(amounts: &[(GemBonusSource, i64)]) -> Vec<GemBonus> {
    amounts
        .iter()
        .filter_map(|&(source, amount)| {
            let amount = i32::try_from(amount).ok().filter(|amount| *amount != 0)?;
            Some(GemBonus { source, amount })
        })
        .collect()
}
