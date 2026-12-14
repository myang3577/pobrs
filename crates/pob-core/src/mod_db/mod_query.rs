//! Queries for the modifiers that a cell of the Calcs tab shows.

use std::collections::BTreeMap;

use super::config::EvalConfig;
use super::flags::{KeywordFlags, ModFlags};
use super::store::ModStore;
use super::types::ModType;
use crate::CalcRequest;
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

/// Names of the contexts of a skill.
pub const SKILL_CONTEXTS: [&str; 16] = [
    "skill",
    "weapon1",
    "weapon2",
    "bleed",
    "poison",
    "ignite",
    "OHbleed",
    "OHpoison",
    "OHignite",
    "decay",
    "dot",
    "dotPhysical",
    "dotLightning",
    "dotCold",
    "dotFire",
    "dotChaos",
];

/// A query for modifiers.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ModQuery {
    /// Modifier names.
    pub names: Vec<String>,
    /// Modifier type. `None` is every type.
    pub mod_type: Option<ModType>,
    /// Context of the skill, one of [`SKILL_CONTEXTS`]. `None` reads the modifiers of the actor.
    pub cfg: Option<String>,
    /// Reads the modifiers of the enemy.
    pub enemy: bool,
    /// Actor of the query.
    pub actor: Option<String>,
    /// Source type of the modifiers, such as `Item`.
    pub source: Option<String>,
}

/// Combined total of one modifier type (and optional stat name) from one source type
/// (`CalcBreakdownControl.lua:356-400`).
#[derive(Debug, Clone, PartialEq)]
pub struct SourceTotal {
    /// Modifier type.
    pub mod_type: ModType,
    /// Stat name, when the query covers multiple stats.
    pub mod_name: Option<String>,
    /// Combined value (`MORE` converted to rounded percent `(mult - 1) * 100`).
    pub total: f64,
}

/// The modifiers of a [`ModQuery`].
#[derive(Debug, Clone, PartialEq)]
pub struct ModQueryResult {
    /// Sum of the values, or product of the factors of `MORE` modifiers.
    pub total: f64,
    /// The modifiers, sorted in upstream `AddModSection` order.
    pub entries: Vec<BreakdownEntry>,
    /// Combined totals per source type, populated when `query.source.is_none()`.
    pub source_totals: BTreeMap<String, Vec<SourceTotal>>,
}

/// The modifiers of a calculated actor and its skill.
#[derive(Debug)]
pub struct ModQueryContext<'a> {
    /// Modifiers of the actor.
    pub actor: &'a dyn ModStore,
    /// Modifiers of the enemy.
    pub enemy: &'a dyn ModStore,
    /// Contexts of the skill by name. A name without a context uses `skill`. Without `skill`, it
    /// reads the modifiers of the actor.
    pub skill: BTreeMap<&'static str, SkillContext<'a>>,
}

/// Modifiers of a skill and its actor, such as those of the attacks with one hand.
#[derive(Debug, Clone)]
pub struct SkillContext<'a> {
    /// Modifiers.
    pub store: &'a dyn ModStore,
    /// Context of the query.
    pub cfg: EvalConfig,
}

/// The queries of a calculation, and their results.
#[derive(Debug)]
pub struct ModQueries<'a> {
    queries: &'a [&'a ModQuery],
    /// Whether the queries read the minion of the main skill in place of the player.
    of_minion: bool,
    results: Option<Vec<ModQueryResult>>,
}

impl<'a> ModQueries<'a> {
    /// The queries of `request`, without results.
    #[must_use]
    pub const fn new(request: &CalcRequest<'a>) -> Self {
        Self {
            queries: request.queries,
            of_minion: request.queries_minion,
            results: None,
        }
    }

    /// Gives the queries to the actor that they read: the player, then the minion.
    pub const fn split(&mut self, has_minion: bool) -> (Option<&mut Self>, Option<&mut Self>) {
        if self.queries.is_empty() {
            (None, None)
        } else if self.of_minion && has_minion {
            (None, Some(self))
        } else {
            (Some(self), None)
        }
    }

    /// Reads the modifiers of an actor and its skill.
    pub fn run(&mut self, context: &ModQueryContext<'_>) {
        self.results = Some(context.run_all(self.queries));
    }

