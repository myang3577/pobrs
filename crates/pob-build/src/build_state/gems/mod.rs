//! Gem list, skill/gem calculation edits, and the gem ranking.

mod choices;
mod edits;
#[cfg(test)]
pub(crate) mod edits_tests;
#[cfg(test)]
mod gem_state_tests;
mod group_detail;
mod groups;
#[cfg(test)]
mod groups_tests;
mod monsters;
mod options;
mod ranking;
mod source_groups;
mod support_fit;
#[cfg(test)]
mod tests;
mod tooltip;

pub use choices::SkillChoicesUpdate;
pub(crate) use choices::{find_choice_group, main_group_index};
pub use edits::{GemCorruption, GemUpdate, PatchField, SkillGroupUpdate};
pub use group_detail::{
    GroupSockets, ItemSockets, OptimizeSockets, SkillEditPreview, gem_error, group_sockets,
    optimize_sockets_states,
};
pub(crate) use group_detail::{chosen_gem_spec, place_gem, unplace_gem};
pub use groups::{GemPaste, SkillGroupPaste};
pub use monsters::{
    GemMinion, MonsterLevelBase, MonsterLibrary, MonsterLibraryCatalog, MonsterOption,
};
pub(crate) use options::new_gem_defaults;
pub(super) use ranking::GemRankingCache;
pub use ranking::{
    GemRankEntry, GemRankStat, GemRankingBatch, GemRankingResult, GemRankingSnapshot, SupportGain,
    SupportGainSnapshot, gem_ranking_workers,
};
pub use source_groups::{GroupSource, group_source, is_granted_gem};
pub use support_fit::gem_supports;
pub use tooltip::{
    GemLineStyle, GemQualityEffects, GemTextColor, GemTextSpan, GemTooltip, GemTooltipLine,
    PREVIEW_QUALITY, SkillQuality, StatSetLevelStats, gem_quality_effects, gem_tooltip,
    grants_gemling_quality, shown_name, skill_cost, skill_level_stat_series, skill_reservation,
};

use pob_core::Game;
use pob_core::build_xml::{GemSpec, SkillGroup};
use pob_data_gen::game_data::{GameDataBundle, GemColor, GemDef, GemListing, SkillDef};

use super::BuildState;
use crate::GameData;

/// Highest gem level that the gem forms accept.
pub(super) const MAX_FORM_LEVEL: u32 = 40;
/// Highest gem, mine, stage, or group skill count that edits accept.
pub(super) const MAX_SKILL_COUNT: u32 = 999;

/// A gem that a user can pick to add to a skill group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GemOption {
    /// Display name, for example `Fireball`. It is the name that the add gem command takes.
    pub name: String,
    /// Upstream gem id. Gems can share a name, so the add gem command resolves the gem by id.
    pub gem_id: String,
    /// Base item ID of the gem, which is the key of its item art.
    pub base_id: String,
    /// Id of the skill that the gem grants.
    pub skill_id: String,
    /// True for support gems.
    pub is_support: bool,
    /// Gem color from the exported granted skill color: `str`, `dex`, `int`, or `none`.
    pub color: String,
    /// The natural maximum level, within the form limits. The gem hover card shows this level.
    pub default_level: u32,
    /// Character level that the first level of the gem requires. Match Character Level hides
    /// the gem below it.
    pub level_requirement: u32,
    /// Whether the gem is in the second choice of Show support gems: an exceptional or legacy
    /// awakened gem (`PoE` 1), or a gem whose granted skill is a lineage skill (`PoE` 2).
    pub is_exceptional: bool,
    /// Sorted gem tags.
    pub tags: Vec<String>,
    /// Gem lists that offer the gem.
    pub listing: GemListing,
    /// Whether the gem can be the imbued support of a skill group (`PoE` 1).
    pub can_imbue: bool,
    /// See [`GemDef::uncut_support_level`].
    pub uncut_support_level: Option<u32>,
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

