//! The skill group and the options that the Calcs tab calculates.

use pob_build::CalcsSkillTarget;
use pob_core::{CalcMode, Game};

use crate::views::BuildView;
use crate::views::skill_views::{GemView, SkillGroupView};

/// What the Calcs tab calculates besides the skill.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CalcsOptions {
    /// Effects that the calculation includes.
    pub mode: CalcMode,
    /// Whether the tab shows the minion of the skill in place of the player.
    pub show_minion: bool,
}

impl CalcsOptions {
    /// The options that the build saved.
    #[must_use]
    pub const fn saved(build: &BuildView) -> Self {
        let calcs = &build.view_state.calcs;
        Self {
            mode: calcs.buff_mode,
            show_minion: calcs.show_minion,
        }
    }

    /// The target of the calculation of the group with the 0-based `group_index`.
    #[must_use]
    pub const fn target(self, group_index: Option<usize>) -> CalcsSkillTarget {
        CalcsSkillTarget {
            group_index,
            show_minion: self.show_minion,
            mode: self.mode,
        }
    }
}

/// The modes of the `Calculation Mode` drop-down, in order, with their labels.
pub const CALC_MODES: [(CalcMode, &str); 4] = [
    (CalcMode::Unbuffed, "Unbuffed"),
    (CalcMode::Buffed, "Buffed"),
    (CalcMode::Combat, "In Combat"),
    (CalcMode::Effective, "Effective DPS"),
];

/// Help of the `Calculation Mode` drop-down (`CalcsTab.lua`).
pub const CALC_MODE_HELP: &str = "This controls the calculation of the stats shown in this tab.
The stats in the sidebar are always shown in Effective DPS mode, regardless of this setting.

Unbuffed: No auras, buffs, or other support skills or effects will apply. This is equivalent to standing in town.
Buffed: Aura and buff skills apply. This is equivalent to standing in your hideout with auras and buffs turned on.
In Combat: Charges and combat buffs such as Onslaught will also apply. This will show your character sheet stats in combat.
Effective DPS: Curses and enemy properties (such as resistances and status conditions) will also apply. This estimates your true DPS.";

/// A row of the effects that apply in the calculation mode (`CalcsTab.lua:141-143`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectRow {
    /// Row label.
    pub label: &'static str,
    /// Text output of the player. The minion output has the prefix `Minion.`.
    pub output: &'static str,
    /// Id of the breakdown of the list, if it has one. The minion id has the prefix `Minion.`.
    pub breakdown: Option<&'static str>,
    /// Modes that show the row.
    pub modes: &'static [CalcMode],
}

/// The effect rows of `View Skill Details`, in order.
pub const EFFECT_ROWS: [EffectRow; 3] = [
    EffectRow {
        label: "Aura and Buff Skills",
        output: "BuffList",
        breakdown: Some("SkillBuffs"),
        modes: &[CalcMode::Buffed, CalcMode::Combat, CalcMode::Effective],
    },
    EffectRow {
        label: "Combat Buffs",
        output: "CombatList",
        breakdown: None,
        modes: &[CalcMode::Combat, CalcMode::Effective],
    },
    EffectRow {
        label: "Curses and Debuffs",
        output: "CurseList",
        breakdown: Some("SkillDebuffs"),
        modes: &[CalcMode::Effective],
    },
];

/// Prefix of the outputs and breakdown ids of the minion.
pub const MINION_PREFIX: &str = "Minion.";

/// Clamps a 1-based group number into a 0-based index of the skill groups. `None` without groups.
#[must_use]
pub fn clamped_group_index(build: &BuildView, one_based: u32) -> Option<usize> {
    clamped_index(one_based, build.skills.len())
}

/// Clamps a 1-based number into a 0-based index of `count` entries. `None` when `count` is 0.
#[must_use]
pub fn clamped_index(one_based: u32, count: usize) -> Option<usize> {
    let number = usize::try_from(one_based).unwrap_or(1);
    (count > 0).then(|| number.clamp(1, count) - 1)
}

