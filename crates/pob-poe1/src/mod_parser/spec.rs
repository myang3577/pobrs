//! Compact, constant table entries that build `pob_core` tags and flags.

use pob_core::mod_db::{
    ItemConditionTag, ModTag, MultiplierTag, MultiplierThresholdTag, PerStatTag, SkillNameTag,
    StatThresholdTag,
};

use super::scan::Phrase;

/// `PoE 1` weapon class bits that `pob_core::mod_db::ModFlags` leaves to the game crate.
pub(crate) const WEAPON_MELEE: u64 = 0x0400_0000;
/// Ranged weapon class bit.
pub(crate) const WEAPON_RANGED: u64 = 0x0800_0000;
/// One-handed weapon class bit.
pub(crate) const WEAPON_1H: u64 = 0x1000_0000;
/// Two-handed weapon class bit.
pub(crate) const WEAPON_2H: u64 = 0x2000_0000;

/// `PoE 1` skill type ids from `Data/Global.lua`.
pub(super) mod skill_type {
    /// Attack skills.
    pub(in crate::mod_parser) const ATTACK: u32 = 1;
    /// Spell skills.
    pub(in crate::mod_parser) const SPELL: u32 = 2;
    /// Projectile skills.
    pub(in crate::mod_parser) const PROJECTILE: u32 = 3;
    /// Triggered skills.
    pub(in crate::mod_parser) const TRIGGERED: u32 = 37;
    /// Aura skills.
    pub(in crate::mod_parser) const AURA: u32 = 39;
    /// Projectile attack skills (`SkillType.RangedAttack`).
    pub(in crate::mod_parser) const RANGED_ATTACK: u32 = 41;
    /// Golem skills.
    pub(in crate::mod_parser) const GOLEM: u32 = 51;
    /// Herald skills.
    pub(in crate::mod_parser) const HERALD: u32 = 52;
    /// Skills that apply a curse.
    pub(in crate::mod_parser) const APPLIES_CURSE: u32 = 69;
    /// Skills that summon totems.
    pub(in crate::mod_parser) const SUMMONS_TOTEM: u32 = 26;
    /// Skills used by mines.
    pub(in crate::mod_parser) const REMOTE_MINED: u32 = 36;
    /// Skills used by traps.
    pub(in crate::mod_parser) const TRAPPED: u32 = 33;
    /// Channelling skills.
    pub(in crate::mod_parser) const CHANNEL: u32 = 48;
    /// Melee skills.
    pub(in crate::mod_parser) const MELEE: u32 = 20;
    /// Melee single-target strike skills.
    pub(in crate::mod_parser) const MELEE_SINGLE_TARGET: u32 = 21;
    /// Vaal skills.
    pub(in crate::mod_parser) const VAAL: u32 = 38;
    /// Travel skills.
    pub(in crate::mod_parser) const TRAVEL: u32 = 79;
    /// Skills with a duration.
    pub(in crate::mod_parser) const DURATION: u32 = 9;
    /// Skills that reserve mana or life.
    pub(in crate::mod_parser) const HAS_RESERVATION: u32 = 12;
    /// Retaliation skills.
    pub(in crate::mod_parser) const RETALIATION: u32 = 121;
    /// Hex skills.
    pub(in crate::mod_parser) const HEX: u32 = 97;
    /// Mark skills.
    pub(in crate::mod_parser) const MARK: u32 = 98;
    /// Skills whose totems are ballistae.
    pub(in crate::mod_parser) const TOTEMS_ARE_BALLISTAE: u32 = 114;
    /// Brand skills (`SkillType.Brand`).
    pub(in crate::mod_parser) const BRAND: u32 = 65;
    /// Warcry skills.
    pub(in crate::mod_parser) const WARCRY: u32 = 63;
    /// Blessing skills.
    pub(in crate::mod_parser) const BLESSING: u32 = 108;
}

