//! Skill group and gem view types for the desktop UI.

pub mod clipboard;
#[cfg(test)]
mod clipboard_tests;
pub mod count_input;
pub mod display;
pub mod gem_search;
pub mod monsters;
pub mod options;

use pob_build::{
    GemCorruption, GroupSockets, GroupSource, GroupSpiritReservation, GroupWeaponSets, ItemSockets,
    OptimizeSockets, gem_error, gem_is_support, gem_skill, gem_spec_base_id, gem_spec_color,
    gem_spec_uncut_support_level, group_active_skill_options, group_display_label, group_sockets,
    group_source, is_granted_gem, optimize_sockets_states, vaal_gem_skills,
};
use pob_core::Game;
use pob_core::build_xml::{BuildDocument, SkillCount, SkillGroup};
use pob_data_gen::game_data::{GameDataBundle, SkillDef};
use pob_data_gen::tree::PassiveTreeData;

use super::active_by_id;

/// A skill of a Vaal gem, which the user can disable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaalSkillView {
    /// Display name.
    pub name: String,
    /// Whether the skill is enabled.
    pub enabled: bool,
}

/// Which numbers of a gem the user can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GemFields {
    /// The game has more than one level of the gem.
    pub level: bool,
    /// The quality changes the gem.
    pub quality: bool,
}

impl GemFields {
    /// Both numbers can change.
    pub const ALL: Self = Self {
        level: true,
        quality: true,
    };

    /// The fields of a gem of `game` with the skill `skill`. A `PoE` 2 support has one level and no
    /// quality.
    fn of(game: Game, skill: Option<&SkillDef>) -> Self {
        skill
            .filter(|skill| game == Game::Poe2 && skill.is_support)
            .map_or(Self::ALL, |skill| Self {
                level: skill.levels.len() > 1,
                quality: !skill.quality_stats.is_empty() || !skill.alt_quality_stats.is_empty(),
            })
    }
}

/// A gem in a skill group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GemView {
    /// Display name.
    pub name_spec: String,
    /// Gem level.
    pub level: Option<u32>,
    /// Gem quality.
    pub quality: Option<u32>,
    /// The numbers that the user can change. Both when the game data does not contain the skill.
    pub fields: GemFields,
    /// Whether the gem is enabled.
    pub enabled: bool,
    /// Gem count. `PoE` 2 counts can have a fraction.
    pub count: SkillCount,
    /// Whether the gem is a support gem.
    pub is_support: bool,
    /// Granted effect id of the resolved skill (for example `"FireballPlayer"`). `None` when the
    /// game data is not loaded or does not contain the skill.
    pub skill_id: Option<String>,
    /// Base item ID of the gem, as `GemOption::base_id`. `None` in the same cases as `color`.
    pub base_id: Option<String>,
    /// Gem color from the game data: `str`, `dex`, `int`, or `none`, as `GemOption::color`.
    /// `None` when the game data is not loaded or no gem matches, for example an item skill.
    pub color: Option<String>,
    /// Level of the Uncut Support Gem that makes the gem, as `GemOption::uncut_support_level`.
    pub uncut_support_level: Option<u32>,
    /// The skills of a Vaal gem. Empty for other gems.
    pub vaal_skills: Vec<VaalSkillView>,
    /// Corruption of the gem (`PoE` 2). `None` for a `PoE` 1 gem and for a granted gem.
    pub corruption: Option<GemCorruption>,
    /// Whether an item or a passive grants the gem, so the user cannot change it.
    pub is_granted: bool,
    /// Why the game data cannot use the gem (`errMsg`). `None` for a gem without an error or
    /// when the game data is not loaded.
    pub err_msg: Option<String>,
}

/// A skill group of the active skill set.
#[derive(Debug, Clone, PartialEq)]
pub struct SkillGroupView {
    /// Whether the group is enabled.
    pub enabled: bool,
    /// Whether the group counts toward Full DPS.
    pub include_in_full_dps: bool,
    /// Item slot name.
    pub slot: Option<String>,
    /// User label.
    pub label: Option<String>,
    /// The label that lists show (upstream `displayLabel`): the user label, or the name of each
    /// enabled active gem, or `<No active skills>`.
    pub display_label: String,
    /// Imbued support gem name (`PoE` 1).
    pub imbued_support: Option<String>,
    /// Source of a generated group, for example `Item:10:Name`. Item groups cannot have an imbued
    /// support.
    pub source: Option<String>,
    /// The item or the passive that grants the group. `None` for a group of the user.
    pub granted_by: Option<GroupSource>,
    /// Socket-group skill count override (`groupCount`).
    pub group_count: Option<SkillCount>,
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
    /// The Optimize Sockets button of the group (`PoE` 1).
    pub optimize_sockets: OptimizeSockets,
    /// The sockets of the item in the slot of the group (`Item sockets:`, `PoE` 1). `None` when
    /// no item is in the slot.
    pub item_sockets: Option<ItemSockets>,
    /// Whether each gem is in a socket of its color (`matchesSocket`, `PoE` 1), in gem order.
    pub socket_matches: Vec<bool>,
}

