//! What a phrase of a line adds to the modifiers of that line.

use pob_core::mod_db::{KeywordFlags, Mod, ModFlags, ModTag};

use super::modifier::{ModFields, wrap_aura_mod, wrapped};
use super::skill_type::BANNER;
use super::tag::{TagFields, Tags, skill_type};

/// Where the modifiers of a line go, when that is not the player. A line with several uses the
/// last one in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Wrap {
    /// To the enemy (`applyToEnemy`).
    Enemy,
    /// To the enemy, with the first tag read from the enemy (`actorEnemy`).
    EnemyOfActor,
    /// To the skills that [`Part::for_skills`] selects (`addToSkill`).
    Skill,
    /// To the minions of the player (`addToMinion`).
    Minion,
    /// To the player and allies (`newAura`).
    Aura,
    /// To allies only (`newAuraOnlyAllies`).
    AllyAura,
    /// To whoever the auras of the player affect (`addToAura`).
    AuraEffect,
    /// The same for banners (`onlyAddToBanners`).
    BannerEffect,
}

/// Flags, tags, and destination that a phrase adds to the modifiers of its line.
#[derive(Debug, Clone, Default)]
pub(super) struct Part {
    flags: u64,
    keywords: u64,
    tags: Vec<ModTag>,
    /// Text added to the modifier name when the line has no other suffix (`modSuffix`).
    suffix: Option<&'static str>,
    wrap: Option<Wrap>,
    /// Tags of the modifier that holds the wrapped one (`playerTag`, `addToMinionTag`).
    outer_tags: Vec<ModTag>,
    skill_tag: Option<ModTag>,
}

pub(super) fn part() -> Part {
    Part::default()
}

impl Part {
    pub(super) const fn flags(mut self, flags: ModFlags) -> Self {
        self.flags |= flags.bits();
        self
    }

    pub(super) const fn keywords(mut self, keywords: KeywordFlags) -> Self {
        self.keywords |= keywords.bits();
        self
    }

    pub(super) fn tag(mut self, tags: impl Tags) -> Self {
        self.tags.extend(tags.into_tags());
        self
    }

    pub(super) const fn suffix(mut self, suffix: &'static str) -> Self {
        self.suffix = Some(suffix);
        self
    }

    pub(super) const fn wrap(mut self, wrap: Wrap) -> Self {
        self.wrap = Some(wrap);
        self
    }

    pub(super) fn outer_tag(mut self, tags: impl Tags) -> Self {
        self.outer_tags.extend(tags.into_tags());
        self
    }

    pub(super) fn for_skills(mut self, tag: ModTag) -> Self {
        self.skill_tag = Some(tag);
        self.wrap(Wrap::Skill)
    }

    /// Joins with a later phrase. The last suffix and skill tag win.
    pub(super) fn join(mut self, later: Self) -> Self {
        self.flags |= later.flags;
        self.keywords |= later.keywords;
        self.tags.extend(later.tags);
        self.suffix = later.suffix.or(self.suffix);
        self.wrap = self.wrap.max(later.wrap);
        self.outer_tags.extend(later.outer_tags);
        self.skill_tag = later.skill_tag.or(self.skill_tag);
        self
    }

    pub(super) fn name_suffix(&self) -> &'static str {
        self.suffix.unwrap_or_default()
    }

    /// Adds the flags and tags to `m` and wraps it for its destination.
    pub(super) fn apply(&self, m: Mod) -> Mod {
        let mut m = m
            .flags(ModFlags::from_bits(self.flags))
            .keywords(KeywordFlags::from_bits(self.keywords));
        m.tags.extend(self.tags.iter().cloned());
        let Some(wrap) = self.wrap else {
            return m;
        };
        match wrap {
            Wrap::Enemy => wrap_aura_mod(m, "EnemyModifier", false, self.outer_tags.clone()),
            Wrap::EnemyOfActor => {
                if let Some(first) = m.tags.first_mut() {
                    *first = first.clone().actor("enemy");
                }
                wrap_aura_mod(m, "EnemyModifier", false, self.outer_tags.clone())
            }
            Wrap::Skill => {
                let tags = self.skill_tag.iter().cloned().collect();
                wrap_aura_mod(m, "ExtraSkillMod", false, tags)
            }
            Wrap::Minion => wrap_aura_mod(m, "MinionModifier", false, self.outer_tags.clone()),
            Wrap::Aura | Wrap::AllyAura => {
                let tags = std::mem::take(&mut m.tags);
                wrap_aura_mod(m, "ExtraAura", wrap == Wrap::AllyAura, tags)
            }
            Wrap::AuraEffect => wrapped("ExtraAuraEffect", m),
            Wrap::BannerEffect => wrapped("ExtraAuraEffect", m).tag(skill_type(BANNER)),
        }
    }
}