/// A tag described by constants.
#[derive(Debug, Clone, Copy)]
pub(super) enum TagSpec {
    /// `GlobalEffect` `"Global"` marker (marks modifier as non-local).
    Global,
    /// `Condition` that must hold.
    Cond(&'static str),
    /// `Condition` that must not hold.
    NotCond(&'static str),
    /// `ConditionList` where any listed condition must hold.
    CondList(&'static [&'static str]),
    /// `Multiplier` tag.
    Mult(&'static str),
    /// `Multiplier` tag summing multiple multiplier variables.
    MultList(&'static [&'static str]),
    /// `ActorCondition` on the enemy.
    EnemyCond(&'static str),
    /// `PerStat` tag.
    PerStat(&'static str),
    /// `StatThreshold` with a lower bound.
    StatAtLeast(&'static str, f64),
    /// `StatThreshold` with an upper bound.
    StatAtMost(&'static str, f64),
    /// `MultiplierThreshold` with an upper bound.
    MultAtMost(&'static str, f64),
    /// `MultiplierThreshold` with a lower bound.
    MultAtLeast(&'static str, f64),
    /// `SkillType` tag that must be present.
    Skill(u32),
    /// `SkillType` tag that must be absent.
    NotSkill(u32),
    /// `SkillName` tag with the skill names and whether transfigured versions match.
    SkillName(&'static [&'static str], bool),
    /// `SlotName` tag restricting to a specific equipment slot.
    SlotName(&'static str),
    /// `SlotNumber` tag restricting to a weapon slot number.
    SlotNumber(u32),
    /// `ItemCondition` checking for a modifier substring in a slot.
    ItemSearch(&'static str, &'static str, bool),
}

impl TagSpec {
    /// Builds the `pob_core` tag.
    pub(super) fn to_tag(self) -> ModTag {
        match self {
            Self::Global => ModTag::GlobalEffect {
                effect_type: "Global".to_owned(),
                effect_name: String::new(),
            },
            Self::Cond(var) => ModTag::condition(var),
            Self::NotCond(var) => ModTag::not_condition(var),
            Self::CondList(vars) => ModTag::ConditionList {
                var_list: vars.iter().map(|v| (*v).to_owned()).collect(),
                neg: false,
            },
            Self::Mult(var) => ModTag::multiplier(var),
            Self::MultList(vars) => ModTag::Multiplier(MultiplierTag {
                var_list: vars.iter().map(|v| (*v).to_owned()).collect(),
                ..MultiplierTag::default()
            }),
            Self::EnemyCond(var) => ModTag::ActorCondition {
                actor: Some("enemy".to_owned()),
                var: Some(var.to_owned()),
                neg: false,
            },
            Self::PerStat(stat) => ModTag::PerStat(PerStatTag {
                stat: stat.to_owned(),
                ..PerStatTag::default()
            }),
            Self::StatAtLeast(stat, threshold) => threshold_tag(stat, threshold, false),
            Self::StatAtMost(stat, threshold) => threshold_tag(stat, threshold, true),
            Self::MultAtMost(var, threshold) => {
                ModTag::MultiplierThreshold(MultiplierThresholdTag {
                    var: var.to_owned(),
                    threshold: Some(threshold),
                    upper: true,
                    ..MultiplierThresholdTag::default()
                })
            }
            Self::MultAtLeast(var, threshold) => {
                ModTag::MultiplierThreshold(MultiplierThresholdTag {
                    var: var.to_owned(),
                    threshold: Some(threshold),
                    ..MultiplierThresholdTag::default()
                })
            }
            Self::Skill(skill_type) => ModTag::SkillType {
                skill_type,
                neg: false,
            },
            Self::NotSkill(skill_type) => ModTag::SkillType {
                skill_type,
                neg: true,
            },
            Self::SkillName(names, include_transfigured) => ModTag::SkillName(SkillNameTag {
                skill_names: names.iter().map(|n| (*n).to_owned()).collect(),
                include_transfigured,
                ..SkillNameTag::default()
            }),
            Self::SlotName(slot_name) => ModTag::SlotName {
                slot_name: slot_name.to_owned(),
                neg: false,
            },
            Self::SlotNumber(num) => ModTag::SlotNumber { num },
            Self::ItemSearch(slot, needle, neg) => ModTag::ItemCondition(ItemConditionTag {
                item_slot: slot.to_owned(),
                search_cond: Some(needle.to_owned()),
                neg,
                ..ItemConditionTag::default()
            }),
        }
    }
}

fn threshold_tag(stat: &str, threshold: f64, upper: bool) -> ModTag {
    ModTag::StatThreshold(StatThresholdTag {
        stat: stat.to_owned(),
        threshold,
        upper,
        threshold_stat: None,
    })
}

/// How a modifier wraps into an aura or aura-effect modifier (`newAura` / `addToAura`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum AuraWrap {
    #[default]
    None,
    PlayerAndAllies,
    OnlyAllies,
    ExtraAuraEffect,
    /// `applyToEnemy`: the modifier applies to the enemy (`EnemyModifier`).
    EnemyModifier,
    /// `applyToEnemy` + `actorEnemy`: applies to the enemy and tags its first inner tag with
    /// `actor = "enemy"` (`ModParser.lua:7113-7117`).
    EnemyModifierActorEnemy,
    /// `addToMinion`: the modifier applies to the player's minions (`MinionModifier`).
    MinionModifier,
    /// `addToSkill`: the modifier applies to the skills socketed in the item (`ExtraSkillMod`).
    SocketedSkill,
    /// `addToSkill` for socketed gems with a keyword, such as `socketed spells have`.
    SocketedKeyword(&'static str),
}

/// Entry of the modifier name table (`modNameList`).
#[derive(Debug, Clone, Copy)]
pub(super) struct NameEntry {
    /// Text of the name.
    pub phrase: &'static str,
    /// Stat names the text expands to.
    pub names: &'static [&'static str],
    /// Mod flag bits added to the modifier.
    pub flags: u64,
    /// Keyword flag bits added to the modifier.
    pub keywords: u64,
    /// Tags added to the modifier.
    pub tags: &'static [TagSpec],
    /// Aura wrapping mode.
    pub aura: AuraWrap,
}

impl NameEntry {
    /// Creates an entry without flags or tags.
    pub(super) const fn new(phrase: &'static str, names: &'static [&'static str]) -> Self {
        Self {
            phrase,
            names,
            flags: 0,
            keywords: 0,
            tags: &[],
            aura: AuraWrap::None,
        }
    }

    /// Creates an entry that has no names, for the flag and tag tables.
    pub(super) const fn flag(phrase: &'static str) -> Self {
        Self::new(phrase, &[])
    }

    /// Sets mod flag bits.
    pub(super) const fn flags(mut self, flags: u64) -> Self {
        self.flags = flags;
        self
    }

    /// Sets keyword flag bits.
    pub(super) const fn keywords(mut self, keywords: u64) -> Self {
        self.keywords = keywords;
        self
    }

    /// Sets tags.
    pub(super) const fn tags(mut self, tags: &'static [TagSpec]) -> Self {
        self.tags = tags;
        self
    }

    /// Sets aura wrapping mode.
    pub(super) const fn aura(mut self, aura: AuraWrap) -> Self {
        self.aura = aura;
        self
    }
}

impl Phrase for NameEntry {
    fn phrase(&self) -> &'static str {
        self.phrase
    }
}

/// Entry of a flag, pre-flag, or tag table: a phrase that adds flags and tags, without names.
pub(super) type FlagEntry = NameEntry;

/// Entry mapping a phrase to a plain string (suffix, penetration, and resource tables).
#[derive(Debug, Clone, Copy)]
pub(super) struct TextEntry(pub &'static str, pub &'static [&'static str]);

impl Phrase for TextEntry {
    fn phrase(&self) -> &'static str {
        self.0
    }
}
