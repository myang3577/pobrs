//! Reservations of the player's active skills.

use pob_core::build_xml::SkillGroup;
use pob_data_gen::constants::Poe1Constants;
use pob_data_gen::game_data::SkillDef;

use super::{lacks_required_item, skill_disabled};
use crate::calc::buffs::gems::buff_effect::{build_skill_buff_setup, skill_cfg};
use crate::calc::buffs::gems::{self, GemEffect, GemGroup};
use crate::calc::buffs::reservation::{Reserved, skill_reservation};
use crate::calc::setup::Env;

/// Reservation of one active skill.
pub(super) fn reserved_by(
    env: &Env<'_>,
    active: &GemEffect<'_>,
    group: &GemGroup<'_>,
    constants: &Poe1Constants,
) -> [Reserved; 2] {
    let (linked, types) = gems::link_supports(&group.supports, active.skill, &env.gear);
    if !types.contains("HasReservation") {
        return [Reserved::default(); 2];
    }
    let cfg = skill_cfg(active, &types, group.slot.as_deref());
    let setup = build_skill_buff_setup(env, active, &linked, &types, &cfg, constants);
    // Disabled skills neither reserve nor grant buffs (`CalcActiveSkill.lua:541`).
    if skill_disabled(&setup.skill_db, &cfg, group.spec.source.is_some(), &types)
        || lacks_required_item(env, &types)
    {
        return [Reserved::default(); 2];
    }
    skill_reservation(&setup, &types, &cfg)
}

/// Percentages of mana and life that the skill `skill` of the group `spec` reserves
/// (`skillData.<pool>ReservedPercent`).
pub(in crate::calc) fn reserved_percent(
    env: &Env<'_>,
    spec: &SkillGroup,
    skill: &SkillDef,
) -> [f64; 2] {
    gems::enabled_groups(env.doc, env.data, &env.db)
        .iter()
        .filter(|group| std::ptr::eq(group.spec, spec))
        .flat_map(|group| group.actives.iter().map(move |active| (group, active)))
        .find(|(_, active)| active.effect.skill.id == skill.id)
        .map_or([0.0; 2], |(group, active)| {
            reserved_by(env, &active.effect, group, env.constants).map(|pool| pool.percent)
        })
}
