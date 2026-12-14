//! Skill group and gem view types for the desktop UI.

use pob_app::{
    GemCorruption, GroupSource, GroupSpiritReservation, GroupWeaponSets, OptimiseSockets,
    gem_is_persistent_buff, gem_is_support, gem_part_count, gem_skill, gem_spec_color,
    group_active_skill_options, group_source, is_granted_gem, optimise_sockets_states,
    vaal_gem_skills,
};
use pob_core::Game;
use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use serde::Serialize;

use super::active_by_id;

/// A skill of a Vaal gem, which the user can disable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VaalSkillView {
    /// Display name.
    pub name: String,
    /// Whether the skill is enabled.
    pub enabled: bool,
}

/// A gem in a skill group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GemView {
    /// Display name.
    pub name_spec: String,
    /// Gem level.
    pub level: Option<u32>,
    /// Gem quality.
    pub quality: Option<u32>,
    /// Whether the gem is enabled.
    pub enabled: bool,
    /// Gem count.
    pub count: u32,
    /// Selected 1-based skill part of a multi-part skill. `None` selects the first part.
    pub skill_part: Option<u32>,
    /// Number of parts of the skill that the gem grants. Zero when the skill has no parts or the
    /// game data is not loaded.
    pub part_count: u32,
    /// Active mine count (`skillMineCount`).
    pub skill_mine_count: Option<u32>,
    /// Active stage count for multi-stage skills (`skillStageCount`).
    pub skill_stage_count: Option<u32>,
    /// Whether the gem is a support gem.
    pub is_support: bool,
    /// Granted effect id of the resolved skill (for example `"FireballPlayer"`). `None` when the
    /// game data is not loaded or does not contain the skill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_id: Option<String>,
    /// Gem color from the game data: `str`, `dex`, `int`, or `none`, as `GemOption::color`.
    /// `None` when the game data is not loaded or no gem matches, for example an item skill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// The skills of a Vaal gem. Empty for other gems.
    pub vaal_skills: Vec<VaalSkillView>,
    /// Corruption of the gem (`PoE` 2). `None` for a `PoE` 1 gem and for a granted gem.
    pub corruption: Option<GemCorruption>,
    /// Whether an item or a passive grants the gem, so the user cannot change it.
    pub is_granted: bool,
}

/// A skill group of the active skill set.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SkillGroupView {
    /// Whether the group is enabled.
    pub enabled: bool,
    /// Whether the group counts toward Full DPS.
    pub include_in_full_dps: bool,
    /// Item slot name.
    pub slot: Option<String>,
    /// User label.
    pub label: Option<String>,
    /// Upstream `socketGroup.displayLabel`: user label when non-blank, else comma-separated
    /// enabled non-support gems, else `<No active skills>`.
    pub display_label: String,
    /// Imbued support gem name (`PoE` 1).
    pub imbued_support: Option<String>,
    /// Source of a generated group, for example `Item:10:Name`. Item groups cannot have an imbued
    /// support.
    pub source: Option<String>,
    /// The item or the passive that grants the group. `None` for a group of the user.
    pub granted_by: Option<GroupSource>,
    /// Socket-group skill count override (`groupCount`).
    pub group_count: Option<u32>,
    /// 1-based index of the main active skill in the group.
    pub main_active_skill: u32,
    /// The same for the Calcs tab.
    pub main_active_skill_calcs: u32,
    /// Ordered display names of enabled active skills in `main_active_skill` index order.
    pub active_skills: Vec<String>,
    /// Index in `gems` of the gem that grants each entry of `active_skills`.
    pub active_skill_gems: Vec<usize>,
    /// Number of parts of each entry of `active_skills`.
    pub active_skill_part_counts: Vec<u32>,
    /// Gems in file order.
    pub gems: Vec<GemView>,
    /// Flat Spirit reserved by this group (`PoE` 2 only; `None` for `PoE` 1 or unevaluated builds).
    pub spirit_reserved_flat: Option<f64>,
    /// Percentage of maximum Spirit reserved by this group (`PoE` 2 only; `None` for `PoE` 1 or
    /// unevaluated builds).
    pub spirit_reserved_percent: Option<f64>,
    /// Whether this group actively reserves Spirit in the calculation (`PoE` 2 only; `None` for
    /// `PoE` 1 or unevaluated builds).
    pub spirit_reservation_active: Option<bool>,
    /// Weapon sets of the group (`PoE` 2 only; `None` for `PoE` 1 or when the game data is not
    /// loaded).
    pub weapon_sets: Option<GroupWeaponSets>,
    /// Whether an enabled gem of the group grants an aura, herald, banner, stance, guard,
    /// reserving, or Spirit buff skill, from the game data. It does not depend on
    /// [`Self::enabled`], so a disabled buff group stays listed as a buff. `false` when the game
    /// data is not loaded.
    pub is_persistent_buff: bool,
    /// The Optimise Sockets button of the group (`PoE` 1).
    pub optimise_sockets: OptimiseSockets,
}