/// Returns the exported color attribute of the gem's granted skill (`SkillDef::color`).
fn gem_color(data: &GameDataBundle, def: &GemDef) -> &'static str {
    data.skill_for_gem(def)
        .and_then(|skill| skill.color)
        .map_or("none", GemColor::attribute)
}

/// The gem definition of `pick`. A gem with both the gem id and the skill id wins, then the skill
/// id, then the gem id, then the name, because two gems can share one name, such as an active and a
/// support gem. The gem id alone is not enough: upstream saves the game ID, and the game ID of
/// Siege Ballista is the gem id of Artillery Ballista.
///
/// When `gem_id` lookup does not match and `skill_id` matches a skill in `data` that no gem grants
/// (such as an item-granted skill whose display name collides with a gem name), returns `None`
/// instead of falling back to `gem_by_name`. The game ID comes last: it finds a gem whose name and
/// skill changed after the save.
pub(super) fn picked_gem<'a>(data: &'a GameDataBundle, pick: &GemPick<'_>) -> Option<&'a GemDef> {
    let by_id = pick.gem_id.and_then(|id| data.gem_by_id(id));
    let grants = |gem: &&GemDef| pick.skill_id.is_none_or(|id| gem.granted_effect_id == id);
    let found = by_id
        .filter(grants)
        .or_else(|| {
            pick.skill_id
                .and_then(|_| data.gems.iter().find(|gem| grants(gem)))
        })
        .or(by_id);
    if found.is_some() {
        return found;
    }
    if pick
        .skill_id
        .is_some_and(|id| data.skill_by_id(id).is_some())
    {
        return None;
    }
    data.gem_by_name(pick.name.trim()).or_else(|| {
        data.gems
            .iter()
            .find(|gem| Some(gem.game_id.as_str()) == pick.gem_id)
    })
}

/// The gem color (see [`GemOption::color`]) of the gem definition of `gem`, resolved like
/// [`picked_gem`]. `None` when no gem definition matches, for example for an item skill.
#[must_use]
pub fn gem_spec_color(data: &GameDataBundle, gem: &GemSpec) -> Option<&'static str> {
    spec_gem(data, gem).map(|def| gem_color(data, def))
}

/// The base item ID (see [`GemOption::base_id`]) of the gem definition of `gem`, resolved like
/// [`gem_spec_color`].
#[must_use]
pub fn gem_spec_base_id<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Option<&'a str> {
    spec_gem(data, gem).map(|def| def.game_id.as_str())
}

/// The level of the Uncut Support Gem (see [`GemDef::uncut_support_level`]) of the gem definition
/// of `gem`, resolved like [`gem_spec_color`].
#[must_use]
pub fn gem_spec_uncut_support_level(data: &GameDataBundle, gem: &GemSpec) -> Option<u32> {
    spec_gem(data, gem).and_then(GemDef::uncut_support_level)
}

fn spec_gem<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Option<&'a GemDef> {
    let pick = GemPick {
        name: &gem.name_spec,
        gem_id: gem.gem_id.as_deref(),
        skill_id: gem.skill_id.as_deref(),
    };
    picked_gem(data, &pick)
}

impl GemOption {
    /// The option of a gem.
    fn new(data: &GameDataBundle, def: &GemDef) -> Self {
        let second = def.secondary_granted_effect_id.as_deref();
        let grants_skill = second
            .and_then(|id| data.skill_by_id(id))
            .is_some_and(|skill| !skill.is_support);
        let has_tag = |name: &str| def.tags.iter().any(|tag| tag == name);
        let skill = data.skill_by_id(&def.granted_effect_id);
        let is_legacy = def.listing == GemListing::Legacy;
        let is_legacy_awakened =
            is_legacy && skill.is_some_and(|skill| skill.plus_version_of.is_some());
        let is_exceptional = match data.game {
            Game::Poe1 => has_tag("exceptional") || is_legacy_awakened,
            Game::Poe2 => def.is_lineage,
        };
        Self {
            name: def.name.clone(),
            gem_id: def.id.clone(),
            base_id: def.game_id.clone(),
            skill_id: def.granted_effect_id.clone(),
            is_support: def.is_support,
            color: gem_color(data, def).to_owned(),
            default_level: def.natural_max_level.clamp(1, MAX_FORM_LEVEL),
            level_requirement: options::first_level_requirement(skill),
            is_exceptional,
            tags: def.tags.clone(),
            listing: def.listing,
            can_imbue: data.game == Game::Poe1
                && def.is_support
                && !is_legacy
                && !has_tag("exceptional")
                && !grants_skill,
            uncut_support_level: def.uncut_support_level(),
        }
    }
}

