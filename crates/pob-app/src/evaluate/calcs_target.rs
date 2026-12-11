//! The skill that the Calcs tab calculates.

use std::borrow::Cow;

use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_core::{CalcMode, Game};
use serde::{Deserialize, Serialize};

use crate::{AppError, GameBundle, group_active_skill_options};

/// Skill that the Calcs view calculates in place of the build's main skill. `None` fields keep
/// the values of the build.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalcsSkillTarget {
    /// Zero-based skill group index in the active skill set.
    pub group_index: Option<usize>,
    /// 1-based index of the active skill in the group, as in `main_active_skill`.
    pub active_skill: Option<u32>,
    /// 1-based part of the active skill.
    pub skill_part: Option<u32>,
    /// Shows the minion of the skill in place of the player.
    #[serde(default)]
    pub show_minion: bool,
    /// Effects that the calculation includes.
    #[serde(default)]
    pub mode: CalcMode,
}

impl CalcsSkillTarget {
    /// Whether the target is the main skill of the build.
    const fn is_main_skill(&self) -> bool {
        self.group_index.is_none() && self.active_skill.is_none() && self.skill_part.is_none()
    }
}

fn invalid(message: String) -> AppError {
    AppError::InvalidInput(message)
}

fn clamped_index(raw: u32, len: usize) -> usize {
    usize::try_from(raw).unwrap_or(1).clamp(1, len) - 1
}

/// Applies the active skill and skill part of `target` to the group that it inspects.
fn apply_group_target(
    game: Game,
    bundle: &GameBundle,
    group: &mut SkillGroup,
    target: &CalcsSkillTarget,
) -> Result<(), AppError> {
    let options = group_active_skill_options(game, Some(&bundle.data), group);
    let selected = if let Some(active) = target.active_skill {
        let count = options.len();
        let index = usize::try_from(active)
            .ok()
            .and_then(|v| v.checked_sub(1))
            .filter(|&i| i < count)
            .ok_or_else(|| invalid(format!("active skill {active} is not in 1..={count}")))?;
        group.main_active_skill = active;
        Some(index)
    } else {
        (!options.is_empty()).then(|| clamped_index(group.main_active_skill, options.len()))
    };
    let Some(part) = target.skill_part else {
        return Ok(());
    };
    let option = selected
        .and_then(|i| options.get(i))
        .ok_or_else(|| invalid("the skill group has no active skill".to_owned()))?;
    let gem_idx = option.gem_index;
    let gem = group
        .gems
        .get_mut(gem_idx)
        .ok_or_else(|| invalid(format!("gem {gem_idx} is not in the skill group")))?;
    let max_part = option.part_count.max(1);
    if part == 0 || part > max_part {
        return Err(invalid(format!(
            "skill part {part} is not in 1..={max_part}"
        )));
    }
    gem.skill_part = Some(part);
    Ok(())
}

/// Returns `doc` with the main skill of `target`. A default target borrows `doc` unchanged.
pub(super) fn targeted_doc<'a>(
    doc: &'a BuildDocument,
    bundle: &GameBundle,
    target: &CalcsSkillTarget,
) -> Result<Cow<'a, BuildDocument>, AppError> {
    if target.is_main_skill() {
        return Ok(Cow::Borrowed(doc));
    }
    let mut copy = doc.clone();
    let set_index = copy
        .skill_sets
        .iter()
        .position(|set| set.id == copy.active_skill_set)
        .unwrap_or(0);
    let groups = copy
        .skill_sets
        .get_mut(set_index)
        .map_or(&mut [][..], |set| set.groups.as_mut_slice());
    let group_count = groups.len();
    let group_index = target.group_index.unwrap_or_else(|| {
        if copy.game == Game::Poe1 && group_count > 0 {
            clamped_index(copy.meta.main_socket_group, group_count)
        } else {
            usize::try_from(copy.meta.main_socket_group)
                .ok()
                .and_then(|pos| pos.checked_sub(1))
                .unwrap_or(usize::MAX)
        }
    });
    let group = groups.get_mut(group_index).ok_or_else(|| {
        invalid(format!(
            "skill group {group_index} is not in 0..{group_count}"
        ))
    })?;
    apply_group_target(copy.game, bundle, group, target)?;
    copy.meta.main_socket_group = u32::try_from(group_index + 1)
        .map_err(|_| invalid(format!("skill group {group_index} is too large")))?;
    if copy.game == Game::Poe2 {
        pob_poe2::calc::apply_adopted_group_target(&mut copy, &bundle.data);
    }
    Ok(Cow::Owned(copy))
}
