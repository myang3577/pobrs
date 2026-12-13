//! Gem hover tooltip data at a gem level and quality, after upstream `GemTooltip.lua`.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::skills::gem_state::{GemState, GroupGemStates};
use pob_data_gen::constants::GameConstants;
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef, SkillLevelDef};
use serde::{Deserialize, Serialize};

use super::{GemPick, MAX_FORM_LEVEL, gem_color, picked_gem};
use crate::state::AppState;
use crate::state::edit::{active_skill_set_ref, not_found};
use crate::{AppError, GameBundle};

/// Character level and attribute requirements of a gem at a gem level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GemRequirements {
    /// Required character level.
    pub level: u32,
    /// Required Strength. Zero when there is no requirement.
    pub str: u32,
    /// Required Dexterity. Zero when there is no requirement.
    pub dex: u32,
    /// Required Intelligence. Zero when there is no requirement.
    pub int: u32,
}

/// A cost of a skill use.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GemCost {
    /// Upstream resource name, for example `Mana`, `Life`, `Rage`, `Soul`, or `ManaPerMinute`.
    pub resource: String,
    /// Cost amount. A `*PerMinute` resource is per second, divided by 60 as upstream shows it.
    pub amount: f64,
}

/// A reservation of a skill, or a reservation override of a support.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GemReservation {
    /// Reserved resource: `Mana`, `Life`, or `Spirit`.
    pub resource: String,
    /// Reserved amount.
    pub amount: f64,
    /// Whether `amount` is a percentage of the maximum of the resource.
    pub percent: bool,
}

/// A stat key and its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GemStatValue {
    /// Upstream stat key, for example `spell_minimum_base_fire_damage`.
    pub stat: String,
    /// Stat value.
    pub value: f64,
}

/// The stats of one stat set of a skill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GemStatSet {
    /// Stat set label (`PoE` 2). `None` for `PoE` 1.
    pub label: Option<String>,
    /// Level, constant, and quality stat values, sorted by key (`calcLib.buildSkillInstanceStats`).
    pub stats: Vec<GemStatValue>,
}

/// Tooltip data of one skill (granted effect) of a gem.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GemEffectTooltip {
    /// Granted effect id.
    pub skill_id: String,
    /// Skill display name.
    pub name: String,
    /// Whether the skill is a support.
    pub is_support: bool,
    /// Support cost and reservation multiplier in percent, for example `130`.
    pub cost_multiplier: Option<f64>,
    /// Costs of a skill use, in upstream resource order.
    pub costs: Vec<GemCost>,
    /// Reservations, or reservation overrides of a support.
    pub reservations: Vec<GemReservation>,
    /// Cast time in seconds of a non-attack active skill. Zero is an instant skill. `None` for
    /// attacks and supports.
    pub cast_time_secs: Option<f64>,
    /// Attack speed in percent of base, for example `110`. Attacks only.
    pub attack_speed_percent: Option<f64>,
    /// Fixed attack time in seconds (`PoE` 2). Attacks only.
    pub attack_time_secs: Option<f64>,
    /// Attack damage in percent of base, for example `150`. Attacks only.
    pub attack_damage_percent: Option<f64>,
    /// Cooldown in seconds.
    pub cooldown_secs: Option<f64>,
    /// Number of uses that the cooldown stores.
    pub stored_uses: Option<u32>,
    /// Base critical strike chance in percent.
    pub crit_chance: Option<f64>,
    /// Effectiveness of added damage in percent.
    pub damage_effectiveness_percent: Option<f64>,
    /// Stats that the requested quality adds (upstream truncates each value toward zero).
    pub quality_stats: Vec<GemStatValue>,
    /// Stats of each stat set at the requested level and quality.
    pub stat_sets: Vec<GemStatSet>,
}

/// Gem hover tooltip data at a gem level and quality.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GemTooltip {
    /// Gem display name, or the skill name of a skill without a gem.
    pub name: String,
    /// Upstream gem id. `None` for a skill that no gem grants, such as an item skill.
    pub gem_id: Option<String>,
    /// Id of the skill that the gem grants.
    pub skill_id: String,
    /// Gem color: `str`, `dex`, `int`, or `none`, as [`super::GemOption::color`].
    pub color: String,
    /// Whether the gem is a support gem.
    pub is_support: bool,
    /// Sorted gem tags.
    pub tags: Vec<String>,
    /// Requested gem level.
    pub level: u32,
    /// Natural maximum gem level.
    pub max_level: u32,
    /// Requested gem quality.
    pub quality: u32,
    /// Requirements at the requested level.
    pub requirements: GemRequirements,
    /// State of the gem in the active build. `None` for a gem that is not in a skill group. With a
    /// state, the effects have the level and the quality of the state.
    pub state: Option<GemState>,
    /// The granted skills in upstream tooltip order. A Vaal gem lists its base skill first.
    pub effects: Vec<GemEffectTooltip>,
}