/// The skill (granted effect) that a gem grants. Resolves by `skill_id`, then by the gem
/// definition from `gem_id` or `name_spec`. `None` when the skill is not in the game data.
#[must_use]
pub fn gem_skill<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Option<&'a SkillDef> {
    gem.skill_id
        .as_deref()
        .and_then(|id| data.skill_by_id(id))
        .or_else(|| {
            let gem_def = spec_gem(data, gem)?;
            data.skill_for_gem(gem_def)
        })
}

/// The active skills that a Vaal gem grants, as the name of each and whether it is enabled. Empty
/// for other gems.
#[must_use]
pub fn vaal_gem_skills(data: &GameDataBundle, gem: &GemSpec) -> Vec<(String, bool)> {
    let pick = GemPick {
        name: &gem.name_spec,
        gem_id: gem.gem_id.as_deref(),
        skill_id: gem.skill_id.as_deref(),
    };
    let Some(def) = picked_gem(data, &pick).filter(|def| def.tags.iter().any(|tag| tag == "vaal"))
    else {
        return Vec::new();
    };
    let secondary = def.secondary_granted_effect_id.as_ref();
    [
        (Some(&def.granted_effect_id), gem.enable_global1),
        (secondary, gem.enable_global2),
    ]
    .into_iter()
    .filter_map(|(id, enabled)| {
        let skill = data.skill_by_id(id?)?;
        (!skill.is_support).then(|| (skill.name.clone(), enabled))
    })
    .collect()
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

/// One enabled active skill in a socket group, with its granting gem index and own part count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveSkillOption {
    /// Display name of the active skill, in `main_active_skill` index order.
    pub name: String,
    /// Index in `group.gems` of the gem that grants this active skill.
    pub gem_index: usize,
    /// Granted effect ID of this active skill. `None` when unloaded.
    pub skill_id: Option<String>,
    /// Number of parts of this specific granted skill. Zero when single-part or unloaded.
    pub part_count: u32,
}

/// Returns the enabled active skills of `group` with their granting gem index and own part count,
/// in `group.main_active_skill` index order.
///
/// When `data` is `None`, falls back to enabled gems whose `name_spec` does not end with
/// `" Support"`.
#[must_use]
pub fn group_active_skill_options(
    game: Game,
    data: Option<&GameDataBundle>,
    group: &SkillGroup,
) -> Vec<ActiveSkillOption> {
    let Some(data) = data else {
        return group
            .gems
            .iter()
            .enumerate()
            .filter(|(_, gem)| gem.enabled && !gem.name_spec.ends_with(" Support"))
            .map(|(gem_index, gem)| ActiveSkillOption {
                name: gem.name_spec.clone(),
                gem_index,
                skill_id: None,
                part_count: 0,
            })
            .collect();
    };
    let entries = match game {
        Game::Poe1 => pob_poe1::calc::group_active_skill_entries(data, group),
        Game::Poe2 => pob_poe2::calc::group_active_skill_entries(data, group),
    };
    entries
        .into_iter()
        .map(|(gem_index, skill)| {
            let gem = &group.gems[gem_index];
            let name = active_skill_display_name(game, data, gem, skill);
            ActiveSkillOption {
                name,
                gem_index,
                skill_id: Some(skill.id.clone()),
                part_count: skill.part_count(),
            }
        })
        .collect()
}

