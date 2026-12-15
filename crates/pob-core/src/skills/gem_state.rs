//! The level and the quality of a gem of a build, and why it does nothing.

use serde::{Deserialize, Serialize};

/// Where a level or quality bonus comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GemBonusSource {
    /// The corruption of the gem (`PoE` 2).
    Corruption,
    /// Modifiers of the item that the gem is socketed in (`PoE` 1).
    Item,
    /// Other modifiers of items and passives.
    Global,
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
    /// Display names of the sources that grant enemy explosions (`explodeSources`). Non-empty only
    /// for the generated explosion group.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub explode_sources: Vec<String>,
    /// Whether no support applies to the skill that an item grants to the group (`noSupports`,
    /// `PoE` 1).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_supports: bool,
}

/// Display name of an explode source (`Item:<id>:<name>`, `Tree:<id>`, `Flask:<name>`,
/// `Tincture:<name>`).
#[must_use]
pub fn explode_source_name<'a>(
    source: &str,
    tree_node_name: impl FnOnce(u32) -> Option<&'a str>,
) -> String {
    if let Some((_, name)) = source
        .strip_prefix("Item:")
        .and_then(|item| item.split_once(':'))
    {
        return name.to_owned();
    }
    if let Some(id) = source
        .strip_prefix("Tree:")
        .and_then(|id| id.parse::<u32>().ok())
        && let Some(name) = tree_node_name(id)
    {
        return name.to_owned();
    }
    if let Some(name) = source
        .strip_prefix("Flask:")
        .or_else(|| source.strip_prefix("Tincture:"))
    {
        return name.to_owned();
    }
    if source.is_empty() {
        "???".to_owned()
    } else {
        source.to_owned()
    }
}

/// Resolves display names of explode sources when `group_source` is `Some("Explode")`.
#[must_use]
pub fn explode_source_names<'a>(
    group_source: Option<&str>,
    sources: &[String],
    tree_node_name: impl Fn(u32) -> Option<&'a str>,
) -> Vec<String> {
    if group_source != Some("Explode") {
        return Vec::new();
    }
    sources
        .iter()
        .map(|source| explode_source_name(source, &tree_node_name))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{explode_source_name, explode_source_names};

    #[test]
    fn resolves_item_tree_flask_and_tincture_explode_source_names() {
        let lookup = |id| (id == 42).then_some("Profane Bloom");
        assert_eq!(
            explode_source_name("Item:7:Inpulsa's Broken Heart", lookup),
            "Inpulsa's Broken Heart"
        );
        assert_eq!(explode_source_name("Tree:42", lookup), "Profane Bloom");
        assert_eq!(
            explode_source_name("Flask:Oriath's End", lookup),
            "Oriath's End"
        );
        assert_eq!(explode_source_name("Tincture:Sap", lookup), "Sap");
        assert_eq!(explode_source_name("", lookup), "???");
        assert_eq!(
            explode_source_names(Some("Explode"), &["Tree:42".to_owned()], lookup),
            vec!["Profane Bloom"]
        );
        assert_eq!(
            explode_source_names(None, &["Tree:42".to_owned()], lookup),
            Vec::<String>::new()
        );
    }
}
