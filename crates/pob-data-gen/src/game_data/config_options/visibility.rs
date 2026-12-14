//! Visibility predicates driven by the active skills and modifier stores.

use std::collections::{BTreeSet, HashMap, HashSet};

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, ConfigInput, SkillGroup};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModValue};

use super::{ConfigSection, ConfigVisibilityRule, config_with_defaults};
use crate::game_data::GameDataBundle;

/// The actor whose modifiers the predicates read.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Actor {
    Player,
    Minion,
}

/// An active skill of the build.
pub struct ConfigSkill<'a> {
    /// Skill types with the types that supports add.
    pub types: &'a BTreeSet<String>,
    /// Skill flags.
    pub flags: &'a BTreeSet<String>,
    /// Names of the linked supports.
    pub supports: Vec<&'a str>,
    /// Modifiers of the gem and its supports.
    pub mods: Vec<&'a Mod>,
    /// Keys of the skill data that are not in `mods`.
    pub data_keys: Vec<&'a str>,
}

/// Use of skills, conditions, and modifiers by a build.
pub struct ConfigVisibility<'a> {
    player: &'a ModDB<'a>,
    main: &'a EvalConfig,
    usage: HashMap<&'static str, HashSet<String>>,
    has_minion: bool,
}

impl<'a> ConfigVisibility<'a> {
    /// Reads the modifier stores of the calculation. `has_minion` tells whether the main skill has
    /// a minion.
    #[must_use]
    pub fn new(
        game: Game,
        player: &'a ModDB<'a>,
        enemy: &ModDB<'_>,
        main: &'a EvalConfig,
        has_minion: bool,
    ) -> Self {
        let mut visibility = Self {
            player,
            main,
            usage: HashMap::new(),
            has_minion,
        };
        for modifier in player.mods() {
            visibility.record_mod(modifier, Actor::Player);
        }
        for modifier in enemy.mods() {
            visibility.record_enemy_mod(game, modifier);
        }
        visibility
    }

    fn insert(&mut self, kind: &'static str, value: &str) {
        self.usage.entry(kind).or_default().insert(value.to_owned());
    }

    fn insert_vars(&mut self, kind: &'static str, var: &str, vars: &[String]) {
        for name in vars.iter().map(String::as_str).chain([var]) {
            if !name.is_empty() {
                self.insert(kind, name);
            }
        }
    }

    /// Records a modifier of the player or the minion (`addModTags` in `Calcs.lua`).
    fn record_mod(&mut self, modifier: &Mod, actor: Actor) {
        if modifier.source.as_deref() == Some("Base") {
            return;
        }
        self.insert("ifMod", &modifier.name);
        for condition in implied_enemy_conditions(&modifier.name) {
            self.insert("ifEnemyCond", condition);
        }
        self.record_skill_data(modifier);
        if self.has_minion {
            self.record_minion_mod(modifier);
        }
        for tag in &modifier.tags {
            self.record_tag(tag, actor);
        }
    }

    fn record_skill_data(&mut self, modifier: &Mod) {
        if modifier.name == "SkillData"
            && let ModValue::ListEntry(value) = &modifier.value
            && let Some(ModValue::Text(key)) = value.get("key")
        {
            self.insert("ifSkillData", key);
        }
    }

    fn record_minion_mod(&mut self, modifier: &Mod) {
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
    }

    fn record_tag(&mut self, tag: &ModTag, actor: Actor) {
        match tag {
            ModTag::Condition { var, .. } => self.record_condition(actor, var, &[]),
            ModTag::ConditionList { var_list, .. } => self.record_condition(actor, "", var_list),
            ModTag::ActorCondition {
                actor: target,
                var: Some(var),
                ..
            } => {
                let enemy = target.as_deref() == Some("enemy");
                self.insert(if enemy { "ifEnemyCond" } else { "ifCond" }, var);
            }
            ModTag::Multiplier(tag) => {
                self.record_multiplier(actor, tag.actor.as_deref(), &tag.var, &tag.var_list);
            }
            ModTag::MultiplierThreshold(tag) => {
                self.record_multiplier(actor, tag.actor.as_deref(), &tag.var, &tag.var_list);
            }
            ModTag::PerStat(tag) => match tag.actor.as_deref() {
                None if actor == Actor::Player => self.insert_vars("ifStat", &tag.stat, &[]),
                Some("enemy") => self.insert_vars("ifEnemyStat", &tag.stat, &[]),
                _ => {}
            },
            ModTag::StatThreshold(tag) if actor == Actor::Player => {
                self.insert_vars("ifStat", &tag.stat, &[]);
            }
            ModTag::DistanceRamp { .. } => self.insert("ifTagType", "DistanceRamp"),
            ModTag::MeleeProximity { .. } => self.insert("ifTagType", "MeleeProximity"),
            _ => {}
        }
    }

