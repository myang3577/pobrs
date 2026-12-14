//! Gem list, skill/gem calculation edits, and the gem ranking.

mod choices;
mod edits;
#[cfg(test)]
pub(in crate::state) mod edits_tests;
#[cfg(test)]
mod gem_state_tests;
mod groups;
#[cfg(test)]
mod groups_tests;
mod monsters;
mod options;
mod ranking;
mod sockets;
mod source_groups;
#[cfg(test)]
mod tests;
mod tooltip;
#[cfg(test)]
mod tooltip_tests;

pub use choices::SkillChoicesUpdate;
pub(crate) use choices::{find_choice_group, main_group_index};
pub use edits::{GemCorruption, GemUpdate, PatchField, SkillGroupUpdate};
pub use groups::{GemPaste, SkillGroupPaste};
pub use monsters::{MonsterLibrary, MonsterOption};
pub(crate) use options::new_gem_defaults;
pub(super) use ranking::GemRankingCache;
pub use ranking::{
    GemRankEntry, GemRankStat, GemRankingBatch, GemRankingResult, GemRankingSnapshot,
    gem_ranking_workers,
};
pub use sockets::{OptimiseSockets, optimise_sockets_states};
pub use source_groups::{GroupSource, group_source, is_granted_gem};
pub use tooltip::{
    GemCost, GemEffectTooltip, GemRequirements, GemReservation, GemStatSet, GemStatValue,
    GemTooltip,
};

use pob_core::Game;
use pob_core::build_xml::{GemSpec, SkillGroup};
use pob_data_gen::game_data::{GameDataBundle, GemDef, GemListing, SkillDef};
use serde::{Deserialize, Serialize};

use super::AppState;
use super::edit::{active_skill_set_ref, not_found};
use crate::AppError;

/// Highest gem level that the gem forms accept.
pub(super) const MAX_FORM_LEVEL: u32 = 40;
/// Highest gem, mine, stage, or group skill count that edits accept.
pub(super) const MAX_SKILL_COUNT: u32 = 999;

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

/// The gem definition of `pick`. The gem id wins, then the skill id, then the name, because two
/// gems can share one name, such as an active and a support gem.
///
/// When `gem_id` lookup does not match and `skill_id` matches a skill in `data` that no gem grants
/// (such as an item-granted skill whose display name collides with a gem name), returns `None`
/// instead of falling back to `gem_by_name`.
pub(super) fn picked_gem<'a>(data: &'a GameDataBundle, pick: &GemPick<'_>) -> Option<&'a GemDef> {
    if let Some(gem) = pick.gem_id.and_then(|id| data.gem_by_id(id)) {
        return Some(gem);
    }
    if let Some(skill_id) = pick.skill_id {
        if let Some(gem) = data
            .gems
            .iter()
            .find(|gem| gem.granted_effect_id == skill_id)
        {
            return Some(gem);
        }
        if data.skill_by_id(skill_id).is_some() {
            return None;
        }
    }
    data.gem_by_name(pick.name.trim())
}

/// The gem color (see [`GemOption::color`]) of the gem definition of `gem`, resolved like
/// [`picked_gem`]. `None` when no gem definition matches, for example for an item skill.
#[must_use]
pub fn gem_spec_color(data: &GameDataBundle, gem: &GemSpec) -> Option<&'static str> {
    let pick = GemPick {
        name: &gem.name_spec,
        gem_id: gem.gem_id.as_deref(),
        skill_id: gem.skill_id.as_deref(),
    };
    picked_gem(data, &pick).map(gem_color)
}

impl GemOption {
    /// The option of a gem. `None` for a gem that no gem list offers.
    fn new(data: &GameDataBundle, def: &GemDef) -> Option<Self> {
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
        (def.listing != GemListing::Hidden).then(|| Self {
            name: def.name.clone(),
            gem_id: def.id.clone(),
            skill_id: def.granted_effect_id.clone(),
            is_support: def.is_support,
            color: gem_color(def).to_owned(),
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
        })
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
            let gem_def = gem
                .gem_id
                .as_deref()
                .and_then(|id| data.gem_by_id(id))
                .or_else(|| data.gem_by_name(&gem.name_spec))?;
            data.skill_for_gem(gem_def)
        })
}