fn gem_view(
    game: Game,
    (group, index): (&SkillGroup, usize),
    data: Option<&GameDataBundle>,
) -> GemView {
    let gem = &group.gems[index];
    let is_support = gem_is_support(data, gem);
    let is_granted = is_granted_gem(game, group, index);
    let skill = data.and_then(|data| gem_skill(data, gem));
    GemView {
        name_spec: gem.name_spec.clone(),
        level: gem.level,
        quality: gem.quality,
        fields: GemFields::of(game, skill),
        enabled: gem.enabled,
        count: gem.count,
        is_support,
        vaal_skills: data
            .map_or_else(Vec::new, |data| vaal_gem_skills(data, gem))
            .into_iter()
            .map(|(name, enabled)| VaalSkillView { name, enabled })
            .collect(),
        corruption: (game == Game::Poe2 && !is_granted).then(|| GemCorruption::of(gem)),
        is_granted,
        skill_id: skill.map(|skill| skill.id.clone()),
        base_id: data
            .and_then(|data| gem_spec_base_id(data, gem))
            .map(str::to_owned),
        color: data
            .and_then(|data| gem_spec_color(data, gem))
            .map(str::to_owned),
        uncut_support_level: data.and_then(|data| gem_spec_uncut_support_level(data, gem)),
        err_msg: data.and_then(|data| gem_error(data, gem)),
    }
}

fn skill_group_view(
    doc: &BuildDocument,
    group: &SkillGroup,
    (data, tree): (Option<&GameDataBundle>, Option<&PassiveTreeData>),
    spirit: Option<&GroupSpiritReservation>,
    weapon_sets: Option<GroupWeaponSets>,
    (optimize_sockets, sockets): (OptimizeSockets, GroupSockets),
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
    SkillGroupView {
        enabled: group.enabled,
        include_in_full_dps: group.include_in_full_dps,
        slot: group.slot.clone(),
        label: group.label.clone(),
        display_label: group_display_label(game, data, group),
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
        optimize_sockets,
        item_sockets: sockets.item_sockets,
        socket_matches: sockets.matches,
    }
}

/// Builds the skill group views of the active skill set, aligned with `PoE` 2 Spirit reservations.
pub(super) fn skills_view(
    doc: &BuildDocument,
    data: (Option<&pob_build::GameData>, Option<&PassiveTreeData>),
    spirit: Option<&[GroupSpiritReservation]>,
    weapon_sets: Option<&[GroupWeaponSets]>,
) -> Vec<SkillGroupView> {
    let optimize_sockets = optimize_sockets_states(doc, data.0);
    let sockets = group_sockets(doc, data.0);
    let bundle_data = (data.0.map(|gd| &gd.data), data.1);
    active_by_id(&doc.skill_sets, doc.active_skill_set, |set| set.id).map_or_default(|set| {
        set.groups
            .iter()
            .zip(optimize_sockets.into_iter().zip(sockets))
            .enumerate()
            .map(|(index, (group, socket_state))| {
                let row = spirit.and_then(|rows| rows.iter().find(|r| r.group_index == index));
                let sets = weapon_sets.and_then(|rows| rows.get(index).copied());
                skill_group_view(doc, group, bundle_data, row, sets, socket_state)
            })
            .collect()
    })
}

/// A level 20 gem of `color` without quality, for tests.
#[cfg(test)]
pub(crate) fn test_gem(name: &str, color: &str, is_support: bool) -> GemView {
    GemView {
        name_spec: name.to_owned(),
        level: Some(20),
        quality: Some(0),
        fields: GemFields::ALL,
        enabled: true,
        count: SkillCount::ONE,
        is_support,
        skill_id: None,
        base_id: None,
        color: Some(color.to_owned()),
        uncut_support_level: None,
        vaal_skills: Vec::new(),
        corruption: None,
        is_granted: false,
        err_msg: None,
    }
}

#[cfg(test)]
pub(crate) fn test_skill_group(
    slot: Option<&str>,
    label: Option<&str>,
    gems: Vec<GemView>,
) -> SkillGroupView {
    SkillGroupView {
        enabled: true,
        include_in_full_dps: false,
        slot: slot.map(str::to_owned),
        label: label.map(str::to_owned),
        display_label: label.unwrap_or("").to_owned(),
        imbued_support: None,
        source: None,
        granted_by: None,
        group_count: None,
        main_active_skill: 1,
        main_active_skill_calcs: 1,
        active_skills: vec!["Arc".to_owned()],
        active_skill_gems: vec![0],
        active_skill_part_counts: vec![1],
        gems,
        spirit_reserved_flat: None,
        spirit_reserved_percent: None,
        spirit_reservation_active: None,
        weapon_sets: None,
        optimize_sockets: OptimizeSockets::Hidden,
        item_sockets: None,
        socket_matches: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
