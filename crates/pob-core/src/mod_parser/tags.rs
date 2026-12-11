//! Short constructors of tags for the parser tables.

use crate::mod_db::{ItemScope, ModTag, MultiplierTag, PerStatTag, PercentStatTag, SocketSpec};

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

/// The query is for `actor`.
#[must_use]
pub fn on_actor(actor: &str) -> ModTag {
    ModTag::ActorCondition {
        actor: Some(actor.to_owned()),
        var: None,
        neg: false,
    }
}

/// A condition of another actor.
#[must_use]
pub fn actor_condition(actor: &str, var: &str) -> ModTag {
    ModTag::ActorCondition {
        actor: Some(actor.to_owned()),
        var: Some(var.to_owned()),
        neg: false,
    }
}

/// A condition of the enemy.
#[must_use]
pub fn enemy_condition(var: &str) -> ModTag {
    actor_condition("enemy", var)
}

/// Scales by the sum of several multipliers.
#[must_use]
pub fn multipliers(vars: &[&str]) -> ModTag {
    ModTag::Multiplier(MultiplierTag {
        var_list: owned(vars),
        ..MultiplierTag::default()
    })
}

/// Scales by a stat.
#[must_use]
pub fn per_stat(stat: &str) -> ModTag {
    ModTag::PerStat(PerStatTag {
        stat: stat.to_owned(),
        ..PerStatTag::default()
    })
}

/// Scales by the sum of several stats.
#[must_use]
pub fn per_stats(stats: &[&str]) -> ModTag {
    ModTag::PerStat(PerStatTag {
        stat_list: owned(stats),
        ..PerStatTag::default()
    })
}

/// Scales by a percentage of a stat.
#[must_use]
pub fn percent_stat(stat: &str, percent: f64) -> ModTag {
    ModTag::PercentStat(PercentStatTag {
        stat: stat.to_owned(),
        percent: Some(percent),
        ..PercentStatTag::default()
    })
}

/// Caps the sum of the modifiers that share `key`.
#[must_use]
pub fn global_limit(limit: f64, key: &str) -> ModTag {
    ModTag::GlobalLimit {
        limit,
        key: key.to_owned(),
    }
}

/// Optional fields of a tag. A tag that does not have the field stays unchanged.
pub trait TagFields: Sized {
    /// Inverts the result.
    #[must_use]
    fn negated(self) -> Self;
    /// The threshold is the highest accepted value.
    #[must_use]
    fn upper(self) -> Self;
    /// Reads the condition, multiplier, or stat from another actor.
    #[must_use]
    fn actor(self, actor: &str) -> Self;
    /// Divides the multiplier or stat.
    #[must_use]
    fn div(self, div: f64) -> Self;
    /// Limits the multiplier or stat.
    #[must_use]
    fn limit(self, limit: f64) -> Self;
    /// The limit is the multiplier `var`.
    #[must_use]
    fn limit_var(self, var: &str) -> Self;
    /// The limit applies to the scaled value.
    #[must_use]
    fn limit_total(self) -> Self;
    /// The limit is a lower bound of the scaled value.
    #[must_use]
    fn limit_neg_total(self) -> Self;
    /// Rounds the scaled stat down before it multiplies the value.
    #[must_use]
    fn floor(self) -> Self;
    /// The socketed gem has a keyword.
    #[must_use]
    fn keyword(self, keyword: &str) -> Self;
    /// The socket has a color.
    #[must_use]
    fn color(self, color: &str) -> Self;
    /// The gem is in one of the sockets.
    #[must_use]
    fn sockets(self, sockets: SocketSpec) -> Self;
    /// The item has a rarity.
    #[must_use]
    fn rarity(self, rarity: &str) -> Self;
    /// A modifier line of the item contains a text.
    #[must_use]
    fn search(self, text: &str) -> Self;
    /// The item is corrupted.
    #[must_use]
    fn corrupted(self) -> Self;
    /// Which items to check.
    #[must_use]
    fn scope(self, scope: ItemScope) -> Self;
    /// Skips the item that has the modifier.
    #[must_use]
    fn excluding_self(self) -> Self;
}