/// The label of a socket group (upstream `group.displayLabel`): its own label, or the name of each
/// enabled active gem, or `<No active skills>`.
///
/// When `data` is `None`, it names the enabled gems whose `name_spec` does not end with
/// `" Support"`.
#[must_use]
pub fn group_display_label(
    game: Game,
    data: Option<&GameDataBundle>,
    group: &SkillGroup,
) -> String {
    let Some(data) = data else {
        return group.display_label(
            group
                .gems
                .iter()
                .filter(|gem| gem.enabled && !gem.name_spec.ends_with(" Support"))
                .map(|gem| gem.name_spec.as_str()),
        );
    };
    match game {
        Game::Poe1 => pob_poe1::calc::group_display_label(group, data),
        Game::Poe2 => pob_poe2::calc::group_display_label(group, data),
    }
}

/// Formats an active skill's display name (`Build.lua:2115`, `PoE 2 CalcActiveSkill.lua:268-282`).
fn active_skill_display_name(
    game: Game,
    data: &GameDataBundle,
    gem: &GemSpec,
    skill: &SkillDef,
) -> String {
    if skill.name.is_empty() {
        return gem.name_spec.clone();
    }
    if game == Game::Poe2 {
        for prefix in ["Companion:", "Spectre:"] {
            if skill.name.starts_with(prefix) {
                let minion_name = gem
                    .minion
                    .minion
                    .as_deref()
                    .and_then(|id| data.minions.get(id))
                    .map(|m| m.name.as_str());
                if let Some(name) = minion_name {
                    return format!("{prefix} {name}");
                }
                if gem.name_spec.starts_with(prefix) {
                    return gem.name_spec.clone();
                }
            }
        }
    }
    skill.display_name()
}

impl BuildState {
    /// Lists the gems of a game that its gem lists offer, sorted by name, then active before
    /// support, then gems that still drop, then skill id. Gems with the same name and kind appear
    /// once. The list is empty when no data of the game is loaded.
    #[must_use]
    pub fn list_gems(&self, game: Game) -> Vec<GemOption> {
        let Some(game_data) = self.game_data(game) else {
            return Vec::new();
        };
        game_data.gem_options(|def| def.listing != GemListing::Hidden)
    }
}

impl GameData {
    /// The gems of the reference, including minion skills that the gem picker hides.
    #[must_use]
    pub fn reference_gems(&self) -> Vec<GemOption> {
        self.gem_options(|def| {
            def.listing != GemListing::Hidden
                || support_fit::granted_skills(&self.data, def)
                    .any(|skill| !skill.minion_list.is_empty())
        })
    }

    fn gem_options(&self, include: impl Fn(&GemDef) -> bool) -> Vec<GemOption> {
        let mut options: Vec<GemOption> = self
            .data
            .gems
            .iter()
            .filter(|def| include(def))
            .map(|def| GemOption::new(&self.data, def))
            .collect();
        options.sort_by(|a, b| {
            let key = |gem: &GemOption| (gem.is_support, gem.listing == GemListing::Legacy);
            (&a.name, key(a), &a.skill_id).cmp(&(&b.name, key(b), &b.skill_id))
        });
        options.dedup_by(|b, a| a.name == b.name && a.is_support == b.is_support);
        options
    }
}

impl BuildState {
    /// The `(gem id, skill id)` of a gem. The gem id wins, then the skill id, then the name,
    /// because two gems can share one name, such as an active and a support gem.
    pub(super) fn resolve_gem(&self, game: Game, pick: &GemPick<'_>) -> Option<(String, String)> {
        let data = &self.game_data(game)?.data;
        let def = picked_gem(data, pick)?;
        Some((def.id.clone(), def.granted_effect_id.clone()))
    }
}