/// The level row of `skill` at `level`, or the highest row below it, or the first row.
fn level_row(skill: &SkillDef, level: u32) -> Option<&SkillLevelDef> {
    skill
        .levels
        .iter()
        .find(|row| row.level == level)
        .or_else(|| skill.levels.iter().rfind(|row| row.level <= level))
        .or_else(|| skill.levels.first())
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "requirements are small whole nonnegative numbers"
)]
fn requirement(game: Game, level: u32, is_support: bool, weight: u32) -> u32 {
    let value = match game {
        Game::Poe1 => pob_poe1::calc::gem_stat_requirement(level, is_support, weight),
        Game::Poe2 => pob_poe2::calc::gem_stat_requirement(level, weight, is_support),
    };
    value.clamp(0.0, f64::from(u32::MAX)) as u32
}

fn requirements(game: Game, gem: Option<&GemDef>, skill: &SkillDef, level: u32) -> GemRequirements {
    let req_level = level_row(skill, level).map_or(1, |row| row.level_requirement);
    let weights = gem.map_or((0, 0, 0), |gem| (gem.req_str, gem.req_dex, gem.req_int));
    let req = |weight| requirement(game, req_level, skill.is_support, weight);
    GemRequirements {
        level: req_level,
        str: req(weights.0),
        dex: req(weights.1),
        int: req(weights.2),
    }
}

/// Rounds to two decimals, like upstream `round(value, 2)`.
fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// Upstream `PoE` 1 `Data/Costs.lua` display order for skill use costs.
const POE1_COST_RESOURCE_ORDER: &[&str] = &[
    "Mana",
    "Life",
    "ES",
    "Rage",
    "ManaPercent",
    "LifePercent",
    "UnreservedManaPercent",
    "ManaPerMinute",
    "LifePerMinute",
    "ManaPercentPerMinute",
    "LifePercentPerMinute",
    "ESPerMinute",
    "ESPercentPerMinute",
    "Soul",
];

/// Upstream `PoE` 2 `Data/Costs.lua` display order for skill use costs.
const POE2_COST_RESOURCE_ORDER: &[&str] = &[
    "Mana",
    "Life",
    "ES",
    "Rage",
    "Ward",
    "ManaPercent",
    "LifePercent",
    "WardPercent",
    "UnreservedManaPercent",
    "ManaPerMinute",
    "LifePerMinute",
    "ManaPercentPerMinute",
    "LifePercentPerMinute",
    "ESPerMinute",
    "ESPercentPerMinute",
    "ESPercent",
    "RagePerMinute",
    "WardPerMinute",
    "Soul",
];

const fn cost_resource_order(game: Game) -> &'static [&'static str] {
    match game {
        Game::Poe1 => POE1_COST_RESOURCE_ORDER,
        Game::Poe2 => POE2_COST_RESOURCE_ORDER,
    }
}

fn cost_sort_key(game: Game, resource: &str) -> (usize, &str) {
    let order = cost_resource_order(game);
    let rank = order
        .iter()
        .position(|&name| name == resource)
        .unwrap_or(order.len());
    (rank, resource)
}

fn costs(game: Game, skill: &SkillDef, row: &SkillLevelDef) -> Vec<GemCost> {
    if skill.is_support {
        return Vec::new();
    }
    let mut entries: Vec<_> = row.cost.iter().collect();
    entries.sort_by_key(|(resource, _)| cost_sort_key(game, resource));
    entries
        .into_iter()
        .map(|(resource, &amount)| {
            let divisor = if resource.ends_with("PerMinute") {
                60.0
            } else {
                1.0
            };
            GemCost {
                resource: resource.clone(),
                amount: round2(amount / divisor),
            }
        })
        .collect()
}

/// Reservations from keys such as `manaReservationFlat` and `spiritReservationPercent`.
fn reservations(row: &SkillLevelDef) -> Vec<GemReservation> {
    row.reservation
        .iter()
        .filter_map(|(key, &amount)| {
            let (resource, percent) = key
                .strip_suffix("ReservationFlat")
                .map(|resource| (resource, false))
                .or_else(|| key.strip_suffix("ReservationPercent").map(|r| (r, true)))?;
            let mut chars = resource.chars();
            let first = chars.next()?.to_ascii_uppercase();
            Some(GemReservation {
                resource: std::iter::once(first).chain(chars).collect(),
                amount,
                percent,
            })
        })
        .collect()
}

