//! Reservations of the player's active skills.

use pob_data_gen::constants::Poe1Constants;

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