    fn record_condition(&mut self, actor: Actor, var: &str, vars: &[String]) {
        let kind = match actor {
            Actor::Player => "ifCond",
            Actor::Minion => "ifMinionCond",
        };
        self.insert_vars(kind, var, vars);
    }

    fn record_multiplier(
        &mut self,
        actor: Actor,
        target: Option<&str>,
        var: &str,
        vars: &[String],
    ) {
        match target {
            None if actor == Actor::Player => self.insert_vars("ifMult", var, vars),
            Some("enemy") => self.insert_vars("ifEnemyMult", var, vars),
            _ => {}
        }
    }

    /// Records a modifier of the enemy, whose tags read the enemy without an actor.
    fn record_enemy_mod(&mut self, game: Game, modifier: &Mod) {
        if modifier.source.as_deref() == Some("Base") {
            return;
        }
        for tag in &modifier.tags {
            let (target, var, vars) = match tag {
                ModTag::Condition { var, .. } => {
                    self.insert("ifEnemyCond", var);
                    continue;
                }
                ModTag::ConditionList { var_list, .. } => {
                    self.insert_vars("ifEnemyCond", "", var_list);
                    continue;
                }
                ModTag::ActorCondition {
                    actor,
                    var: Some(var),
                    ..
                } => {
                    let other = matches!(actor.as_deref(), Some("enemy" | "player"));
                    self.insert(if other { "ifCond" } else { "ifEnemyCond" }, var);
                    continue;
                }
                ModTag::Multiplier(tag) => (tag.actor.as_deref(), &tag.var, &tag.var_list),
                ModTag::MultiplierThreshold(tag) => (tag.actor.as_deref(), &tag.var, &tag.var_list),
                _ => continue,
            };
            match target {
                None => self.insert_vars("ifEnemyMult", var, vars),
                Some("enemy" | "player") if game == Game::Poe2 => {
                    self.insert_vars("ifMult", var, vars);
                }
                _ => {}
            }
        }
    }

    /// Reads an active skill of the build.
    pub fn record_skill(&mut self, skill: &ConfigSkill<'_>) {
        for name in skill.types {
            self.insert("ifSkillType", name);
        }
        for name in skill.flags {
            self.insert("ifSkillFlag", name);
        }
        for name in &skill.supports {
            self.insert("ifSkill", name);
        }
        for key in &skill.data_keys {
            self.insert("ifSkillData", key);
        }
        for modifier in &skill.mods {
            self.record_mod(modifier, Actor::Player);
        }
    }

    /// Reads the flags of the main skill, which must also pass through [`Self::record_skill`].
    pub fn record_main_skill(&mut self, skill: &ConfigSkill<'_>) {
        for name in skill.flags {
            self.insert("ifFlag", name);
        }
        for modifier in &skill.mods {
            if modifier.value == ModValue::Bool(true) {
                self.insert("ifFlag", &modifier.name);
            }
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
            }
            if let Some(family) = entry.and_then(|gem| gem.gem_family.as_deref()) {
                self.insert("ifGemFamily", family);
            }
        }
    }

    /// Whether a modifier of the player reads the multiplier `name` (`multipliersUsed`).
    #[must_use]
    pub fn uses_multiplier(&self, name: &str) -> bool {
        self.usage
            .get("ifMult")
            .is_some_and(|names| names.contains(name))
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
        let options = sections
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
            .map(|option| option.id.clone());
        let headings = sections
            .iter()
            .flat_map(|section| &section.headings)
            .filter(|heading| {
                heading
                    .visibility
                    .iter()
                    .all(|rule| self.matches(rule, &enabled, nodes))
            })
            .map(|heading| heading.id.clone());
        options.chain(headings).collect()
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

/// Conditions of the enemy that the name of a modifier implies, so that their options show before
/// an ailment applies.
fn implied_enemy_conditions(name: &str) -> impl Iterator<Item = &'static str> {
    let name = name.to_ascii_lowercase();
    let contains = |pattern: [&[u8]; 4]| {
        name.as_bytes().windows(pattern.len()).any(|window| {
            window
                .iter()
                .zip(pattern)
                .all(|(byte, accepted)| accepted.contains(byte))
        })
    };
    // The Lua patterns `[fi][ig][rn][ei]` (fire, ignite) and `[cf][or][le][de]` (cold, freeze).
    let fire = contains([b"fi", b"ig", b"rn", b"ei"]);
    let cold = contains([b"cf", b"or", b"le", b"de"]);
    [("Ignited", fire), ("Burning", fire), ("Frozen", cold)]
        .into_iter()
        .filter_map(|(condition, implied)| implied.then_some(condition))
}
