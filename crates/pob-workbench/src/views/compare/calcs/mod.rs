//! The Calcs view of the Compare tab (`CompareTab:DrawCalcs`): the sections of the active build
//! with the first value of each row for both builds, the skill header of each build, the buff and
//! curse lines, and the edit of a Calcs choice of the compared build.

mod mods;
mod rows;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use pob_build::SkillChoicesUpdate;
use pob_core::Game;

use crate::edit::sets::compare::ComparedEdit;

pub use mods::{CommonMod, ModGroups, common_value, entry_value, group_mods, mod_type_label};
pub use rows::{
    CompareCalcRow, CompareCalcSection, CompareCalcSubSection, compare_calc_sections, next_pinned,
};

/// A buff or curse line under the skill headers (`DrawCalcsSkillHeader`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectLine {
    /// Label before the list.
    pub label: &'static str,
    /// Text output of the list.
    pub output: &'static str,
    /// Breakdown cell that a hover of the line shows, if any.
    pub breakdown: Option<&'static str>,
}

/// The lines of upstream, in order.
pub const EFFECT_LINES: [EffectLine; 3] = [
    EffectLine {
        label: "Aura/Buff Skills",
        output: "BuffList",
        breakdown: Some("SkillBuffs"),
    },
    EffectLine {
        label: "Combat Buffs",
        output: "CombatList",
        breakdown: None,
    },
    EffectLine {
        label: "Curses/Debuffs",
        output: "CurseList",
        breakdown: Some("SkillDebuffs"),
    },
];

/// The lines that either build has.
#[must_use]
pub fn shown_effect_lines(
    primary: &BTreeMap<String, String>,
    compared: &BTreeMap<String, String>,
) -> Vec<EffectLine> {
    let has = |strings: &BTreeMap<String, String>, output: &str| {
        strings.get(output).is_some_and(|text| !text.is_empty())
    };
    EFFECT_LINES
        .into_iter()
        .filter(|line| has(primary, line.output) || has(compared, line.output))
        .collect()
}

/// The labels of the rows of the skill header that differ from the Calcs tab
/// (`DrawCalcsSkillHeader`). `PoE` 2 has no mines row there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillHeaderLabels {
    /// Label of the stages row.
    pub stages: &'static str,
    /// Label of the mines row. `None` leaves the row out.
    pub mines: Option<&'static str>,
}

impl SkillHeaderLabels {
    /// The labels of `game`.
    #[must_use]
    pub const fn of(game: Game) -> Self {
        Self {
            stages: "Stages",
            mines: match game {
                Game::Poe1 => Some("Mines"),
                Game::Poe2 => None,
            },
        }
    }
}

/// The edit of the compared build for a change of the Calcs choices of the skill of its group
/// `group_index`. `active_skill` also selects the active skill of the group.
#[must_use]
pub const fn compared_calcs_edit(
    group_index: usize,
    active_skill: Option<u32>,
    choices: SkillChoicesUpdate,
) -> ComparedEdit {
    ComparedEdit::CalcsSkill {
        group_index,
        active_skill,
        choices,
    }
}
