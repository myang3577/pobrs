//! The warning of Eternal Life, which needs the life cost of every skill of the build.

use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;

use crate::calc::offence::{SkillEvaluation, evaluate_skill, resolve_main_skill};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::{self, MainSkill};
use crate::calc::{OtherWeaponSet, Poe2GameData};

/// Whether `skill` is triggered by Blasphemy, which upstream skips when checking
/// `EternalLifeWarning` (`Calcs.lua:543`).
pub(super) fn is_blasphemy_triggered(skill: &MainSkill<'_>, data: &GameDataBundle) -> bool {
    let mut types = skill.skill.skill_types.iter().cloned().collect();
    skill::link_supports(skill.group_gems, data, skill.skill, &mut types)
        .iter()
        .any(|(support, _)| support.id == "SupportBlasphemyPlayer")
}

/// `LifeCost` of each active skill other than `main`, skipping Blasphemy-triggered curses and
/// skills that emit no cost output (`Calcs.lua:533-561`). Calculated lazily as iterated.
fn other_life_costs<'a>(
    env: &'a Env<'a>,
    doc: &'a BuildDocument,
    other_set: OtherWeaponSet<'a>,
    action_speed: f64,
    main: &'a MainSkill<'a>,
) -> impl Iterator<Item = f64> + 'a {
    let data = other_set.game.data;
    skill::groups_with_activity(doc, env.weapon_set)
        .enumerate()
        .filter(|(_, (group, _))| group.enabled)
        .flat_map(move |(index, (group, in_use))| {
            skill::group_active_skills(group, data)
                .enumerate()
                .map(move |(skill_index, skill)| (index, skill_index, group, in_use, skill))
        })
        .filter(move |(.., skill)| {
            let is_main = std::ptr::eq(skill.skill, main.skill)
                && matches!((skill.gem, main.gem), (Some(a), Some(b)) if std::ptr::eq(a, b));
            !is_main && !is_blasphemy_triggered(skill, data)
        })
        .filter_map(move |(index, skill_index, group, in_use, skill)| {
            let slot = group.slot.as_deref();
            if in_use {
                return life_cost(env, &skill, slot, other_set.game, action_speed);
            }
            let other = other_set.perform(index, skill_index);
            let speed = other.output.number("ActionSpeedMod").unwrap_or(1.0);
            let main = resolve_main_skill(&other.doc, data)?;
            life_cost(&other.env, &main, slot, other_set.game, speed)
        })
}

fn life_cost(
    env: &Env,
    skill: &MainSkill<'_>,
    slot: Option<&str>,
    game: Poe2GameData<'_>,
    action_speed: f64,
) -> Option<f64> {
    let mut scratch = CalcOutput::default();
    let stats = SkillEvaluation {
        stats: Some(&mut scratch),
        ..SkillEvaluation::default()
    };
    evaluate_skill(
        env,
        skill,
        slot,
        game.data,
        game.constants,
        action_speed,
        stats,
    );
    scratch.number("LifeCost")
}

/// Sets `EternalLifeWarning` from the life costs of `main`, whose outputs `out` has, and of the
/// other skills of the build.
pub(in crate::calc::offence) fn record_eternal_life_warning(
    (env, doc, other_set): (&Env, &BuildDocument, OtherWeaponSet<'_>),
    main: &MainSkill<'_>,
    action_speed: f64,
    out: &mut CalcOutput,
) {
    let main_cost = (!is_blasphemy_triggered(main, other_set.game.data))
        .then(|| out.number("LifeCost"))
        .flatten();
    let others = other_life_costs(env, doc, other_set, action_speed, main);
    record_warning(main_cost.into_iter().chain(others), out);
}

/// Sets `EternalLifeWarning` (`Calcs.lua:561`). Upstream writes it only with Eternal Life and
/// when a skill was calculated. It warns when a skill costs Life while Energy Shield can recover.
/// `life_costs` gives the `LifeCost` of each calculated skill and is read only as far as needed.
fn record_warning(life_costs: impl IntoIterator<Item = f64>, out: &mut CalcOutput) {
    let mut costs = life_costs.into_iter().peekable();
    if costs.peek().is_none() {
        return;
    }
    let can_recover = out.number("EnergyShieldRecoveryCap").unwrap_or(0.0) > 0.0;
    let warning = can_recover && costs.any(|cost| cost > 0.0);
    out.set_flag("EternalLifeWarning", warning);
}

#[cfg(test)]
mod tests {
    use super::record_warning;
    use crate::calc::output::CalcOutput;

    #[test]
    fn eternal_life_warns_for_a_life_cost_while_energy_shield_can_recover() {
        let mut out = CalcOutput::default();
        out.set("EnergyShieldRecoveryCap", 100.0);
        record_warning([0.0, 12.0], &mut out);
        assert_eq!(out.flag("EternalLifeWarning"), Some(true));

        let mut out = CalcOutput::default();
        out.set("EnergyShieldRecoveryCap", 100.0);
        record_warning([0.0], &mut out);
        assert_eq!(out.flag("EternalLifeWarning"), Some(false));

        let mut out = CalcOutput::default();
        record_warning([12.0], &mut out);
        assert_eq!(out.flag("EternalLifeWarning"), Some(false));
    }

    #[test]
    fn eternal_life_warning_is_absent_without_a_calculated_skill() {
        let mut out = CalcOutput::default();
        out.set("EnergyShieldRecoveryCap", 100.0);
        record_warning([], &mut out);
        assert_eq!(out.flag("EternalLifeWarning"), None);
    }
}
