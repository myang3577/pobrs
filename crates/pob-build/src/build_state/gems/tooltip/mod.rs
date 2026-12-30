//! Gem hover tooltips at a gem level and quality, after upstream `GemTooltip.lua`. The backend
//! builds the lines of each game in upstream order, with the stat descriptions of the skills.

mod costs;
#[cfg(test)]
mod gemling_tests;
mod levels;
mod lines;
mod poe1;
mod poe2;
mod quality;
#[cfg(test)]
mod reminder_tests;
#[cfg(test)]
mod tests;
mod usage;

use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::breakdown::lua_format;
use pob_core::skills::gem_state::{GemBonusSource, GemState, GroupGemStates};
use pob_data_gen::constants::{GameConstants, SkillStatMapping};
use pob_data_gen::game_data::{
    CostDef, GameDataBundle, GemDef, SkillDef, SkillLevelDef, StatSetDef,
};
use pob_data_gen::stat_descriptions::{DescribeOptions, StatLine, StatSeries};
use pob_data_gen::tree::TreeNode;
use pob_poe2::calc::GEMLING_QUALITY;

pub use self::levels::{StatSetLevelStats, skill_level_stat_series};
pub use self::lines::{GemLineStyle, GemTextColor, GemTextSpan, GemTooltipLine};
use self::lines::{Lines, span};
pub use self::quality::{GemQualityEffects, PREVIEW_QUALITY, SkillQuality, gem_quality_effects};
use super::{GemPick, MAX_FORM_LEVEL, gem_color, picked_gem};
use crate::build_state::BuildState;
use crate::build_state::edit::{active_skill_set_ref, not_found};
use crate::export::gem_note;
use crate::game_data::tree_versions::is_ruthless_build;
use crate::{BuildError, GameData};

/// A gem hover tooltip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GemTooltip {
    /// Gem display name, or the skill name of a skill without a gem.
    pub name: String,
    /// Upstream gem id. `None` for a skill that no gem grants, such as an item skill.
    pub gem_id: Option<String>,
    /// Id of the skill that the gem grants.
    pub skill_id: String,
    /// Gem color: `str`, `dex`, `int`, or `none`, as [`super::GemOption::color`].
    pub color: String,
    /// The lines of the gem tooltip (`GemTooltip.AddGemTooltip`).
    pub lines: Vec<GemTooltipLine>,
    /// The lines of the tooltip of the gem quality (`slot.quality.tooltipFunc`): the quality
    /// stats of each skill of the gem at +20% quality.
    pub quality_lines: Vec<GemTooltipLine>,
}

/// A gem as a tooltip describes it: upstream `gemInstance` and its `displayEffect`.
struct GemInstance<'a> {
    gem: Option<&'a GemDef>,
    /// The skill that the gem grants, or the skill without a gem.
    skill: &'a SkillDef,
    /// Level of the gem itself.
    level: u32,
    /// Quality of the gem itself.
    quality: u32,
    /// The level, the quality, and their bonuses in the build. `None` for a gem that is in no
    /// skill group.
    state: Option<GemState>,
    /// Whether the gem is corrupted (`PoE` 2).
    corrupted: bool,
    /// Whether alternate gem quality stats apply (`GemlingQuality`, `PoE` 2).
    include_alt_quality: bool,
    /// The build planner note of a gem of a skill group (`PoE` 2). `None` for another gem.
    note: Option<String>,
}

impl GemInstance<'_> {
    /// The level with its bonuses (`displayEffect.level`).
    fn display_level(&self) -> u32 {
        self.state.as_ref().map_or(self.level, |state| state.level)
    }

    /// The quality with its bonuses (`displayEffect.quality`).
    fn display_quality(&self) -> u32 {
        self.state
            .as_ref()
            .map_or(self.quality, |state| state.quality)
    }

    /// The level bonus from `source`, or zero.
    fn level_bonus(&self, source: GemBonusSource) -> i32 {
        let bonuses = self.state.as_ref().map(|state| &state.level_bonuses);
        let bonus = bonuses.and_then(|list| list.iter().find(|bonus| bonus.source == source));
        bonus.map_or(0, |bonus| bonus.amount)
    }

    /// The quality bonus from `source`, or zero.
    fn quality_bonus(&self, source: GemBonusSource) -> i32 {
        let bonuses = self.state.as_ref().map(|state| &state.quality_bonuses);
        let bonus = bonuses.and_then(|list| list.iter().find(|bonus| bonus.source == source));
        bonus.map_or(0, |bonus| bonus.amount)
    }

    /// Whether the gem has the tag `tag`. A skill without a gem has the attack tag when it is an
    /// attack.
    fn has_tag(&self, tag: &str) -> bool {
        self.gem.map_or_else(
            || tag == "attack" && self.skill.skill_types.iter().any(|kind| kind == "Attack"),
            |gem| gem.tags.iter().any(|gem_tag| gem_tag == tag),
        )
    }

    /// Upstream `gemData.naturalMaxLevel`. A skill without a gem has no maximum.
    fn at_max_level(&self) -> bool {
        self.gem
            .is_some_and(|gem| self.level >= gem.natural_max_level)
    }
}

