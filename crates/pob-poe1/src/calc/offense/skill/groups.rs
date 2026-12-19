//! The socket groups whose skills upstream creates (`CalcSetup.lua:1825`).

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_data_gen::game_data::SkillDef;

use super::super::super::buffs::gems;
use super::super::super::setup::Env;
use super::{MainSkill, SkillState, build_active_skill};

/// Position of the main socket group in the active skill set (`build.mainSocketGroup`, clamped).
pub(in crate::calc) fn main_group_index(doc: &BuildDocument) -> Option<usize> {
    let count = gems::active_skill_set(doc)?.groups.len();
    let index = usize::try_from(doc.meta.main_socket_group).unwrap_or(1);
    (count > 0).then(|| index.clamp(1, count) - 1)
}

/// The main socket group, and the enabled groups of the active weapon set, with their positions.
/// The main group has skills even when it is disabled or in the other weapon set.
pub(in crate::calc) fn skill_groups(
    doc: &BuildDocument,
) -> impl Iterator<Item = (usize, &SkillGroup)> {
    let main = main_group_index(doc);
    let use_second = gems::use_second_weapon_set(doc);
    gems::active_skill_set(doc)
        .into_iter()
        .flat_map(|set| set.groups.iter().enumerate())
        .filter(move |(index, group)| {
            Some(*index) == main
                || (group.enabled && gems::slot_in_active_set(group.slot.as_deref(), use_second))
        })
}

impl MainSkill<'_> {
    /// Position of the gem of the skill in its socket group.
    pub(in crate::calc) fn gem_index(&self) -> Option<usize> {
        let gem = self.gem?;
        self.group?
            .gems
            .iter()
            .position(|other| std::ptr::eq(other, gem))
    }
}

/// Whether weapon rules and `DisableSkill` leave the skill `skill` of the gem `spec` its
/// modifiers and those of its supports (`CalcActiveSkill.lua:546`).
pub(in crate::calc) fn keeps_modifiers<'a>(
    env: &Env<'a>,
    group: &'a SkillGroup,
    spec: &'a GemSpec,
    skill: &'a SkillDef,
) -> bool {
    !matches!(
        skill_state(env, group, spec, skill),
        SkillState::Disabled(_)
    )
}

/// Whether the skill `skill` of the gem `spec` is enabled (`not skillFlags.disable`). A skill with
/// two triggers keeps its modifiers but is disabled.
pub(in crate::calc) fn is_enabled<'a>(
    env: &Env<'a>,
    group: &'a SkillGroup,
    spec: &'a GemSpec,
    skill: &'a SkillDef,
) -> bool {
    skill_state(env, group, spec, skill) == SkillState::Enabled
}

fn skill_state<'a>(
    env: &Env<'a>,
    group: &'a SkillGroup,
    spec: &'a GemSpec,
    skill: &'a SkillDef,
) -> SkillState {
    let candidates = gems::group_supports(env.socketing(), group);
    build_active_skill(env, group, spec, skill, &candidates).state
}
