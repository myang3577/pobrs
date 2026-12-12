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

/// An effect of an active skill of a skill group, as the group tooltip shows it (an entry of
/// `activeSkill.effectList`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillEffect {
    /// Name of the effect.
    pub name: String,
    /// Color of the effect: `str`, `dex`, `int`, or `none`. `None` for an effect without one.
    pub color: Option<String>,
    /// Index of the gem of the group that gives the effect. `None` when an item, the imbued
    /// support, or a gem of another group gives it, and for the skill of a minion.
    pub gem: Option<usize>,
    /// Level of the gem that gives the effect, or of the effect when no gem gives it.
    pub base_level: u32,
    /// Level of the effect with the bonuses.
    pub level: u32,
    /// Quality of the gem that gives the effect, or of the effect when no gem gives it.
    pub base_quality: u32,
    /// Quality of the effect with the bonuses.
    pub quality: u32,
}

/// An active skill of a skill group with the effects that apply to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveSkillEffects {
    /// The active effect, then the supports that apply, in upstream order.
    pub effects: Vec<SkillEffect>,
    /// The active effect of the skill that the main minion uses. `None` for a skill that
    /// summons no minion.
    pub minion: Option<SkillEffect>,
}

/// The gems of a skill group and its active skills (`AddSocketGroupTooltip`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupGemStates {
    /// The state of each gem, in gem order.
    pub gems: Vec<GemState>,
    /// The active skills that do something, in skill order.
    pub active_skills: Vec<ActiveSkillEffects>,
}