impl TagFields for ModTag {
    fn negated(mut self) -> Self {
        match &mut self {
            Self::Condition { neg, .. }
            | Self::ConditionList { neg, .. }
            | Self::ActorCondition { neg, .. }
            | Self::ActorConditionList { neg, .. }
            | Self::SkillType { neg, .. }
            | Self::SkillTypeList { neg, .. }
            | Self::SlotName { neg, .. }
            | Self::SlotNameList { neg, .. }
            | Self::BaseFlag { neg, .. } => *neg = true,
            Self::SkillName(tag) => tag.neg = true,
            Self::ItemCondition(tag) => tag.neg = true,
            _ => {}
        }
        self
    }

    fn upper(mut self) -> Self {
        match &mut self {
            Self::StatThreshold(tag) => tag.upper = true,
            Self::MultiplierThreshold(tag) => tag.upper = true,
            _ => {}
        }
        self
    }

    fn actor(mut self, name: &str) -> Self {
        let name = Some(name.to_owned());
        match &mut self {
            Self::ActorCondition { actor, .. } => *actor = name,
            Self::Multiplier(tag) => tag.actor = name,
            Self::PerStat(tag) => tag.actor = name,
            Self::PercentStat(tag) => tag.actor = name,
            Self::MultiplierThreshold(tag) => tag.actor = name,
            _ => {}
        }
        self
    }

    fn div(mut self, div: f64) -> Self {
        match &mut self {
            Self::Multiplier(tag) => tag.div = Some(div),
            Self::PerStat(tag) => tag.div = Some(div),
            _ => {}
        }
        self
    }

    fn limit(mut self, limit: f64) -> Self {
        match &mut self {
            Self::Multiplier(tag) => tag.limit = Some(limit),
            Self::PerStat(tag) => tag.limit = Some(limit),
            Self::PercentStat(tag) => tag.limit = Some(limit),
            _ => {}
        }
        self
    }

    fn limit_var(mut self, var: &str) -> Self {
        match &mut self {
            Self::Multiplier(tag) => tag.limit_var = Some(var.to_owned()),
            Self::PerStat(tag) => tag.limit_var = Some(var.to_owned()),
            _ => {}
        }
        self
    }

    fn limit_total(mut self) -> Self {
        match &mut self {
            Self::Multiplier(tag) => tag.limit_total = true,
            Self::PerStat(tag) => tag.limit_total = true,
            Self::PercentStat(tag) => tag.limit_total = true,
            _ => {}
        }
        self
    }

    fn limit_neg_total(mut self) -> Self {
        if let Self::Multiplier(tag) = &mut self {
            tag.limit_neg_total = true;
        }
        self
    }

    fn floor(mut self) -> Self {
        if let Self::PercentStat(tag) = &mut self {
            tag.floor = true;
        }
        self
    }

    fn keyword(mut self, keyword: &str) -> Self {
        if let Self::SocketedIn(tag) = &mut self {
            tag.keyword = Some(keyword.to_owned());
        }
        self
    }

    fn color(mut self, color: &str) -> Self {
        if let Self::SocketedIn(tag) = &mut self {
            tag.socket_color = Some(color.to_owned());
        }
        self
    }

    fn sockets(mut self, sockets: SocketSpec) -> Self {
        if let Self::SocketedIn(tag) = &mut self {
            tag.sockets = Some(sockets);
        }
        self
    }

    fn rarity(mut self, rarity: &str) -> Self {
        if let Self::ItemCondition(tag) = &mut self {
            tag.rarity_cond = Some(rarity.to_owned());
        }
        self
    }

    fn search(mut self, text: &str) -> Self {
        if let Self::ItemCondition(tag) = &mut self {
            tag.search_cond = Some(text.to_owned());
        }
        self
    }

    fn corrupted(mut self) -> Self {
        if let Self::ItemCondition(tag) = &mut self {
            tag.corrupted_cond = Some(true);
        }
        self
    }

    fn scope(mut self, scope: ItemScope) -> Self {
        if let Self::ItemCondition(tag) = &mut self {
            tag.scope = scope;
        }
        self
    }

    fn excluding_self(mut self) -> Self {
        if let Self::ItemCondition(tag) = &mut self {
            tag.exclude_self = true;
        }
        self
    }
}