/// The cost of a skill at the level `row`, for example `6 Mana, 10 Life`. `None` without a cost.
#[must_use]
pub fn skill_cost(data: &GameDataBundle, row: &SkillLevelDef) -> Option<String> {
    costs::cost_text(&data.costs, row)
}

/// The reservation of a skill at the level `row`, for example `50% Mana` or `30 Spirit`. `None`
/// without a reservation.
#[must_use]
pub fn skill_reservation(data: &GameDataBundle, row: &SkillLevelDef) -> Option<String> {
    match data.game {
        Game::Poe1 => costs::poe1_reservation_text(&data.costs, row),
        Game::Poe2 => costs::poe2_reservation_text(row),
    }
}

/// The game data that a tooltip reads.
struct TooltipData<'a> {
    game_data: &'a GameData,
    /// Whether the active `PoE` 1 build uses a Ruthless tree.
    ruthless: bool,
}

impl<'a> TooltipData<'a> {
    fn skill(&self, id: &str) -> Option<&'a SkillDef> {
        self.game_data.data.skill_by_id(id)
    }

    /// The resources of skill costs (`data.costs`).
    fn costs(&self) -> &'a [CostDef] {
        &self.game_data.data.costs
    }

    /// The global skill stat map (`data.skillStatMap`).
    fn skill_stat_map(&self) -> &'a BTreeMap<String, SkillStatMapping> {
        match &self.game_data.constants {
            GameConstants::Poe1(constants) => &constants.skill_stat_map,
            GameConstants::Poe2(constants) => &constants.skill_stat_map,
        }
    }

    /// Upstream `describeStats` of the game.
    fn describe(&self, stats: &BTreeMap<String, f64>, scope: &str, quality: bool) -> Vec<StatLine> {
        let data = &self.game_data.data;
        match self.game_data.game {
            Game::Poe1 => pob_poe1::stat_describer::describe_stats(
                data,
                stats,
                scope,
                DescribeOptions {
                    quality,
                    ruthless: self.ruthless,
                },
            ),
            Game::Poe2 => pob_poe2::stat_describer::describe_stats(data, stats, scope, quality),
        }
    }

    /// Varying stat descriptions across a sequence of levels in `scope`.
    fn describe_series(&self, levels: &[BTreeMap<String, f64>], scope: &str) -> Vec<StatSeries> {
        let data = &self.game_data.data;
        match self.game_data.game {
            Game::Poe1 => pob_poe1::stat_describer::describe_stat_series(
                data,
                levels,
                scope,
                DescribeOptions {
                    quality: false,
                    ruthless: self.ruthless,
                },
            ),
            Game::Poe2 => {
                pob_poe2::stat_describer::describe_stat_series(data, levels, scope, false)
            }
        }
    }

    /// Upstream `calcLib.buildSkillInstanceStats` of a stat set at `level` and `quality`.
    fn instance_stats(
        &self,
        skill: &SkillDef,
        set: &StatSetDef,
        level: u32,
        quality: u32,
        include_alt_quality: bool,
    ) -> BTreeMap<String, f64> {
        match &self.game_data.constants {
            GameConstants::Poe1(constants) => {
                pob_poe1::calc::gem_instance_stats(skill, level, quality, constants)
            }
            GameConstants::Poe2(constants) => pob_poe2::calc::gem_instance_stats(
                skill,
                set,
                level,
                quality,
                include_alt_quality,
                constants,
            ),
        }
    }

    /// Adds the requirements line (`build:AddRequirementsToTooltip` of a gem tooltip): `PoE` 1
    /// `Requires Level 70, 155 Int` and a separator, `PoE` 2 `Requires: Level 70, 155 Int`.
    /// Upstream also shows a low attribute when the character has less of it, which a tooltip
    /// without a calculation cannot know.
    fn add_requirements(&self, lines: &mut Lines, instance: &GemInstance<'_>, skill: &SkillDef) {
        let game = self.game_data.game;
        let (shown_above, label, values) = match game {
            Game::Poe1 => (14, ("Requires ", GemTextColor::Label), GemTextColor::Label),
            Game::Poe2 => (7, ("Requires: ", GemTextColor::Label), GemTextColor::Normal),
        };
        let level = level_at(skill, instance.level).map_or(1, |row| row.level_requirement);
        let weights = instance
            .gem
            .map_or((0, 0, 0), |gem| (gem.req_str, gem.req_dex, gem.req_int));
        let requirement = |weight| requirement(game, level, skill.is_support, weight);
        let mut parts = Vec::new();
        if level > 0 {
            parts.push(vec![
                span(values, "Level "),
                span(GemTextColor::Normal, level.to_string()),
            ]);
        }
        for (weight, name) in [(weights.0, "Str"), (weights.1, "Dex"), (weights.2, "Int")] {
            let value = requirement(weight);
            if value > shown_above {
                parts.push(vec![
                    span(GemTextColor::Normal, value.to_string()),
                    span(values, format!(" {name}")),
                ]);
            }
        }
        if parts.is_empty() {
            return;
        }
        let mut spans = vec![span(label.1, label.0)];
        for (index, part) in parts.into_iter().enumerate() {
            if index > 0 {
                spans.push(span(values, ", "));
            }
            spans.extend(part);
        }
        lines.push(GemLineStyle::Body, spans);
        if game == Game::Poe1 {
            lines.separator();
        }
    }
}

