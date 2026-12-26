//! Gem and granted effect (skill) types of a game data bundle.

mod support_context;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::constants::{SkillStatMapping, StatModTemplate};

/// Gem lists that offer a gem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GemListing {
    /// Every gem list.
    Listed,
    /// The list of imbued supports only (`PoE` 1).
    Imbued,
    /// The list of gems, when the user asks for gems that the game does not drop any more.
    Legacy,
    /// No list: a gem that only items or the passive tree grant.
    Hidden,
}

/// A gem that grants one or two skills.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GemDef {
    /// Upstream gem id, for example `Metadata/Items/Gems/SkillGemFireball`. Unique in a bundle.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Id of the gem in the game (`gameId`), for example `Metadata/Items/Gems/SkillGemFireball`.
    pub game_id: String,
    /// Id of the [`SkillDef`] the gem grants.
    pub granted_effect_id: String,
    /// Id of the second [`SkillDef`] the gem grants, for example for Vaal gems.
    pub secondary_granted_effect_id: Option<String>,
    /// Ids of further [`SkillDef`]s the gem grants (`PoE 2` `additionalGrantedEffectId1..n`), in
    /// upstream order.
    pub additional_granted_effect_ids: Vec<String>,
    /// Upstream `grantedEffectDisplayOrder` (`PoE 2`): the order of the skills that the gem
    /// grants, as 0-based indexes into the granted effect followed by the additional ones. Empty
    /// for a gem that keeps that order.
    pub granted_effect_display_order: Vec<usize>,
    /// Sorted gem tags.
    pub tags: Vec<String>,
    /// Support gem family, when upstream assigns one (`PoE` 2).
    pub gem_family: Option<String>,
    /// Upstream `tagString`: the tags as the gem tooltip shows them. Empty when the gem has none.
    pub tag_string: String,
    /// Upstream `gemType` (`PoE` 2), for example `Spell` or `Support`.
    pub gem_type: Option<String>,
    /// Upstream `Tier` (`PoE` 2): the tier of the uncut gem that the gem needs.
    pub tier: Option<u32>,
    /// Upstream `weaponRequirements` (`PoE` 2): the weapons that the skill needs, as text.
    pub weapon_requirements: Option<String>,
    /// Upstream `secondaryEffectName` (`PoE` 1): the tooltip title of the second skill.
    pub secondary_effect_name: Option<String>,
    /// Strength requirement weight.
    pub req_str: u32,
    /// Dexterity requirement weight.
    pub req_dex: u32,
    /// Intelligence requirement weight.
    pub req_int: u32,
    /// Maximum level without bonuses.
    pub natural_max_level: u32,
    /// True for support gems.
    pub is_support: bool,
    /// Upstream `isLineage` of the granted effect (`PoE` 2 supports): a lineage support, which
    /// only a limited number of groups can have.
    pub is_lineage: bool,
    /// Gem lists that offer the gem.
    pub listing: GemListing,
}

impl GemDef {
    /// Level of the Uncut Support Gem that makes the support (`PoE` 2). `None` for a skill gem, a
    /// lineage support, and a support that no uncut gem makes (tier 0).
    #[must_use]
    pub fn uncut_support_level(&self) -> Option<u32> {
        self.tier
            .filter(|tier| self.is_support && !self.is_lineage && *tier > 0)
    }
}

/// A resource of skill costs (`Data/Costs.lua`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CostDef {
    /// Upstream resource name, for example `ManaPerMinute`.
    pub resource: String,
    /// Tooltip text with a `{0}` placeholder for the amount, for example `{0} Mana per second`.
    pub text: String,
    /// Divisor of the cost amount: `60` for a cost per minute that shows per second.
    pub divisor: f64,
}