fn stat_values(stats: BTreeMap<String, f64>) -> Vec<GemStatValue> {
    stats
        .into_iter()
        .map(|(stat, value)| GemStatValue { stat, value })
        .collect()
}

fn stat_sets(
    skill: &SkillDef,
    level: u32,
    quality: u32,
    constants: &GameConstants,
) -> Vec<GemStatSet> {
    match constants {
        GameConstants::Poe1(constants) => vec![GemStatSet {
            label: None,
            stats: stat_values(pob_poe1::calc::gem_instance_stats(
                skill, level, quality, constants,
            )),
        }],
        GameConstants::Poe2(constants) => skill
            .stat_sets
            .iter()
            .map(|set| GemStatSet {
                label: set.label.clone(),
                stats: stat_values(pob_poe2::calc::gem_instance_stats(
                    skill, set, level, quality, constants,
                )),
            })
            .collect(),
    }
}

/// The critical strike chance at `level`. A `PoE` 2 stat set level row replaces the skill row.
fn crit_chance(skill: &SkillDef, row: Option<&SkillLevelDef>, level: u32) -> Option<f64> {
    skill
        .stat_sets
        .first()
        .and_then(|set| set.levels.iter().find(|stat_row| stat_row.level == level))
        .and_then(|stat_row| stat_row.crit_chance)
        .or_else(|| row.and_then(|row| row.crit_chance))
}

fn effect_tooltip(
    bundle: &GameBundle,
    skill: &SkillDef,
    is_attack: bool,
    level: u32,
    quality: u32,
) -> GemEffectTooltip {
    let row = level_row(skill, level);
    let row_level = row.map_or(level, |row| row.level);
    let attack = |value: Option<f64>| value.filter(|_| is_attack && !skill.is_support);
    GemEffectTooltip {
        skill_id: skill.id.clone(),
        name: skill.name.clone(),
        is_support: skill.is_support,
        cost_multiplier: row
            .and_then(|row| row.mana_multiplier)
            .filter(|_| skill.is_support)
            .map(|multiplier| multiplier + 100.0),
        costs: row.map_or_else(Vec::new, |row| costs(bundle.game, skill, row)),
        reservations: row.map_or_else(Vec::new, reservations),
        cast_time_secs: (!is_attack && !skill.is_support)
            .then(|| skill.cast_time.unwrap_or(0.0).max(0.0)),
        attack_speed_percent: attack(row.and_then(|r| r.attack_speed_multiplier))
            .map(|multiplier| multiplier + 100.0),
        attack_time_secs: attack(row.and_then(|r| r.attack_time)).map(|ms| ms / 1000.0),
        attack_damage_percent: attack(row.and_then(|r| r.base_multiplier))
            .map(|multiplier| multiplier * 100.0),
        cooldown_secs: row.and_then(|row| row.cooldown),
        stored_uses: row.and_then(|row| row.stored_uses),
        crit_chance: crit_chance(skill, row, row_level).filter(|_| !skill.is_support),
        damage_effectiveness_percent: row
            .and_then(|row| row.damage_effectiveness)
            .filter(|_| !skill.is_support)
            .map(|effectiveness| effectiveness * 100.0),
        quality_stats: skill
            .quality_stats
            .iter()
            .map(|stat| GemStatValue {
                stat: stat.stat.clone(),
                value: (stat.per_quality * f64::from(quality)).trunc(),
            })
            .filter(|stat| stat.value != 0.0)
            .collect(),
        stat_sets: stat_sets(skill, row_level, quality, &bundle.constants),
    }
}

/// The skills that `gem` grants in upstream tooltip order: a Vaal gem shows its base skill (the
/// secondary effect) before the Vaal skill.
fn gem_effects<'a>(data: &'a GameDataBundle, gem: &GemDef) -> Vec<&'a SkillDef> {
    let mut effects: Vec<&SkillDef> = std::iter::once(&gem.granted_effect_id)
        .chain(&gem.secondary_granted_effect_id)
        .chain(&gem.additional_granted_effect_ids)
        .filter_map(|id| data.skill_by_id(id))
        .collect();
    let vaal_base = gem.tags.iter().any(|tag| tag == "vaal")
        && effects
            .get(1)
            .is_some_and(|secondary| !secondary.is_support);
    if vaal_base {
        effects.swap(0, 1);
    }
    effects
}