/// The level row of `skill` at exactly `level` (`grantedEffect.levels[level]`).
fn level_at(skill: &SkillDef, level: u32) -> Option<&SkillLevelDef> {
    skill.levels.iter().find(|row| row.level == level)
}

/// A gem attribute requirement (`calcLib.getGemStatRequirement`).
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

/// The rules of a build that change the tooltips of its gems.
#[derive(Debug, Clone, Copy, Default)]
struct GemRules {
    include_alt_quality: bool,
    ruthless: bool,
}

/// The tooltip of the gem or skill `pick` without a build ([`BuildState::gem_tooltip`]).
///
/// # Errors
///
/// Returns an error if the gem or skill is not in `game_data`.
pub fn gem_tooltip(
    game_data: &GameData,
    pick: &GemPick<'_>,
    level: u32,
    quality: u32,
) -> Result<GemTooltip, BuildError> {
    picked_tooltip(game_data, pick, (level, quality), GemRules::default())
}

fn picked_tooltip(
    game_data: &GameData,
    pick: &GemPick<'_>,
    (level, quality): (u32, u32),
    rules: GemRules,
) -> Result<GemTooltip, BuildError> {
    let (gem, skill) = resolve(&game_data.data, pick)?;
    let instance = GemInstance {
        gem,
        skill,
        level: level.clamp(1, MAX_FORM_LEVEL),
        quality,
        state: None,
        corrupted: false,
        include_alt_quality: rules.include_alt_quality,
        note: None,
    };
    Ok(tooltip(game_data, &instance, rules.ruthless))
}

/// The name of a gem or a skill without the placeholder for a monster that nobody chose, for
/// example `Spectre` for `Spectre: {0}`.
#[must_use]
pub fn shown_name(name: &str) -> &str {
    let without = name.trim_end().strip_suffix(": {0}");
    without.unwrap_or(name)
}

/// Whether the passive `node` turns on the additional quality effects of gems, as
/// [`pob_poe2::calc::has_gemling_quality`] reads it from the allocated passives. No `PoE` 1 passive
/// does.
///
/// # Errors
///
/// Returns an error if the modifier parser is not available.
pub fn grants_gemling_quality(game_data: &GameData, node: &TreeNode) -> Result<bool, BuildError> {
    if game_data.game != Game::Poe2 {
        return Ok(false);
    }
    let parser = game_data.poe2_parser()?;
    Ok(node.stats.iter().any(|line| {
        let parsed = parser.parse_shared(line);
        parsed.is_complete()
            && parsed
                .mods
                .iter()
                .any(|modifier| modifier.name == GEMLING_QUALITY)
    }))
}

/// The gem of `pick` and the skill that it grants, or the skill of `pick` without a gem.
fn resolve<'a>(
    data: &'a GameDataBundle,
    pick: &GemPick<'_>,
) -> Result<(Option<&'a GemDef>, &'a SkillDef), BuildError> {
    let gem = picked_gem(data, pick);
    let skill = gem
        .map(|gem| gem.granted_effect_id.as_str())
        .or(pick.skill_id)
        .and_then(|id| data.skill_by_id(id))
        .ok_or_else(|| BuildError::NotFound(format!("gem '{}'", pick.name)))?;
    Ok((gem, skill))
}

/// `string.format("%.2f", value)`.
fn two_places(value: f64) -> String {
    lua_format::f(value, 2)
}

