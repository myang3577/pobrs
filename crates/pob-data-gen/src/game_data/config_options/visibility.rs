//! Visibility predicates driven by the active skills and modifier stores.

use std::collections::{HashMap, HashSet};

use pob_core::build_xml::{BuildDocument, ConfigInput, SkillGroup};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModValue};

use super::{ConfigSection, ConfigVisibilityRule, config_with_defaults};
use crate::game_data::GameDataBundle;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Actor {
    Player,
    Enemy,
    Minion,
}

/// Use of skills, conditions, and modifiers by a build.
pub struct ConfigVisibility<'a> {
    player: &'a ModDB<'a>,
    main: &'a EvalConfig,
    usage: HashMap<&'static str, HashSet<String>>,
    has_minion: bool,
}

impl<'a> ConfigVisibility<'a> {
    /// Reads the modifier stores used by the calculation.
    #[must_use]
    pub fn new(player: &'a ModDB<'a>, enemy: &ModDB<'_>, main: &'a EvalConfig) -> Self {
        let mut visibility = Self {
            player,
            main,
            usage: HashMap::new(),
            has_minion: false,
        };
        for modifier in player.mods() {
            visibility.record_mod(modifier, Actor::Player);
        }
        for modifier in enemy.mods() {
            visibility.record_mod(modifier, Actor::Enemy);
        }
        visibility
    }

    fn insert(&mut self, kind: &'static str, value: &str) {
        self.usage.entry(kind).or_default().insert(value.to_owned());
    }

    fn condition(&mut self, actor: Actor, name: &str) {
        let key = match actor {
            Actor::Player => "ifCond",
            Actor::Enemy => "ifEnemyCond",
            Actor::Minion => "ifMinionCond",
        };
        self.insert(key, name);
    }

    fn multiplier(&mut self, actor: Actor, var: &str, vars: &[String]) {
        let key = match actor {
            Actor::Player => "ifMult",
            Actor::Enemy => "ifEnemyMult",
            Actor::Minion => return,
        };
        for name in vars
            .iter()
            .map(String::as_str)
            .chain([var])
            .filter(|name| !name.is_empty())
        {
            self.insert(key, name);
        }
    }

    fn per_stat(&mut self, actor: Actor, stat: &str, stats: &[String]) {
        let key = match actor {
            Actor::Player => "ifStat",
            Actor::Enemy => "ifEnemyStat",
            Actor::Minion => return,
        };
        for name in stats
            .iter()
            .map(String::as_str)
            .chain([stat])
            .filter(|name| !name.is_empty())
        {
            self.insert(key, name);
        }
    }

    fn record_mod(&mut self, modifier: &Mod, actor: Actor) {
        if modifier.source.as_deref() == Some("Base") {
            return;
        }
        if actor != Actor::Enemy {
            self.insert("ifMod", &modifier.name);
        }
        if modifier.name == "SkillData"
            && let ModValue::ListEntry(value) = &modifier.value
            && let Some(ModValue::Text(key)) = value.get("key")
        {
            self.insert("ifSkillData", key);
        }
        if modifier.name == "MinionModifier"
            && let ModValue::ListEntry(value) = &modifier.value
            && let Some(ModValue::Text(encoded)) = value.get("mod")
            && let Ok(inner) = serde_json::from_str::<Mod>(encoded)
        {
            if inner.value == ModValue::Bool(true) {
                self.insert("ifMinionFlag", &inner.name);
            }
            self.record_mod(&inner, Actor::Minion);
        }
        for tag in &modifier.tags {
            match tag {
                ModTag::Condition { var, .. } => self.condition(actor, var),
                ModTag::ConditionList { var_list, .. } => {
                    for var in var_list {
                        self.condition(actor, var);
                    }
                }
                ModTag::ActorCondition {
                    actor: target,
                    var: Some(var),
                    ..
                } => {
                    self.condition(target_actor(target.as_deref(), actor), var);
                }
                ModTag::Multiplier(tag) => self.multiplier(
                    target_actor(tag.actor.as_deref(), actor),
                    &tag.var,
                    &tag.var_list,
                ),
                ModTag::MultiplierThreshold(tag) => self.multiplier(
                    target_actor(tag.actor.as_deref(), actor),
                    &tag.var,
                    &tag.var_list,
                ),
                ModTag::PerStat(tag) => self.per_stat(
                    target_actor(tag.actor.as_deref(), actor),
                    &tag.stat,
                    &tag.stat_list,
                ),
                ModTag::StatThreshold(tag) => self.per_stat(actor, &tag.stat, &[]),
                ModTag::DistanceRamp { .. } => self.insert("ifTagType", "DistanceRamp"),
                ModTag::MeleeProximity { .. } => self.insert("ifTagType", "MeleeProximity"),
                _ => {}
            }
        }
    }

