//! Queries for the modifiers that a cell of the Calcs tab shows.

use std::collections::BTreeMap;

use super::config::EvalConfig;
use super::flags::{KeywordFlags, ModFlags};
use super::store::ModStore;
use super::types::ModType;
use crate::breakdown::{BreakdownEntry, StatBreakdown};

/// Types of modifiers in a query without a type.
const NUMERIC_TYPES: [ModType; 6] = [
    ModType::Override,
    ModType::Base,
    ModType::Inc,
    ModType::More,
    ModType::Max,
    ModType::Min,
];

/// A query for modifiers.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ModQuery {
    /// Modifier names.
    pub names: Vec<String>,
    /// Modifier type. `None` is every type.
    pub mod_type: Option<ModType>,
    /// Context of the skill, such as `skill`, `weapon1`, or `poison`. `None` reads the modifiers
    /// of the actor.
    pub cfg: Option<String>,
    /// Reads the modifiers of the enemy.
    pub enemy: bool,
    /// Actor of the query.
    pub actor: Option<String>,
    /// Source type of the modifiers, such as `Item`.
    pub source: Option<String>,
}

/// The modifiers of a [`ModQuery`].
#[derive(Debug, Clone, PartialEq)]
pub struct ModQueryResult {
    /// Sum of the values, or product of the factors of `MORE` modifiers.
    pub total: f64,
    /// The modifiers.
    pub entries: Vec<BreakdownEntry>,
}

/// The modifiers of a calculated actor and its skill.
#[derive(Debug)]
pub struct ModQueryContext<'a> {
    /// Modifiers of the actor.
    pub actor: &'a dyn ModStore,
    /// Modifiers of the skill and the actor.
    pub skill: &'a dyn ModStore,
    /// Modifiers of the enemy.
    pub enemy: &'a dyn ModStore,
    /// Contexts of the skill by name. A name without a context uses `skill`.
    pub configs: BTreeMap<&'static str, EvalConfig>,
}

/// Contexts of damage over time, and the keyword of the type of the damage.
const DOT_CONTEXTS: [(&str, KeywordFlags); 6] = [
    ("dot", KeywordFlags::NONE),
    ("dotPhysical", KeywordFlags::PHYSICAL_DOT),
    ("dotLightning", KeywordFlags::LIGHTNING_DOT),
    ("dotCold", KeywordFlags::COLD_DOT),
    ("dotFire", KeywordFlags::FIRE_DOT),
    ("dotChaos", KeywordFlags::CHAOS_DOT),
];

/// The contexts of the damage over time of a skill (`dotCfg`). `kept` are the flags of the skill
/// that its damage over time has too.
#[must_use]
pub fn dot_contexts(skill: &EvalConfig, kept: ModFlags) -> BTreeMap<&'static str, EvalConfig> {
    let no_hit = skill.keyword_flags.bits() & !KeywordFlags::HIT.bits();
    DOT_CONTEXTS
        .into_iter()
        .map(|(name, keyword)| {
            let cfg = EvalConfig {
                flags: ModFlags::DOT | (skill.flags & kept),
                keyword_flags: KeywordFlags::from_bits(no_hit) | keyword,
                ..skill.clone()
            };
            (name, cfg)
        })
        .collect()
}

impl<'a> ModQueryContext<'a> {
    /// The modifiers of an actor without a skill.
    #[must_use]
    pub const fn without_skill(actor: &'a dyn ModStore, enemy: &'a dyn ModStore) -> Self {
        Self {
            actor,
            skill: actor,
            enemy,
            configs: BTreeMap::new(),
        }
    }

    /// Reads the modifiers of each query.
    #[must_use]
    pub fn run_all(&self, queries: &[&ModQuery]) -> Vec<ModQueryResult> {
        queries.iter().map(|query| self.run(query)).collect()
    }

    /// Reads the modifiers of `query`.
    #[must_use]
    pub fn run(&self, query: &ModQuery) -> ModQueryResult {
        let store = if query.enemy {
            self.enemy
        } else if query.cfg.is_some() {
            self.skill
        } else {
            self.actor
        };
        let mut cfg = query
            .cfg
            .as_deref()
            .and_then(|name| self.configs.get(name).or_else(|| self.configs.get("skill")))
            .cloned()
            .unwrap_or_default();
        cfg.source.clone_from(&query.source);
        if query.actor.is_some() {
            cfg.actor.clone_from(&query.actor);
        }
        let names: Vec<_> = query.names.iter().map(String::as_str).collect();
        let total = query
            .mod_type
            .map_or(0.0, |kind| total(store, kind, &names, &cfg));
        let mut breakdown = StatBreakdown::new("");
        for kind in NUMERIC_TYPES {
            if query.mod_type.is_none_or(|wanted| wanted == kind) {
                breakdown.add_entries(store, kind, &names, &cfg);
            }
        }
        breakdown.entries.retain(|entry| entry.value.is_finite());
        ModQueryResult {
            total,
            entries: breakdown.entries,
        }
    }
}

fn total(store: &dyn ModStore, kind: ModType, names: &[&str], cfg: &EvalConfig) -> f64 {
    match kind {
        ModType::More => store.more(names, cfg),
        ModType::Override => store
            .override_val(names, cfg)
            .and_then(|value| value.as_number())
            .unwrap_or(0.0),
        _ => store.sum(kind, names, cfg),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mod_db::{Mod, ModDB, ModFlags};

    fn query(names: &[&str], mod_type: Option<ModType>) -> ModQuery {
        ModQuery {
            names: names.iter().map(|&name| name.to_owned()).collect(),
            mod_type,
            cfg: None,
            enemy: false,
            actor: None,
            source: None,
        }
    }

    #[test]
    fn a_query_reads_its_store_context_and_source() {
        let mut actor = ModDB::new();
        actor.add_mod(Mod::number("Life", ModType::Inc, 10.0).with_source("Tree:1"));
        actor.add_mod(Mod::number("Life", ModType::Inc, 20.0).with_source("Item:2:Belt"));
        let mut skill = ModDB::with_parent(&actor);
        skill.add_mod(Mod::number("Speed", ModType::More, 50.0).with_flags(ModFlags::ATTACK));
        let mut enemy = ModDB::new();
        enemy.add_mod(Mod::number("Life", ModType::Base, 5.0));
        let attack = EvalConfig {
            flags: ModFlags::ATTACK,
            ..EvalConfig::default()
        };
        let context = ModQueryContext {
            actor: &actor,
            skill: &skill,
            enemy: &enemy,
            configs: BTreeMap::from([("skill", attack)]),
        };
        let life = query(&["Life"], Some(ModType::Inc));
        assert_eq!(context.run(&life).total, 30.0);
        let tree = ModQuery {
            source: Some("Tree".to_owned()),
            ..life
        };
        assert_eq!(context.run(&tree).total, 10.0);
        let hand = ModQuery {
            cfg: Some("weapon1".to_owned()),
            ..query(&["Speed"], Some(ModType::More))
        };
        assert_eq!(context.run(&hand).total, 1.5);
        let all = ModQuery {
            enemy: true,
            ..query(&["Life"], None)
        };
        assert_eq!(context.run(&all).entries.len(), 1);
    }
}