impl BuildState {
    /// Returns the hover tooltip of a gem of `game` at gem `level` and `quality`. The gem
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
    ) -> Result<GemTooltip, BuildError> {
        let game_data = self
            .game_data(game)
            .ok_or(BuildError::GameDataNotLoaded(game))?;
        let rules = GemRules {
            include_alt_quality: self.active_gemling_quality(game, game_data),
            ruthless: self.active_build_is_ruthless(game),
        };
        picked_tooltip(game_data, pick, (level, quality), rules)
    }

    fn active_build_is_ruthless(&self, game: Game) -> bool {
        self.active_build_ref()
            .is_ok_and(|doc| doc.game == game && is_ruthless_build(doc))
    }

    fn active_gemling_quality(&self, game: Game, game_data: &GameData) -> bool {
        if game != Game::Poe2 {
            return false;
        }
        let Ok(doc) = self.active_build_ref() else {
            return false;
        };
        if doc.game != Game::Poe2 {
            return false;
        }
        let Ok(Some(tree)) = self.active_tree() else {
            return false;
        };
        let GameConstants::Poe2(constants) = &game_data.constants else {
            return false;
        };
        let Ok(parser) = game_data.poe2_parser() else {
            return false;
        };
        let poe2_data = pob_poe2::calc::Poe2GameData {
            tree,
            data: &game_data.data,
            constants,
            parser,
            conquest_source: None,
        };
        pob_poe2::calc::has_gemling_quality(doc, poe2_data)
    }

    /// Returns the hover tooltip of a gem of a skill group of the active build, with the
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
    ) -> Result<GemTooltip, BuildError> {
        let doc = self.active_build_ref()?;
        let missing = || not_found(format_args!("gem {gem_index} of group {group_index}"));
        let spec = active_skill_set_ref(doc)
            .and_then(|set| set.groups.get(group_index)?.gems.get(gem_index))
            .ok_or_else(missing)?;
        let group_states = self.skill_group_gem_states(group_index)?;
        let include_alt_quality = group_states.gemling_quality;
        let state = group_states
            .gems
            .into_iter()
            .nth(gem_index)
            .ok_or_else(missing)?;
        let game_data = self
            .game_data(doc.game)
            .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
        let pick = GemPick {
            name: &spec.name_spec,
            gem_id: spec.gem_id.as_deref(),
            skill_id: spec.skill_id.as_deref(),
        };
        let (gem, skill) = resolve(&game_data.data, &pick)?;
        let instance = GemInstance {
            gem,
            skill,
            level: spec.level.unwrap_or(1),
            quality: spec.quality.unwrap_or(0),
            state: Some(state),
            corrupted: spec.corrupted,
            include_alt_quality,
            note: (doc.game == Game::Poe2).then(|| gem_note(spec).unwrap_or_default().to_owned()),
        };
        let ruthless = self.active_build_is_ruthless(doc.game);
        Ok(tooltip(game_data, &instance, ruthless))
    }

    /// The states of the gems of a skill group of the active build, in gem order: the level and
    /// quality with their bonuses, and why a gem does nothing. Also the effects of each active
    /// skill of the group (`AddSocketGroupTooltip`).
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, or the calculation
    /// fails.
    pub fn skill_group_gem_states(&self, group_index: usize) -> Result<GroupGemStates, BuildError> {
        let doc = self.active_build_ref()?;
        let not_loaded = || BuildError::GameDataNotLoaded(doc.game);
        let game_data = self.game_data(doc.game).ok_or_else(not_loaded)?;
        let tree = self.active_tree()?.ok_or_else(not_loaded)?;
        let data = &game_data.data;
        match &game_data.constants {
            GameConstants::Poe1(constants) => {
                let game = pob_poe1::calc::Poe1GameData::new(
                    tree,
                    data,
                    constants,
                    game_data.poe1_parser()?,
                );
                pob_poe1::calc::gem_states(doc, game, group_index)
                    .map_err(|err| BuildError::Calc(err.to_string()))
            }
            GameConstants::Poe2(constants) => {
                let game = pob_poe2::calc::Poe2GameData::new(
                    tree,
                    data,
                    constants,
                    game_data.poe2_parser()?,
                );
                pob_poe2::calc::gem_states(doc, game, group_index)
                    .map_err(|err| BuildError::Calc(err.to_string()))
            }
        }
    }
}

/// The tooltip of `instance` in the layout of its game.
fn tooltip(game_data: &GameData, instance: &GemInstance<'_>, ruthless: bool) -> GemTooltip {
    let data = TooltipData {
        game_data,
        ruthless,
    };
    let (lines, quality_lines) = match game_data.game {
        Game::Poe1 => (
            poe1::lines(&data, instance),
            quality::poe1_lines(&data, instance),
        ),
        Game::Poe2 => (
            poe2::lines(&data, instance),
            quality::poe2_lines(&data, instance),
        ),
    };
    GemTooltip {
        name: shown_name(instance.gem.map_or(&instance.skill.name, |gem| &gem.name)).to_owned(),
        gem_id: instance.gem.map(|gem| gem.id.clone()),
        skill_id: instance.skill.id.clone(),
        color: instance
            .gem
            .map_or("none", |def| gem_color(&game_data.data, def))
            .to_owned(),
        lines,
        quality_lines,
    }
}
