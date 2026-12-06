//! Gem list, skill/gem calculation edits, and support gem ranking.

mod edits;
#[cfg(test)]
pub(in crate::state) mod edits_tests;
mod support_ranking;
mod support_ranking_cache;
#[cfg(test)]
mod support_ranking_tests;
#[cfg(test)]
mod tests;

pub use edits::{GemUpdate, PatchField, SkillGroupUpdate};
pub use support_ranking::{
    SupportRankEntry, SupportRankStat, SupportRankingBatch, SupportRankingResult,
    SupportRankingSnapshot, support_ranking_workers,
};
pub(super) use support_ranking_cache::SupportRankingCache;

use pob_core::Game;
use pob_core::build_xml::{GemSpec, SkillGroup};
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef};
use serde::{Deserialize, Serialize};

use super::AppState;
use super::edit::{active_skill_set_ref, not_found, skill_group_mut};
use crate::AppError;

/// Highest gem level that the gem forms accept.
const MAX_FORM_LEVEL: u32 = 40;

/// A gem that a user can pick to add to a skill group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GemOption {
    /// Display name, for example `Fireball`. It is the name that the add gem command takes.
    pub name: String,
    /// Upstream gem id. Gems can share a name, so the add gem command resolves the gem by id.
    pub gem_id: String,
    /// Id of the skill that the gem grants.
    pub skill_id: String,
    /// True for support gems.
    pub is_support: bool,
    /// Gem color from the highest attribute requirement: `str`, `dex`, `int`, or `none` when
    /// there is no highest requirement.
    pub color: String,
    /// Level that a new gem starts with: the natural maximum level, within the form limits.
    pub default_level: u32,
    /// Sorted gem tags.
    pub tags: Vec<String>,
}

/// The gem that the user picked, by name and optional ids.
#[derive(Debug, Clone, Copy)]
pub struct GemPick<'a> {
    /// Display name of the gem.
    pub name: &'a str,
    /// Upstream gem id from the gem browser.
    pub gem_id: Option<&'a str>,
    /// Id of the granted skill from the gem browser.
    pub skill_id: Option<&'a str>,
}

impl<'a> GemPick<'a> {
    /// A pick by name only.
    #[must_use]
    pub const fn named(name: &'a str) -> Self {
        Self {
            name,
            gem_id: None,
            skill_id: None,
        }
    }
}

/// Returns the gem color of the attribute requirement weights.
fn gem_color(def: &GemDef) -> &'static str {
    let (str, dex, int) = (def.req_str, def.req_dex, def.req_int);
    if str > dex && str > int {
        "str"
    } else if dex > str && dex > int {
        "dex"
    } else if int > str && int > dex {
        "int"
    } else {
        "none"
    }
}

impl GemOption {
    fn from_def(def: &GemDef) -> Self {
        Self {
            name: def.name.clone(),
            gem_id: def.id.clone(),
            skill_id: def.granted_effect_id.clone(),
            is_support: def.is_support,
            color: gem_color(def).to_owned(),
            default_level: def.natural_max_level.clamp(1, MAX_FORM_LEVEL),
            tags: def.tags.clone(),
        }
    }
}

/// The number of parts of the skill that a gem grants. Zero when the skill has no parts or the
/// skill is not in the game data.
#[must_use]
pub fn gem_part_count(data: &GameDataBundle, gem: &GemSpec) -> u32 {
    gem.skill_id
        .as_deref()
        .and_then(|id| data.skill_by_id(id))
        .or_else(|| {
            let gem_def = gem
                .gem_id
                .as_deref()
                .and_then(|id| data.gem_by_id(id))
                .or_else(|| data.gem_by_name(&gem.name_spec))?;
            data.skill_for_gem(gem_def)
        })
        .map_or(0, |skill| skill.part_count)
}

/// Whether `gem` is a support gem. Resolves through `data` when loaded (by `skill_id`, `gem_id`,
/// then `name_spec`) and falls back to the `" Support"` suffix when unloaded.
#[must_use]
pub fn gem_is_support(data: Option<&GameDataBundle>, gem: &GemSpec) -> bool {
    let Some(data) = data else {
        return gem.name_spec.ends_with(" Support");
    };
    let gem_def = gem
        .gem_id
        .as_deref()
        .and_then(|id| data.gem_by_id(id))
        .or_else(|| data.gem_by_name(&gem.name_spec));
    let skill = gem
        .skill_id
        .as_deref()
        .and_then(|id| data.skill_by_id(id))
        .or_else(|| gem_def.and_then(|def| data.skill_for_gem(def)));
    skill.map_or_else(
        || gem_def.map_or_else(|| gem.name_spec.ends_with(" Support"), |def| def.is_support),
        |skill| skill.is_support,
    )
}