/// The skill group that the user picked in the tab, with what made it that group, so that an edit
/// that removes or changes the group drops the pick (`isSelectionValid`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalcsSelection {
    group_index: usize,
    fingerprint: GroupFingerprint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GroupFingerprint {
    game: Game,
    active_skill_set: u32,
    group_count: usize,
    label: Option<String>,
    slot: Option<String>,
    source: Option<String>,
    active_skills: Vec<String>,
    gems: Vec<String>,
}

impl GroupFingerprint {
    fn of(build: &BuildView, group: &SkillGroupView) -> Self {
        Self {
            game: build.game,
            active_skill_set: build.sets.active_skill_set,
            group_count: build.skills.len(),
            label: group.label.clone(),
            slot: group.slot.clone(),
            source: group.source.clone(),
            active_skills: group
                .active_skills
                .iter()
                .map(|name| normalized_skill_name(name).to_owned())
                .collect(),
            gems: group.gems.iter().map(gem_signature).collect(),
        }
    }
}

/// A minion choice renames `Companion:` and `Spectre:` skills; the group stays the same.
fn normalized_skill_name(name: &str) -> &str {
    ["Companion:", "Spectre:"]
        .into_iter()
        .find(|prefix| name.starts_with(prefix))
        .unwrap_or(name)
}

fn gem_signature(gem: &GemView) -> String {
    let level = gem.level.map_or_default(|level| level.to_string());
    let quality = gem.quality.map_or_default(|quality| quality.to_string());
    format!(
        "{}\0{level}\0{quality}\0{}",
        normalized_skill_name(&gem.name_spec),
        gem.enabled
    )
}

impl CalcsSelection {
    /// The pick of the group with the 0-based `group_index`. `None` without that group.
    #[must_use]
    pub fn new(build: &BuildView, group_index: usize) -> Option<Self> {
        let group = build.skills.get(group_index)?;
        Some(Self {
            group_index,
            fingerprint: GroupFingerprint::of(build, group),
        })
    }

    /// 0-based index of the picked group.
    #[must_use]
    pub const fn group_index(&self) -> usize {
        self.group_index
    }

    /// Whether `build` still has the picked group at its index.
    #[must_use]
    pub fn is_valid(&self, build: &BuildView) -> bool {
        build
            .skills
            .get(self.group_index)
            .is_some_and(|group| GroupFingerprint::of(build, group) == self.fingerprint)
    }
}

/// Label of the Socket Group row (`CalcsTab:45-46,521`). `PoE` 2 names the weapon sets of the
/// group (`SkillsTab:GetSocketGroupWeaponSetLabel`).
#[must_use]
pub fn socket_group_row_label(
    game: Game,
    group: Option<&SkillGroupView>,
    weapon_set_count: u32,
) -> String {
    match game {
        Game::Poe1 => "Socket Group".to_owned(),
        Game::Poe2 => format!(
            "Socket Group: {}",
            weapon_set_suffix(group, weapon_set_count)
        ),
    }
}

fn weapon_set_suffix(group: Option<&SkillGroupView>, weapon_set_count: u32) -> String {
    let all = if weapon_set_count == 3 { "All" } else { "Both" };
    let Some(sets) = group.and_then(|group| group.weapon_sets.as_ref()) else {
        return all.to_owned();
    };
    let flags = [sets.sets.set1, sets.sets.set2, sets.sets.set3];
    let count = usize::try_from(weapon_set_count).unwrap_or(3).min(3);
    if flags[..count].iter().all(|&enabled| enabled) {
        return all.to_owned();
    }
    for limit in [count, 3] {
        let enabled: Vec<String> = (1..=limit)
            .filter(|&number| flags[number - 1])
            .map(|number| number.to_string())
            .collect();
        match enabled.len() {
            0 => {}
            1 => return format!("Set {}", enabled[0]),
            _ => return format!("Sets {}", enabled.join(", ")),
        }
    }
    all.to_owned()
}

#[cfg(test)]
#[path = "selection_tests.rs"]
mod tests;
