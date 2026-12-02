//! Compact, constant table entries that build `pob_core` tags and flags.

use pob_core::mod_db::{ModTag, PerStatTag, StatThresholdTag};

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
    /// Aura skills.
    pub(in crate::mod_parser) const AURA: u32 = 39;
    /// Skills that apply a curse.
    pub(in crate::mod_parser) const APPLIES_CURSE: u32 = 69;
    /// Triggered skills.
    pub(in crate::mod_parser) const TRIGGERED: u32 = 37;
    /// Skills that summon totems.
    pub(in crate::mod_parser) const SUMMONS_TOTEM: u32 = 26;
    /// Skills used by mines.
    pub(in crate::mod_parser) const REMOTE_MINED: u32 = 36;
    /// Skills used by traps.
    pub(in crate::mod_parser) const TRAPPED: u32 = 33;
    /// Channelling skills.
    pub(in crate::mod_parser) const CHANNEL: u32 = 48;
}

/// A tag described by constants.
#[derive(Debug, Clone, Copy)]
pub(super) enum TagSpec {
    /// `Condition` that must hold.
    Cond(&'static str),
    /// `Condition` that must not hold.
    NotCond(&'static str),
    /// `Multiplier` tag.
    Mult(&'static str),
    /// `ActorCondition` on the enemy.
    EnemyCond(&'static str),
    /// `PerStat` tag.
    PerStat(&'static str),
    /// `StatThreshold` with a lower bound.
    StatAtLeast(&'static str, f64),
    /// `StatThreshold` with an upper bound.
    StatAtMost(&'static str, f64),
    /// `SkillType` tag that must be present.
    Skill(u32),
    /// `SkillType` tag that must be absent.
    NotSkill(u32),
}

impl TagSpec {
    /// Builds the `pob_core` tag.
    pub(super) fn to_tag(self) -> ModTag {
        match self {
            Self::Cond(var) => ModTag::condition(var),
            Self::NotCond(var) => ModTag::not_condition(var),
            Self::Mult(var) => ModTag::multiplier(var),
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
            Self::Skill(skill_type) => ModTag::SkillType {
                skill_type,
                neg: false,
            },
            Self::NotSkill(skill_type) => ModTag::SkillType {
                skill_type,
                neg: true,
            },
        }
    }
}

fn threshold_tag(stat: &str, threshold: f64, upper: bool) -> ModTag {
    ModTag::StatThreshold(StatThresholdTag {
        stat: stat.to_owned(),
        threshold,
        upper,
    })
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