/// The number of parts of the skill that a gem grants. Zero when the skill has no parts or the
/// skill is not in the game data.
#[must_use]
pub fn gem_part_count(data: &GameDataBundle, gem: &GemSpec) -> u32 {
    gem_skill(data, gem).map_or(0, SkillDef::part_count)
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

/// Skill types of active skills that keep a buff, aura, or reservation up while enabled: auras,
/// heralds, banners, stances, guards, reserving skills, and `PoE` 2 persistent (Spirit) skills.
const PERSISTENT_BUFF_SKILL_TYPES: [&str; 7] = [
    "Aura",
    "Banner",
    "Guard",
    "HasReservation",
    "Herald",
    "Persistent",
    "Stance",
];

/// Whether a skill grants a persistent buff. An active skill qualifies by its own types. A
/// support qualifies when it makes the supported skill reserve, as `Blasphemy` does, except for
/// mine supports.
fn skill_is_persistent_buff(skill: &SkillDef) -> bool {
    let has = |types: &[String], name: &str| types.iter().any(|kind| kind == name);
    if skill.is_support {
        return has(&skill.add_skill_types, "HasReservation")
            && !has(&skill.add_skill_types, "RemoteMined");
    }
    PERSISTENT_BUFF_SKILL_TYPES
        .iter()
        .any(|kind| has(&skill.skill_types, kind))
}

/// Whether `gem` grants a persistent buff skill (see [`PERSISTENT_BUFF_SKILL_TYPES`]) of either
/// game. Checks the skill of `skill_id` and every skill that the gem definition grants, for
/// example the base aura of a Vaal aura. `false` when the gem is not in `data`.
#[must_use]
pub fn gem_is_persistent_buff(data: &GameDataBundle, gem: &GemSpec) -> bool {
    let gem_def = gem
        .gem_id
        .as_deref()
        .and_then(|id| data.gem_by_id(id))
        .or_else(|| data.gem_by_name(&gem.name_spec));
    let by_skill_id = gem.skill_id.as_deref().and_then(|id| data.skill_by_id(id));
    let granted = gem_def.into_iter().flat_map(|def| {
        std::iter::once(&def.granted_effect_id)
            .chain(def.secondary_granted_effect_id.as_ref())
            .chain(&def.additional_granted_effect_ids)
            .filter_map(|id| data.skill_by_id(id))
    });
    by_skill_id
        .into_iter()
        .chain(granted)
        .any(skill_is_persistent_buff)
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

impl AppState {
    /// Lists the gems of a game that its gem lists offer, sorted by name, then active before
    /// support, then gems that still drop, then skill id. Gems with the same name and kind appear
    /// once. The list is empty when no data of the game is loaded.
    #[must_use]
    pub fn list_gems(&self, game: Game) -> Vec<GemOption> {
        let Some(bundle) = self.bundle(game) else {
            return Vec::new();
        };
        let gems = bundle.data.gems.iter();
        let mut options: Vec<GemOption> = gems
            .filter_map(|def| GemOption::new(&bundle.data, def))
            .collect();
        options.sort_by(|a, b| {
            let key = |gem: &GemOption| (gem.is_support, gem.listing == GemListing::Legacy);
            (&a.name, key(a), &a.skill_id).cmp(&(&b.name, key(b), &b.skill_id))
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
            state.choice_gem_mut(group_index, gem_index)?.skill_part = Some(skill_part);
            Ok(())
        })
    }

    /// The `(gem id, skill id)` of a gem. The gem id wins, then the skill id, then the name,
    /// because two gems can share one name, such as an active and a support gem.
    pub(super) fn resolve_gem(&self, game: Game, pick: &GemPick<'_>) -> Option<(String, String)> {
        let data = &self.bundle(game)?.data;
        let def = picked_gem(data, pick)?;
        Some((def.id.clone(), def.granted_effect_id.clone()))
    }
}