/// Returns the display names of the enabled active skills in `group`, in the exact order that the
/// `game` calculation indexes with `group.main_active_skill`.
///
/// When `data` is `None`, falls back to enabled gems whose `name_spec` does not end with
/// `" Support"`.
#[must_use]
pub fn group_active_skills(
    game: Game,
    data: Option<&GameDataBundle>,
    group: &SkillGroup,
) -> Vec<String> {
    match (game, data) {
        (Game::Poe1, Some(data)) => pob_poe1::calc::group_active_skill_names(data, group),
        (Game::Poe2, Some(data)) => pob_poe2::calc::group_active_skill_names(data, group),
        (_, None) => group
            .gems
            .iter()
            .filter(|gem| gem.enabled && !gem.name_spec.ends_with(" Support"))
            .map(|gem| gem.name_spec.clone())
            .collect(),
    }
}

/// One enabled active skill in a socket group, with its granting gem index and own part count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveSkillOption {
    /// Display name of the active skill, in `main_active_skill` index order.
    pub name: String,
    /// Index in `group.gems` of the gem that grants this active skill.
    pub gem_index: usize,
    /// Number of parts of this specific granted skill. Zero when single-part or unloaded.
    pub part_count: u32,
}

fn gem_grants_effect(def: &GemDef, effect_id: &str) -> bool {
    def.granted_effect_id.eq_ignore_ascii_case(effect_id)
        || def
            .secondary_granted_effect_id
            .as_deref()
            .is_some_and(|sec| sec.eq_ignore_ascii_case(effect_id))
}

fn resolve_gem_def<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Option<&'a GemDef> {
    let hints: Vec<&str> = [gem.variant_id.as_deref(), gem.skill_id.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    let matches_hints =
        |def: &GemDef| hints.is_empty() || hints.iter().any(|hint| gem_grants_effect(def, hint));
    let by_id = gem.gem_id.as_deref().and_then(|id| data.gem_by_id(id));
    let by_name = data.gem_by_name(&gem.name_spec);
    if let Some(def) = by_id.filter(|d| matches_hints(d)) {
        return Some(def);
    }
    if let Some(def) = by_name.filter(|d| matches_hints(d)) {
        return Some(def);
    }
    hints
        .into_iter()
        .find_map(|hint| {
            data.gems
                .iter()
                .filter(|def| gem_grants_effect(def, hint))
                .min_by_key(|def| {
                    (
                        !def.granted_effect_id.eq_ignore_ascii_case(hint),
                        !def.name.eq_ignore_ascii_case(&gem.name_spec),
                    )
                })
        })
        .or(by_id)
        .or(by_name)
}

fn skill_display_name<'a>(gem: &'a GemSpec, skill: &'a SkillDef) -> &'a str {
    if skill.name.is_empty() {
        &gem.name_spec
    } else {
        &skill.name
    }
}

fn match_candidate_part_count(
    gem: &GemSpec,
    candidates: &[(&SkillDef, bool)],
    name: &str,
    fallback: u32,
) -> u32 {
    let matching: Vec<_> = candidates
        .iter()
        .copied()
        .filter(|&(skill, _)| skill_display_name(gem, skill) == name)
        .collect();
    if let Some((skill, _)) = matching.iter().copied().find(|&(_, enabled)| enabled) {
        return skill.part_count;
    }
    matching
        .first()
        .map_or(fallback, |(skill, _)| skill.part_count)
}

fn single_gem_part_counts(
    game: Game,
    data: &GameDataBundle,
    gem: &GemSpec,
    names: &[String],
) -> Vec<u32> {
    if game != Game::Poe1 {
        return vec![gem_part_count(data, gem); names.len()];
    }
    let gem_def = resolve_gem_def(data, gem);
    let fallback = gem
        .skill_id
        .as_deref()
        .and_then(|id| data.skill_by_id(id))
        .or_else(|| gem_def.and_then(|def| data.skill_for_gem(def)))
        .map_or(0, |skill| skill.part_count);
    let Some(sec_id) = gem_def.and_then(|def| def.secondary_granted_effect_id.as_deref()) else {
        return vec![fallback; names.len()];
    };
    let primary_id = gem_def.map_or("", |def| def.granted_effect_id.as_str());
    let candidates: Vec<(&SkillDef, bool)> = [
        (data.skill_by_id(primary_id), gem.enable_global1),
        (data.skill_by_id(sec_id), gem.enable_global2),
    ]
    .into_iter()
    .filter_map(|(skill, enabled)| skill.filter(|s| !s.is_support).map(|s| (s, enabled)))
    .collect();
    if candidates.len() == names.len() {
        return candidates.into_iter().map(|(s, _)| s.part_count).collect();
    }
    names
        .iter()
        .map(|name| match_candidate_part_count(gem, &candidates, name, fallback))
        .collect()
}