/// Per-level skill data that does not depend on the stat set.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SkillLevelDef {
    /// Gem level, starting at 1.
    pub level: u32,
    /// Required character level.
    pub level_requirement: u32,
    /// Base critical strike chance in percent.
    pub crit_chance: Option<f64>,
    /// Damage effectiveness multiplier.
    pub damage_effectiveness: Option<f64>,
    /// Base damage multiplier.
    pub base_multiplier: Option<f64>,
    /// Attack speed multiplier.
    pub attack_speed_multiplier: Option<f64>,
    /// Extra weapon attack time in seconds, before the skill's attack speed multiplier (`PoE 2`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub additional_attack_time: Option<f64>,
    /// More damage modifier of the level in player versus player combat, in percent.
    #[serde(deserialize_with = "Option::deserialize")]
    pub pvp_damage_multiplier: Option<f64>,
    /// Fixed attack time in milliseconds (`PoE 2`). Upstream uses it as the base attack time of
    /// shield attacks, in place of the weapon attack time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_time: Option<f64>,
    /// Cooldown in seconds.
    pub cooldown: Option<f64>,
    /// Number of uses the skill stores while on cooldown.
    pub stored_uses: Option<u32>,
    /// Stored uses of a Vaal skill.
    #[serde(deserialize_with = "Option::deserialize")]
    pub vaal_stored_uses: Option<u32>,
    /// Soul gain prevention time of a Vaal skill, in seconds.
    #[serde(deserialize_with = "Option::deserialize")]
    pub soul_prevention_duration: Option<f64>,
    /// Support gem cost multiplier in percent over 100. Upstream turns it into
    /// `SupportManaMultiplier`.
    #[serde(default)]
    pub mana_multiplier: Option<f64>,
    /// Interpolation type of each stat value (`PoE 1`: the level row holds the stat values).
    /// Upstream `CalcTools` interpolates types `2` and `3` between levels.
    pub stat_interpolation: Vec<u8>,
    /// Costs by upstream resource name, for example `Mana`.
    pub cost: BTreeMap<String, f64>,
    /// Reservations by upstream key, for example `spiritReservationFlat`.
    pub reservation: BTreeMap<String, f64>,
}

/// A constant stat of a stat set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConstantStat {
    /// Stat key.
    pub key: String,
    /// Stat value.
    pub value: f64,
}

/// Values of a stat set at one level.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatLevelDef {
    /// Gem level, starting at 1.
    pub level: u32,
    /// Monster level used to scale the damage (`PoE 2`).
    pub actor_level: Option<f64>,
    /// Base critical strike chance in percent that the stat set sets (`PoE 2`). Upstream copies
    /// the stat set level row over the skill level row, so it replaces
    /// [`SkillLevelDef::crit_chance`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crit_chance: Option<f64>,
    /// Base damage multiplier that the stat set sets (`PoE 2`). Upstream copies the stat set level
    /// row over the skill level row, so it replaces [`SkillLevelDef::base_multiplier`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_multiplier: Option<f64>,
    /// Interpolation type of each value, in the same order as [`StatLevelDef::values`].
    pub stat_interpolation: Vec<u8>,
    /// Values for [`StatSetDef::stat_keys`], in the same order. Has one value per key: upstream
    /// `calcLib.buildSkillInstanceStats` uses `1` for a key that has no value in the level row.
    pub values: Vec<f64>,
}