impl AppState {
    /// Returns the hover tooltip data of a gem of `game` at gem `level` and `quality`. The gem
    /// resolves like [`Self::add_gem`]. A skill id that no gem grants, such as an item skill,
    /// gives a tooltip of that skill alone.
    ///
    /// # Errors
    ///
    /// Returns an error if the game data of `game` is not loaded or the gem or skill is not in
    /// it.
    pub fn gem_tooltip(
        &self,
        game: Game,
        pick: &GemPick<'_>,
        level: u32,
        quality: u32,
    ) -> Result<GemTooltip, AppError> {
        let level = level.clamp(1, MAX_FORM_LEVEL);
        let bundle = self.bundle(game).ok_or(AppError::BundleNotLoaded(game))?;
        let data = &bundle.data;
        let gem = picked_gem(data, pick);
        let skills = match gem {
            Some(gem) => gem_effects(data, gem),
            None => pick
                .skill_id
                .and_then(|id| data.skill_by_id(id))
                .into_iter()
                .collect(),
        };
        let primary = gem
            .and_then(|gem| data.skill_by_id(&gem.granted_effect_id))
            .or_else(|| skills.first().copied())
            .ok_or_else(|| AppError::NotFound(format!("gem '{}'", pick.name)))?;
        let is_attack = gem.map_or_else(
            || primary.skill_types.iter().any(|kind| kind == "Attack"),
            |gem| gem.tags.iter().any(|tag| tag == "attack"),
        );
        Ok(GemTooltip {
            name: gem.map_or_else(|| primary.name.clone(), |gem| gem.name.clone()),
            gem_id: gem.map(|gem| gem.id.clone()),
            skill_id: primary.id.clone(),
            color: gem.map_or("none", gem_color).to_owned(),
            is_support: gem.map_or(primary.is_support, |gem| gem.is_support),
            tags: gem.map_or_else(Vec::new, |gem| gem.tags.clone()),
            level,
            max_level: gem.map_or_else(
                || {
                    primary
                        .levels
                        .iter()
                        .map(|row| row.level)
                        .max()
                        .unwrap_or(1)
                },
                |gem| gem.natural_max_level,
            ),
            quality,
            requirements: requirements(game, gem, primary, level),
            state: None,
            effects: skills
                .into_iter()
                .map(|skill| effect_tooltip(bundle, skill, is_attack, level, quality))
                .collect(),
        })
    }

    /// Returns the hover tooltip data of a gem of a skill group of the active build, with the
    /// bonuses that its modifiers and supports give.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, the gem does not
    /// exist or is not in the game data, or the build has an unknown class.
    pub fn socketed_gem_tooltip(
        &self,
        group_index: usize,
        gem_index: usize,
    ) -> Result<GemTooltip, AppError> {
        let doc = self.active_build_ref()?;
        let gem = active_skill_set_ref(doc)
            .and_then(|set| set.groups.get(group_index)?.gems.get(gem_index))
            .ok_or_else(|| not_found(format_args!("gem {gem_index} of group {group_index}")))?;
        let state = self
            .skill_group_gem_states(group_index)?
            .gems
            .into_iter()
            .nth(gem_index);
        let state = state
            .ok_or_else(|| not_found(format_args!("gem {gem_index} of group {group_index}")))?;
        let pick = GemPick {
            name: &gem.name_spec,
            gem_id: gem.gem_id.as_deref(),
            skill_id: gem.skill_id.as_deref(),
        };
        let quality = gem.quality.unwrap_or(0);
        let own = self.gem_tooltip(doc.game, &pick, gem.level.unwrap_or(1), quality)?;
        let effective = self.gem_tooltip(doc.game, &pick, state.level, state.quality)?;
        Ok(GemTooltip {
            effects: effective.effects,
            state: Some(state),
            ..own
        })
    }

    /// The states of the gems of a skill group of the active build, in gem order: the level and
    /// quality with their bonuses, and why a gem does nothing. Also the effects of each active
    /// skill of the group (`AddSocketGroupTooltip`).
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, or the calculation
    /// fails.
    pub fn skill_group_gem_states(&self, group_index: usize) -> Result<GroupGemStates, AppError> {
        let doc = self.active_build_ref()?;
        let not_loaded = || AppError::BundleNotLoaded(doc.game);
        let bundle = self.bundle(doc.game).ok_or_else(not_loaded)?;
        let tree = self.active_tree()?.ok_or_else(not_loaded)?;
        let data = &bundle.data;
        match &bundle.constants {
            GameConstants::Poe1(constants) => {
                let game = pob_poe1::calc::Poe1GameData {
                    tree,
                    data,
                    constants,
                };
                pob_poe1::calc::gem_states(doc, game, group_index)
                    .map_err(|err| AppError::Calc(err.to_string()))
            }
            GameConstants::Poe2(constants) => {
                let game = pob_poe2::calc::Poe2GameData {
                    tree,
                    data,
                    constants,
                    conquest_source: None,
                };
                Ok(pob_poe2::calc::gem_states(doc, game, group_index))
            }
        }
    }
}
