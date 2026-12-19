//! Reservations of the player's active skills.

use pob_core::build_xml::SkillGroup;
use pob_data_gen::constants::Poe1Constants;
use pob_data_gen::game_data::SkillDef;

use super::{lacks_required_item, skill_disabled};
use crate::calc::breakdown::calcs::defense::reservation as reservation_breakdown;
use crate::calc::buffs::gems::buff_effect::{build_skill_buff_setup, skill_cfg};
use crate::calc::buffs::gems::{self, ActiveGem, GemEffect, GemGroup};
use crate::calc::buffs::reservation::{
    Reserved, SkillReservation, SkillReserved, add_reserved, grant_reserved_auras,
    output_reservation, reserved_percents, skill_reservation,
};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Reserves the pools for the active `skills` and returns the total reservation. Buffs depend on
/// conditions that the reservation sets (`CalcPerform.lua:2181`).
pub(super) fn reserve(
    env: &mut Env<'_>,
    skills: &[(&GemGroup<'_>, &ActiveGem<'_>)],
    constants: &Poe1Constants,
    out: &mut Poe1CalcOutput,
) -> [Reserved; 2] {
    let details: Vec<_> = skills
        .iter()
        .map(|(group, active)| reserved_by(env, &active.effect, group, constants))
        .collect();
    if let Some(b) = out.breakdown() {
        reservation_breakdown::start(b);
        for ((_, active), detail) in skills.iter().zip(&details) {
            if let Some((reserved, terms)) = detail {
                reservation_breakdown::skill(b, &active.effect.skill.name, reserved, terms);
            }
        }
    }
    let reserved: Vec<_> = details
        .into_iter()
        .map(|detail| detail.map(|(reserved, _)| reserved))
        .collect();
    let totals = reserved
        .iter()
        .flatten()
        .fold(Default::default(), add_reserved);
    output_reservation(env, totals, out);
    grant_reserved_auras(env, out);
    let max_pools = ["Mana", "Life"].map(|k| env.db.state.stats.get(k).copied().unwrap_or(0.0));
    // A skill reads the reservation of the first enabled reserving skill of its name
    // (`ModStore:GetStat`), so a second aura of a name gets the effect of the first.
    for ((_, active), reserved) in skills.iter().zip(reserved) {
        if let Some(reserved) = reserved {
            let percents = reserved_percents(reserved, max_pools);
            let name = active.effect.skill.name.clone();
            let reservation = SkillReservation { percents, reserved };
            env.skill_reservations.entry(name).or_insert(reservation);
        }
    }
    totals
}

/// Reservation of one active skill, or `None` when the skill has no reservation or is disabled.
fn reserved_by(
    env: &Env<'_>,
    active: &GemEffect<'_>,
    group: &GemGroup<'_>,
    constants: &Poe1Constants,
) -> Option<SkillReserved> {
    let (linked, types) = gems::link_supports(&group.supports, active.skill, &env.gear);
    if !types.contains("HasReservation") {
        return None;
    }
    let cfg = skill_cfg(active, &types, group.slot.as_deref());
    let setup = build_skill_buff_setup(env, active, &linked, &types, &cfg, constants);
    // Disabled skills neither reserve nor grant buffs (`CalcActiveSkill.lua:541`).
    if skill_disabled(&setup.skill_db, &cfg, group.spec.source.is_some(), &types)
        || lacks_required_item(env, &types)
    {
        return None;
    }
    Some(skill_reservation(&setup, &types, &cfg))
}

/// Percentages of mana and life that the skill `skill` of the group `spec` reserves
/// (`skillData.<pool>ReservedPercent`).
pub(in crate::calc) fn reserved_percent(
    env: &Env<'_>,
    spec: &SkillGroup,
    skill: &SkillDef,
) -> [f64; 2] {
    gems::enabled_groups(env)
        .iter()
        .filter(|group| std::ptr::eq(group.spec, spec))
        .flat_map(|group| group.actives.iter().map(move |active| (group, active)))
        .find(|(_, active)| active.effect.skill.id == skill.id)
        .map_or([0.0; 2], |(group, active)| {
            reserved_by(env, &active.effect, group, env.constants)
                .map_or([0.0; 2], |(reserved, _)| reserved.map(|pool| pool.percent))
        })
}