/// A group of stats of a skill. `PoE 1` skills have one stat set without a label.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatSetDef {
    /// Stat set label (`PoE 2`).
    pub label: Option<String>,
    /// Upstream `statDescriptionScope`: the [`crate::stat_descriptions::StatDescriptions`] scope
    /// that describes the stats. `PoE 1` keeps it on the skill.
    #[serde(default)]
    pub stat_description_scope: Option<String>,
    /// Base damage effectiveness.
    pub base_effectiveness: Option<f64>,
    /// Damage effectiveness gain per level.
    pub incremental_effectiveness: Option<f64>,
    /// Multiplicative effectiveness gain per actor level (`PoE` 2
    /// `damageIncrementalEffectiveness`).
    #[serde(default)]
    pub damage_incremental_effectiveness: Option<f64>,
    /// Sorted base skill flags (`baseFlags`), for example `"spell"` or `"attack"`.
    pub base_flags: Vec<String>,
    /// The stat set explicitly disables hits with `baseFlags.hit = false` (`PoE 2`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cannot_hit: bool,
    /// Upstream `infoMessage` (`PoE 2`): the note that the Calcs tab shows when the stat set is
    /// selected, such as `DPS while the drill is hitting an enemy`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub info_message: Option<String>,
    /// Keys of the level dependent stats.
    pub stat_keys: Vec<String>,
    /// Stats that do not change with level.
    pub constant_stats: Vec<ConstantStat>,
    /// Stat values for each level.
    pub levels: Vec<StatLevelDef>,
    /// Skill-local `statMap`. Its entries replace the global `skill_stat_map` entries of the same
    /// stat id. `PoE 1` keeps it on the skill, `PoE 2` on each stat set.
    pub stat_map: BTreeMap<String, SkillStatMapping>,
    /// Upstream `baseMods` of the stat set (`PoE 2`): fixed modifiers added to the skill. Empty
    /// for `PoE 1`, which keeps them on [`SkillDef::base_mods`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub base_mods: Vec<StatModTemplate>,
}

/// A stat that gem quality adds to a skill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QualityStatDef {
    /// Stat key.
    pub stat: String,
    /// Stat value for each 1% of quality. Upstream truncates `per_quality * quality` toward zero.
    pub per_quality: f64,
    /// Upstream `statSetIndexes` (`PoE 2`, 0-based): the stat sets the stat applies to. Empty if
    /// upstream does not restrict the stat.
    pub stat_set_indexes: Vec<u32>,
}

/// Whether an effect can be an active skill of its socket group (upstream `hideFromSideBar`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SideBar {
    /// The effect is an active skill.
    #[default]
    Show,
    /// The effect is not an active skill (`PoE 2`).
    Hide,
}