fn gem_view(
    game: Game,
    (group, index): (&SkillGroup, usize),
    data: Option<&GameDataBundle>,
) -> GemView {
    let gem = &group.gems[index];
    let is_support = gem_is_support(data, gem);
    let is_granted = is_granted_gem(game, group, index);
    GemView {
        name_spec: gem.name_spec.clone(),
        level: gem.level,
        quality: gem.quality,
        enabled: gem.enabled,
        count: gem.count,
        skill_part: gem.skill_part,
        part_count: data.map_or(0, |data| gem_part_count(data, gem)),
        skill_mine_count: gem.skill_mine_count,
        skill_stage_count: gem.skill_stage_count,
        is_support,
        vaal_skills: data
            .map_or_else(Vec::new, |data| vaal_gem_skills(data, gem))
            .into_iter()
            .map(|(name, enabled)| VaalSkillView { name, enabled })
            .collect(),
        corruption: (game == Game::Poe2 && !is_granted).then(|| GemCorruption::of(gem)),
        is_granted,
        skill_id: data
            .and_then(|data| gem_skill(data, gem))
            .map(|skill| skill.id.clone()),
        color: data
            .and_then(|data| gem_spec_color(data, gem))
            .map(str::to_owned),
    }
}

fn skill_group_view(
    doc: &BuildDocument,
    group: &SkillGroup,
    (data, tree): (Option<&GameDataBundle>, Option<&PassiveTreeData>),
    spirit: Option<&GroupSpiritReservation>,
    weapon_sets: Option<GroupWeaponSets>,
    optimise_sockets: OptimiseSockets,
) -> SkillGroupView {
    let game = doc.game;
    let (spirit_reserved_flat, spirit_reserved_percent, spirit_reservation_active) =
        if game == Game::Poe2 {
            spirit.map_or((None, None, None), |entry| {
                (
                    entry.flat.is_finite().then_some(entry.flat),
                    entry.percent.is_finite().then_some(entry.percent),
                    Some(entry.active),
                )
            })
        } else {
            (None, None, None)
        };
    let options = group_active_skill_options(game, data, group);
    let display_label = socket_group_display_label(game, data, group);
    SkillGroupView {
        enabled: group.enabled,
        include_in_full_dps: group.include_in_full_dps,
        slot: group.slot.clone(),
        label: group.label.clone(),
        display_label,
        imbued_support: group.imbued_support.clone(),
        source: group.source.clone(),
        granted_by: group_source(tree, group),
        group_count: group.group_count,
        main_active_skill: group.main_active_skill,
        main_active_skill_calcs: group.main_active_skill_calcs,
        active_skills: options.iter().map(|opt| opt.name.clone()).collect(),
        active_skill_gems: options.iter().map(|opt| opt.gem_index).collect(),
        active_skill_part_counts: options.iter().map(|opt| opt.part_count).collect(),
        gems: (0..group.gems.len())
            .map(|index| gem_view(game, (group, index), data))
            .collect(),
        spirit_reserved_flat,
        spirit_reserved_percent,
        spirit_reservation_active,
        weapon_sets,
        is_persistent_buff: data.is_some_and(|data| {
            group
                .gems
                .iter()
                .any(|gem| gem.enabled && gem_is_persistent_buff(data, gem))
        }),
        optimise_sockets,
    }
}

/// Builds the skill group views of the active skill set, aligned with `PoE` 2 Spirit reservations.
pub(super) fn skills_view(
    doc: &BuildDocument,
    data: (Option<&GameDataBundle>, Option<&PassiveTreeData>),
    spirit: Option<&[GroupSpiritReservation]>,
    weapon_sets: Option<&[GroupWeaponSets]>,
) -> Vec<SkillGroupView> {
    let optimise_sockets = optimise_sockets_states(doc, data.0);
    active_by_id(&doc.skill_sets, doc.active_skill_set, |set| set.id).map_or_default(|set| {
        set.groups
            .iter()
            .zip(optimise_sockets)
            .enumerate()
            .map(|(index, (group, optimise))| {
                let row = spirit.and_then(|rows| rows.iter().find(|r| r.group_index == index));
                let sets = weapon_sets.and_then(|rows| rows.get(index).copied());
                skill_group_view(doc, group, data, row, sets, optimise)
            })
            .collect()
    })
}

/// Upstream `socketGroup.displayLabel` (`CalcSetup.lua:1990-2002`, `PoE` 2 `:2522-2539`).
fn socket_group_display_label(
    game: Game,
    data: Option<&GameDataBundle>,
    group: &SkillGroup,
) -> String {
    if let Some(label) = group.label.as_deref()
        && label.chars().any(|ch| !ch.is_whitespace())
    {
        return label.to_owned();
    }
    let names: Vec<String> = group
        .gems
        .iter()
        .filter(|gem| gem.enabled && !gem_is_support(data, gem))
        .filter_map(|gem| {
            let resolved = data.and_then(|d| gem_skill(d, gem));
            if let Some(skill) = resolved {
                if game == Game::Poe2
                    && (skill.name.starts_with("Companion:") || skill.name.starts_with("Spectre:"))
                {
                    return Some(gem.name_spec.clone());
                }
                if !skill.name.is_empty() {
                    return Some(skill.display_name());
                }
            }
            (!gem.name_spec.is_empty()).then(|| gem.name_spec.clone())
        })
        .collect();
    if names.is_empty() {
        "<No active skills>".to_owned()
    } else {
        names.join(", ")
    }
}