/// Returns the enabled active skills of `group` with their granting gem index and own part count,
/// in `group.main_active_skill` index order.
#[must_use]
pub fn group_active_skill_options(
    game: Game,
    data: Option<&GameDataBundle>,
    group: &SkillGroup,
) -> Vec<ActiveSkillOption> {
    // A gem can grant more than one active skill, so inspect each gem alone in socket order.
    let mut single = group.clone();
    let mut options = Vec::new();
    for (gem_index, gem) in group.gems.iter().enumerate() {
        single.gems = vec![gem.clone()];
        let names = group_active_skills(game, data, &single);
        if names.is_empty() {
            continue;
        }
        let parts = data.map_or_else(
            || vec![0; names.len()],
            |bundle| single_gem_part_counts(game, bundle, gem, &names),
        );
        for (name, part_count) in names.into_iter().zip(parts) {
            options.push(ActiveSkillOption {
                name,
                gem_index,
                part_count,
            });
        }
    }
    options
}

/// Returns the index in `group.gems` of the gem that grants each entry of
/// [`group_active_skills`], in the same order.
#[must_use]
pub fn group_active_skill_gems(
    game: Game,
    data: Option<&GameDataBundle>,
    group: &SkillGroup,
) -> Vec<usize> {
    group_active_skill_options(game, data, group)
        .into_iter()
        .map(|option| option.gem_index)
        .collect()
}

impl AppState {
    /// Lists the gems of a game, sorted by name, then active before support, then skill id.
    /// Gems with the same name and kind appear once. The list is empty when no data of the game
    /// is loaded.
    #[must_use]
    pub fn list_gems(&self, game: Game) -> Vec<GemOption> {
        let Some(bundle) = self.bundle(game) else {
            return Vec::new();
        };
        let mut options: Vec<GemOption> =
            bundle.data.gems.iter().map(GemOption::from_def).collect();
        options.sort_by(|a, b| {
            (&a.name, a.is_support, &a.skill_id).cmp(&(&b.name, b.is_support, &b.skill_id))
        });
        options.dedup_by(|b, a| a.name == b.name && a.is_support == b.is_support);
        options
    }

    /// Sets the skill part of a gem of a skill group of the active skill set. Parts are 1-based.
    /// The part is limited to `1..=max(part count, 1)` of the skill when the game data is loaded.
    /// A skill without parts accepts part 1 only.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the part is zero or more than the part count of
    /// the skill, or the group or gem does not exist.
    pub fn set_gem_skill_part(
        &mut self,
        group_index: usize,
        gem_index: usize,
        skill_part: u32,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let gem = active_skill_set_ref(doc)
                .and_then(|set| set.groups.get(group_index))
                .and_then(|group| group.gems.get(gem_index))
                .ok_or_else(|| {
                    not_found(format_args!("gem {gem_index} of skill group {group_index}"))
                })?;
            let max_part = state
                .bundle(doc.game)
                .map(|bundle| gem_part_count(&bundle.data, gem).max(1));
            if skill_part == 0 || max_part.is_some_and(|max| skill_part > max) {
                return Err(AppError::InvalidInput(format!(
                    "skill part {skill_part} is not in 1..={}",
                    max_part.unwrap_or(skill_part)
                )));
            }
            let group = skill_group_mut(state.active_build_mut()?, group_index)?;
            group.gems[gem_index].skill_part = Some(skill_part);
            Ok(())
        })
    }

    /// The `(gem id, skill id)` of a gem. The gem id wins, then the skill id, then the name,
    /// because two gems can share one name, such as an active and a support gem.
    pub(super) fn resolve_gem(&self, game: Game, pick: &GemPick<'_>) -> Option<(String, String)> {
        let data = &self.bundle(game)?.data;
        let def = pick
            .gem_id
            .and_then(|id| data.gem_by_id(id))
            .or_else(|| {
                let id = pick.skill_id?;
                data.gems.iter().find(|gem| gem.granted_effect_id == id)
            })
            .or_else(|| data.gem_by_name(pick.name))?;
        Some((def.id.clone(), def.granted_effect_id.clone()))
    }
}