macro_rules! skill_def {
    ($($(#[$meta:meta])* pub $field:ident : $ty:ty,)*) => {
        /// A granted effect: an active skill or a support.
        #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
        #[serde(from = "RawSkillDef")]
        pub struct SkillDef {
            $(
                $(#[$meta])*
                pub $field: $ty,
            )*
        }

        #[derive(Deserialize)]
        struct RawSkillDef {
            $(
                $(#[$meta])*
                $field: $ty,
            )*
        }

        impl From<RawSkillDef> for SkillDef {
            fn from(raw: RawSkillDef) -> Self {
                let mut skill = Self {
                    $( $field: raw.$field, )*
                };
                support_context::normalize(&mut skill);
                skill
            }
        }
    };
}

skill_def! {
    /// Upstream granted effect id. Unique in a bundle.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Upstream `description`: what the skill does.
    pub description: Option<String>,
    /// Upstream `flavourText`: the lines of the flavor text of the gem.
    #[serde(rename = "flavour_text")]
    pub flavor_text: Vec<String>,
    /// Upstream `legacy`: the gem exists only in the Standard league.
    pub legacy: bool,
    /// Upstream `hidden` (`PoE` 2): an effect that the gem tooltip does not describe in full.
    pub hidden: bool,
    /// Upstream `supportContext` (`PoE` 2): `"attack"` or `"spell"` for supports that grant both
    /// versions of a skill. Extracted from the `(<<support_context_...>>)` suffix when loading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support_context: Option<String>,
    /// True for support effects.
    pub is_support: bool,
    /// Upstream `color`: the socket color of the effect. `None` for effects without a color.
    /// `PoE` 2 reads the gem color of the client (`SkillGems.GemColour`).
    #[serde(deserialize_with = "Option::deserialize")]
    pub color: Option<GemColor>,
    /// Cast time in seconds.
    pub cast_time: Option<f64>,
    /// Base damage effectiveness, from the skill or its first stat set.
    pub base_effectiveness: Option<f64>,
    /// Damage effectiveness gain per level, from the skill or its first stat set.
    pub incremental_effectiveness: Option<f64>,
    /// Damage effectiveness at the first level.
    pub damage_effectiveness: Option<f64>,
    /// Sorted skill type names.
    pub skill_types: Vec<String>,
    /// Skill types a support needs. Order is significant: it can contain `AND`, `OR`, and `NOT`.
    pub require_skill_types: Vec<String>,
    /// Skill types a support adds to the supported skill.
    pub add_skill_types: Vec<String>,
    /// Skill types a support cannot support.
    pub exclude_skill_types: Vec<String>,
    /// Per-level data, sorted by level.
    pub levels: Vec<SkillLevelDef>,
    /// Stats that gem quality adds, in upstream order.
    pub quality_stats: Vec<QualityStatDef>,
    /// Upstream `altQualityStats` (`PoE 2`): the stats that quality adds instead of or besides
    /// [`SkillDef::quality_stats`] when the build has `GemlingQuality`.
    pub alt_quality_stats: Vec<QualityStatDef>,
    /// Stat sets of the skill. Always non-empty for `PoE 1`; may be empty for `PoE 2` skills
    /// without stat sets (such as command skills that cannot become active skills).
    pub stat_sets: Vec<StatSetDef>,
    /// Upstream `baseMods` of the granted effect (`PoE 1`): fixed modifiers added to the skill,
    /// for example `flag("auraCannotAffectSelf")` or `skill("buffAllies", true)`. Empty for
    /// `PoE 2`, which keeps them on [`StatSetDef::base_mods`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub base_mods: Vec<StatModTemplate>,
    /// Upstream `plusVersionOf` (`PoE 1` supports): id of the base support that this support
    /// (for example an Awakened support) replaces when both apply to a group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plus_version_of: Option<String>,
    /// Upstream `gemFamily` (`PoE` 2 supports): only one support of a family applies to a group.
    pub gem_families: Vec<String>,
    /// Upstream `addFlags` of supports: sorted skill flags that the support adds to the
    /// supported skill, for example `mine`.
    pub add_flags: Vec<String>,
    /// Upstream `weaponTypes`: sorted item types of the weapons that can use the skill, or that the
    /// support needs. `"None"` is an unarmed hand. Empty for no limit.
    pub weapon_types: Vec<String>,
    /// Upstream `minionSkillTypes`: sorted skill types of the skills that the minions of the skill
    /// use.
    pub minion_skill_types: Vec<String>,
    /// Upstream `ignoreMinionTypes` (supports): true when the skill types of the minions of a skill
    /// do not let the support support the skill.
    pub ignore_minion_types: bool,
    /// Upstream `cannotBeSupported` (`PoE 1`): true when no support can support the skill.
    pub cannot_be_supported: bool,
    /// Upstream `parts` (`PoE 1` multi-part skills such as Tornado). Empty when the skill has no
    /// `parts` table.
    pub parts: Vec<SkillPartDef>,
    /// Whether the effect can be an active skill of its socket group.
    pub side_bar: SideBar,
    /// Upstream `minionList`: ids of the minion types that the skill summons.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub minion_list: Vec<String>,
    /// Upstream `minionUses`: sorted names of the slots whose items the minions of the skill use.
    pub minion_uses: Vec<String>,
    /// Upstream `minionHasItemSet`: where the items of [`SkillDef::minion_uses`] come from.
    pub minion_item_source: MinionItemSource,
    /// Upstream `addMinionList` (`PoE 1` supports): ids of the minion types that the support adds
    /// to the supported skill.
    pub add_minion_list: Vec<String>,
    /// Upstream `isTrigger` (supports): whose skills the support can support. A `PoE` 2 support
    /// with `isTrigger` triggers the skills that it supports.
    pub supported_actor: SupportedActor,
    /// Upstream `supportGemsOnly` (supports): the kind of skills that the support can support.
    pub supported_skills: SupportedSkills,
    /// Upstream `fromItem` and `fromTree`: what gives the skill to the player.
    pub origin: SkillOrigin,
    /// Upstream `skillTotemId` (`PoE` 2): `ActiveSkills.SkillTotem` key into `totem_life_mult`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_totem_id: Option<u32>,
}

/// Socket color of a granted effect (upstream `color`: 1 to 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GemColor {
    /// Strength.
    Red,
    /// Dexterity.
    Green,
    /// Intelligence.
    Blue,
    /// No attribute. A white effect matches no socket.
    White,
}

impl GemColor {
    /// The attribute of the color (upstream `skillColorMap`): `str`, `dex`, `int`, or `none`.
    #[must_use]
    pub const fn attribute(self) -> &'static str {
        match self {
            Self::Red => "str",
            Self::Green => "dex",
            Self::Blue => "int",
            Self::White => "none",
        }
    }
}

/// Where the items that the minions of a skill use come from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MinionItemSource {
    /// The items of the player.
    #[default]
    Player,
    /// The item set that the gem selects.
    ItemSet,
}

/// Actors whose skills a support can support.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportedActor {
    /// The player and its minions.
    #[default]
    Any,
    /// The player. The support triggers the skill, which it cannot do for a minion.
    Player,
}