    /// Reads the resolved modifiers of a skill.
    pub fn record_skill_mods<'m>(&mut self, mods: impl IntoIterator<Item = &'m Mod>) {
        for modifier in mods {
            if modifier.value == ModValue::Bool(true) {
                self.insert("ifFlag", &modifier.name);
            }
            self.record_mod(modifier, Actor::Player);
        }
    }

    /// Reads enabled gems of a skill group in the active weapon set.
    pub fn record_group(&mut self, data: &GameDataBundle, group: &SkillGroup) {
        for gem in group.gems.iter().filter(|gem| gem.enabled) {
            let entry = gem
                .gem_id
                .as_deref()
                .and_then(|id| data.gem_by_id(id))
                .or_else(|| data.gem_by_name(&gem.name_spec));
            let skill = gem
                .skill_id
                .as_deref()
                .or_else(|| entry.map(|gem| gem.granted_effect_id.as_str()))
                .and_then(|id| data.skill_by_id(id));
            self.insert("ifSkill", &gem.name_spec);
            self.insert("ifSkill", &gem.name_spec.to_lowercase());
            if let Some(skill) = skill {
                self.insert("ifSkill", &skill.name);
                self.insert("ifSkill", &skill.name.to_lowercase());
                self.insert("ifSkill", &skill.id);
                for name in &skill.skill_types {
                    self.insert("ifSkillType", name);
                }
                for name in &skill.stat_sets[0].base_flags {
                    self.insert("ifSkillFlag", name);
                }
                self.has_minion |= !skill.minion_list.is_empty();
            }
            if let Some(family) = entry.and_then(|gem| gem.gem_family.as_deref()) {
                self.insert("ifGemFamily", family);
            }
        }
    }

    /// Returns the names of options usable by this build.
    #[must_use]
    pub fn visible_options(&self, doc: &BuildDocument, sections: &[ConfigSection]) -> Vec<String> {
        let set = config_with_defaults(doc.active_config(), sections);
        let enabled: HashSet<_> = set
            .iter()
            .flat_map(|set| &set.inputs)
            .filter(|input| !matches!(input, ConfigInput::Bool { value: false, .. }))
            .map(ConfigInput::name)
            .collect();
        let nodes = doc
            .specs
            .get(usize::try_from(doc.active_spec.saturating_sub(1)).unwrap_or(0))
            .or_else(|| doc.specs.first())
            .map_or(&[][..], |spec| spec.nodes.as_slice());
        sections
            .iter()
            .flat_map(|section| &section.options)
            .filter(|option| {
                let implied = enabled.contains(option.name.as_str())
                    && option
                        .implies
                        .iter()
                        .any(|rule| self.matches(rule, &enabled, nodes));
                option.visibility.iter().all(|rule| {
                    self.matches(rule, &enabled, nodes)
                        || implied
                            && matches!(
                                rule.kind.as_str(),
                                "ifCond"
                                    | "ifEnemyCond"
                                    | "ifMinionCond"
                                    | "ifMult"
                                    | "ifEnemyMult"
                                    | "ifStat"
                                    | "ifEnemyStat"
                                    | "ifMod"
                                    | "ifTagType"
                            )
                })
            })
            .map(|option| option.id.clone())
            .collect()
    }

    fn matches(&self, rule: &ConfigVisibilityRule, enabled: &HashSet<&str>, nodes: &[u32]) -> bool {
        rule.values.iter().any(|name| match rule.kind.as_str() {
            "ifOption" => enabled.contains(name.as_str()),
            "ifNode" => name.parse().is_ok_and(|id| nodes.contains(&id)),
            "ifCondTrue" => self.player.get_condition(name, self.main),
            "ifFlag" | "ifPlayerFlag" => {
                (rule.kind != "ifPlayerFlag" || !self.has_minion)
                    && (name == "haveMinion" && self.has_minion
                        || self.main.base_flags.contains(name)
                        || self.player.flag(&[name], self.main)
                        || self.contains("ifFlag", name))
            }
            "ifStat" => self.contains("ifStat", name) || self.contains("ifEnemyMult", name),
            kind => self.contains(kind, name),
        })
    }

    fn contains(&self, kind: &str, name: &str) -> bool {
        self.usage.get(kind).is_some_and(|set| set.contains(name))
    }
}

fn target_actor(target: Option<&str>, default: Actor) -> Actor {
    match target {
        Some("enemy") => Actor::Enemy,
        Some("parent" | "player") => Actor::Player,
        Some("minion") => Actor::Minion,
        _ => default,
    }
}