    /// Reads the modifiers of an actor whose skill was not calculated.
    pub fn run_without_skill(&mut self, actor: &dyn ModStore, enemy: &dyn ModStore) {
        if self.results.is_none() {
            let skill = BTreeMap::new();
            self.run(&ModQueryContext {
                actor,
                enemy,
                skill,
            });
        }
    }

    /// The results, in the order of the queries.
    #[must_use]
    pub fn finish(self) -> Vec<ModQueryResult> {
        self.results.unwrap_or_default()
    }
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

/// The context of a skill without the hand that attacks (`skillCfg`). `hand` is the context of the
/// attacks with one hand.
#[must_use]
pub fn skill_context(hand: &EvalConfig) -> EvalConfig {
    let mut cfg = hand.clone();
    for condition in ["MainHandAttack", "OffHandAttack"] {
        cfg.conditions.remove(condition);
    }
    cfg
}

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

impl ModQueryContext<'_> {
    /// Reads the modifiers of each query.
    fn run_all(&self, queries: &[&ModQuery]) -> Vec<ModQueryResult> {
        queries.iter().map(|query| self.run(query)).collect()
    }

    /// Reads the modifiers of `query`.
    fn run(&self, query: &ModQuery) -> ModQueryResult {
        let skill = query
            .cfg
            .as_deref()
            .and_then(|name| self.skill.get(name).or_else(|| self.skill.get("skill")));
        let store = if query.enemy {
            self.enemy
        } else {
            skill.map_or(self.actor, |context| context.store)
        };
        let mut cfg = skill.map_or_default(|context| context.cfg.clone());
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
        sort_query_entries(&mut breakdown.entries, query.mod_type.is_none());
        let source_totals = if query.source.is_none() && !breakdown.entries.is_empty() {
            collect_source_totals(store, &names, &cfg, &breakdown.entries)
        } else {
            BTreeMap::new()
        };
        ModQueryResult {
            total,
            entries: breakdown.entries,
            source_totals,
        }
    }
}

/// Sorts modifier rows in upstream `AddModSection` order (`CalcBreakdownControl.lua:341-354`).
fn sort_query_entries(entries: &mut [BreakdownEntry], by_type: bool) {
    entries.sort_by(|a, b| {
        let type_ord = if by_type {
            a.mod_type.pob_name().cmp(b.mod_type.pob_name())
        } else {
            std::cmp::Ordering::Equal
        };
        type_ord
            .then_with(|| b.mod_name.cmp(&a.mod_name))
            .then_with(|| b.value.total_cmp(&a.value))
    });
}

/// Computes the combined total per source type for hover tooltips on the `Source` column.
fn collect_source_totals(
    store: &dyn ModStore,
    names: &[&str],
    base_cfg: &EvalConfig,
    entries: &[BreakdownEntry],
) -> BTreeMap<String, Vec<SourceTotal>> {
    let (type_list, source_types) = unique_types_and_sources(entries);
    source_types
        .into_iter()
        .map(|source_type| {
            let lines = source_totals_for_source(store, names, base_cfg, &type_list, &source_type);
            (source_type, lines)
        })
        .collect()
}

fn unique_types_and_sources(entries: &[BreakdownEntry]) -> (Vec<ModType>, Vec<String>) {
    let mut type_list = Vec::new();
    let mut source_types = Vec::new();
    for entry in entries {
        if !type_list.contains(&entry.mod_type) {
            type_list.push(entry.mod_type);
        }
        let source_type = entry
            .source
            .split(':')
            .next()
            .unwrap_or(&entry.source)
            .to_owned();
        if !source_type.is_empty() && !source_types.contains(&source_type) {
            source_types.push(source_type);
        }
    }
    (type_list, source_types)
}

fn source_totals_for_source(
    store: &dyn ModStore,
    names: &[&str],
    base_cfg: &EvalConfig,
    type_list: &[ModType],
    source_type: &str,
) -> Vec<SourceTotal> {
    let mut cfg = base_cfg.clone();
    cfg.source = Some(source_type.to_owned());
    let mut lines = Vec::new();
    for &mod_type in type_list {
        append_source_totals(store, mod_type, names, &cfg, &mut lines);
    }
    lines
}