/// Kind of skills that a support can support.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportedSkills {
    /// Skills of gems, and skills that items and passives grant.
    #[default]
    Any,
    /// Skills of gems.
    Gems,
}

/// What gives a skill to the player.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillOrigin {
    /// A gem that the player can socket.
    #[default]
    Gem,
    /// An item.
    Item,
    /// A passive node.
    Passive,
}

impl SkillDef {
    /// Display name of the skill, appending `(Attack)` or `(Spell)` when the skill has a
    /// [`SkillDef::support_context`] (`calcs.getActiveSkillDisplayName`).
    #[must_use]
    pub fn display_name(&self) -> String {
        support_context::display_name(&self.name, self.support_context.as_deref())
    }

    /// Number of parts of a multi-part skill.
    #[must_use]
    pub fn part_count(&self) -> u32 {
        u32::try_from(self.parts.len()).unwrap_or(u32::MAX)
    }

    /// Level of this skill when a minion of level `minion_level` uses it: the last one that the
    /// minion meets the requirement of.
    #[must_use]
    pub fn level_for_minion(&self, minion_level: u32) -> u32 {
        self.levels
            .iter()
            .take_while(|level| level.level_requirement <= minion_level)
            .last()
            .map_or(1, |level| level.level)
    }

    /// The level that upstream uses for `level` (`calcLib.validateGemLevel`): the level itself if
    /// the skill has it, else the level limited to the levels from 1 without a gap, else the
    /// natural maximum level of the gem, else any level of the skill.
    #[must_use]
    pub fn valid_level(&self, natural_max: Option<u32>, level: u32) -> u32 {
        let has = |level: u32| self.levels.iter().any(|def| def.level == level);
        if has(level) {
            return level;
        }
        // `#grantedEffect.levels` counts the levels from 1 up to the first gap.
        let most = u32::try_from(self.levels.len()).unwrap_or(u32::MAX);
        let count = (1..=most)
            .take_while(|level| has(*level))
            .last()
            .unwrap_or(0);
        let mut level = level.max(1);
        if count > 0 {
            level = level.min(count);
        }
        if let Some(max) = natural_max.filter(|_| !has(level)) {
            level = max;
        }
        if has(level) {
            level
        } else {
            self.levels.first().map_or(level, |def| def.level)
        }
    }
}

/// A part of a multi-part skill.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillPartDef {
    /// Display name.
    pub name: String,
    /// Skill flags that the part sets or clears, for example `area`.
    pub flags: BTreeMap<String, bool>,
}
