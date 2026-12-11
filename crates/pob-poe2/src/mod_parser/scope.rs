//! What a phrase of a line adds to the modifiers of the line: names, flags, tags, and a target.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag};

/// Who gets the modifiers of a line. The first variant wins when phrases of a line disagree.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Target {
    /// The auras of the player get the modifiers.
    OwnAuras {
        /// Only the auras of Banner skills.
        banners_only: bool,
    },
    /// An extra aura of the player gives the modifiers.
    Aura,
    /// Minions.
    Minions,
    /// The skills that the tag selects.
    Skill(Box<ModTag>),
    /// Enemies.
    Enemies,
}

impl Target {
    const fn priority(&self) -> u8 {
        match self {
            Self::OwnAuras { .. } => 0,
            Self::Aura => 1,
            Self::Minions => 2,
            Self::Skill(_) => 3,
            Self::Enemies => 4,
        }
    }
}

/// The effect of one phrase, or of all phrases of a line.
#[derive(Debug, Clone, Default)]
pub(super) struct Scope {
    pub(super) names: Vec<String>,
    pub(super) flags: ModFlags,
    pub(super) keyword_flags: KeywordFlags,
    pub(super) tags: Vec<ModTag>,
    /// Text after each modifier name.
    pub(super) suffix: Option<&'static str>,
    pub(super) target: Option<Target>,
    /// Tags of the list modifier that holds a modifier of minions or enemies.
    pub(super) outer_tags: Vec<ModTag>,
    /// An extra aura affects allies and not the player.
    pub(super) only_allies: bool,
    /// The first tag of a modifier of enemies reads the enemy.
    pub(super) enemy_actor: bool,
}

/// A scope that names the modifiers.
pub(super) fn names(names: &[&str]) -> Scope {
    Scope {
        names: names.iter().map(|name| (*name).to_owned()).collect(),
        ..Scope::default()
    }
}

impl Scope {
    /// Adds the flags, tags, and target of `other`. The names stay.
    pub(super) fn merge(&mut self, other: Self) {
        self.flags |= other.flags;
        self.keyword_flags |= other.keyword_flags;
        self.tags.extend(other.tags);
        self.suffix = other.suffix.or(self.suffix);
        self.outer_tags.extend(other.outer_tags);
        self.only_allies |= other.only_allies;
        self.enemy_actor |= other.enemy_actor;
        if let Some(target) = other.target {
            self.aim(target);
        }
    }

    fn aim(&mut self, target: Target) {
        let first = self
            .target
            .as_ref()
            .is_none_or(|old| target.priority() <= old.priority());
        if first {
            self.target = Some(target);
        }
    }

    fn aimed(mut self, target: Target) -> Self {
        self.aim(target);
        self
    }

    pub(super) fn flags(mut self, flags: ModFlags) -> Self {
        self.flags |= flags;
        self
    }

    pub(super) fn keywords(mut self, keyword_flags: KeywordFlags) -> Self {
        self.keyword_flags |= keyword_flags;
        self
    }

    pub(super) fn tag(mut self, tag: ModTag) -> Self {
        self.tags.push(tag);
        self
    }

    pub(super) const fn suffix(mut self, suffix: &'static str) -> Self {
        self.suffix = Some(suffix);
        self
    }

    pub(super) fn outer_tag(mut self, tag: ModTag) -> Self {
        self.outer_tags.push(tag);
        self
    }

    pub(super) fn for_minions(self) -> Self {
        self.aimed(Target::Minions)
    }

    pub(super) fn for_enemies(self) -> Self {
        self.aimed(Target::Enemies)
    }

    pub(super) fn for_skill(self, tag: ModTag) -> Self {
        self.aimed(Target::Skill(Box::new(tag)))
    }

    pub(super) fn for_own_auras(self) -> Self {
        self.aimed(Target::OwnAuras {
            banners_only: false,
        })
    }

    pub(super) fn for_own_banners(self) -> Self {
        self.aimed(Target::OwnAuras { banners_only: true })
    }

    pub(super) fn for_aura(self) -> Self {
        self.aimed(Target::Aura)
    }

    pub(super) const fn only_allies(mut self) -> Self {
        self.only_allies = true;
        self
    }

    pub(super) const fn on_enemy_actor(mut self) -> Self {
        self.enemy_actor = true;
        self
    }
}