fn append_source_totals(
    store: &dyn ModStore,
    mod_type: ModType,
    names: &[&str],
    cfg: &EvalConfig,
    lines: &mut Vec<SourceTotal>,
) {
    if names.len() > 1 {
        for &name in names {
            if let Some(total) = combined_source_value(store, mod_type, &[name], cfg) {
                lines.push(SourceTotal {
                    mod_type,
                    mod_name: Some(name.to_owned()),
                    total,
                });
            }
        }
    } else if let Some(total) = combined_source_value(store, mod_type, names, cfg) {
        lines.push(SourceTotal {
            mod_type,
            mod_name: None,
            total,
        });
    }
}

fn combined_source_value(
    store: &dyn ModStore,
    mod_type: ModType,
    names: &[&str],
    cfg: &EvalConfig,
) -> Option<f64> {
    let raw = total(store, mod_type, names, cfg);
    let value = if mod_type == ModType::More {
        ((raw - 1.0) * 100.0).round()
    } else {
        raw
    };
    (value.is_finite() && value != 0.0).then_some(value)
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
        let mut off_hand = ModDB::with_parent(&actor);
        off_hand.add_mod(Mod::number("Speed", ModType::More, 20.0).with_flags(ModFlags::ATTACK));
        let mut enemy = ModDB::new();
        enemy.add_mod(Mod::number("Life", ModType::Base, 5.0));
        let attack = EvalConfig {
            flags: ModFlags::ATTACK,
            ..EvalConfig::default()
        };
        let context = ModQueryContext {
            actor: &actor,
            enemy: &enemy,
            skill: BTreeMap::from([
                (
                    "skill",
                    SkillContext {
                        store: &skill,
                        cfg: attack.clone(),
                    },
                ),
                (
                    "weapon2",
                    SkillContext {
                        store: &off_hand,
                        cfg: attack,
                    },
                ),
            ]),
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
        let off_hand = ModQuery {
            cfg: Some("weapon2".to_owned()),
            ..hand
        };
        assert_eq!(context.run(&off_hand).total, 1.2);
        let all = ModQuery {
            enemy: true,
            ..query(&["Life"], None)
        };
        assert_eq!(context.run(&all).entries.len(), 1);
    }

    #[test]
    fn query_sorts_entries_in_upstream_order_and_collects_source_totals() {
        let mut actor = ModDB::new();
        actor.add_mod(Mod::number("Life", ModType::Inc, 12.0).with_source("Tree:1"));
        actor.add_mod(Mod::number("Life", ModType::Inc, 30.0).with_source("Tree:2"));
        actor.add_mod(Mod::number("Life", ModType::Base, 40.0).with_source("Item:1:Helm"));
        actor.add_mod(Mod::number("Armour", ModType::Inc, 25.0).with_source("Tree:3"));

        let enemy = ModDB::new();
        let context = ModQueryContext {
            actor: &actor,
            enemy: &enemy,
            skill: BTreeMap::new(),
        };
        let result = context.run(&query(&["Armour", "Life"], None));
        let ordered: Vec<(&str, ModType, f64)> = result
            .entries
            .iter()
            .map(|entry| (entry.mod_name.as_str(), entry.mod_type, entry.value))
            .collect();
        // Upstream AddModSection sorts untyped queries by modType asc (BASE < INC),
        // then stat name desc ("Life" > "Armour"), then value desc.
        assert_eq!(
            ordered,
            vec![
                ("Life", ModType::Base, 40.0),
                ("Life", ModType::Inc, 30.0),
                ("Life", ModType::Inc, 12.0),
                ("Armour", ModType::Inc, 25.0),
            ]
        );
        let tree_totals = result
            .source_totals
            .get("Tree")
            .map_or(&[][..], Vec::as_slice);
        assert!(tree_totals.iter().any(|t| {
            t.mod_type == ModType::Inc
                && t.mod_name.as_deref() == Some("Life")
                && (t.total - 42.0).abs() < 1e-6
        }));
        assert!(tree_totals.iter().any(|t| {
            t.mod_type == ModType::Inc
                && t.mod_name.as_deref() == Some("Armour")
                && (t.total - 25.0).abs() < 1e-6
        }));
    }
}
