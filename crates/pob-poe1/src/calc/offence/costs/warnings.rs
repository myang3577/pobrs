//! Warnings about skills that cost more than the pools that pay them (`Calcs.lua:425-455`).

use super::super::skill::MainSkill;
use super::super::skill::player::Player;
use super::{calculate, flag_of};
use crate::calc::buffs::auras::reserved_percent;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Energy shield that pays mana costs.
fn paying_shield(out: &Poe1CalcOutput) -> f64 {
    if flag_of(out, "EnergyShieldProtectsMana") {
        out.stat("EnergyShield")
    } else {
        0.0
    }
}

/// Sets `{Life,Mana,Rage,ES}CostWarning` when the cost of the main skill is more than the pool that
/// pays it (`Calcs.lua:425-443`).
pub(in crate::calc) fn set_warnings(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    out: &mut Poe1CalcOutput,
) {
    for cost in unpayable_costs((skill, env), out, out) {
        out.set_flag(&format!("{cost}Warning"), true);
    }
}

/// Sets the lists of the skills that cost more than the pools that pay them
/// (`Calcs.lua:425-455`).
pub(in crate::calc) fn list_unpayable_skills(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let player = Player::new(env, &env.db, out);
    for (index, candidate) in player.candidates().iter().enumerate() {
        let skill = &candidate.skill;
        let mut costs = Poe1CalcOutput::default();
        calculate(skill, &candidate.db, &candidate.cfg, &mut costs);
        let lists = warning_lists((skill, env), out, &costs);
        if lists.is_empty() {
            continue;
        }
        // Triggers and mirages change the cost. The calculation of the skill has them, but it
        // takes time.
        let calculated = warning_lists((skill, env), out, &player.outputs((index, candidate), 0));
        for list in lists.into_iter().filter(|list| calculated.contains(list)) {
            let names = out.text.entry(list).or_default();
            if !names.is_empty() {
                names.push_str(", ");
            }
            names.push_str(&skill.skill.name);
        }
    }
}

/// The names of the warning lists that a skill with the costs `costs` belongs to.
fn warning_lists(
    skill: (&MainSkill<'_>, &Env<'_>),
    out: &Poe1CalcOutput,
    costs: &Poe1CalcOutput,
) -> Vec<String> {
    let flat = unpayable_costs(skill, out, costs)
        .into_iter()
        .map(|cost| format!("{cost}WarningList"));
    let percent = ["Life", "Mana"]
        .into_iter()
        .filter(|pool| {
            let left = out.stat(&format!("{pool}UnreservedPercent"));
            let cost = costs.stats.get(&format!("{pool}PercentCost"));
            cost.is_some_and(|&cost| left < cost)
        })
        .map(|pool| format!("{pool}PercentCostPercentCostWarningList"));
    flat.chain(percent).collect()
}

/// The names of the `costs` of a skill that are more than the pools in `out`. The skill also pays
/// with what it reserves.
fn unpayable_costs(
    (skill, env): (&MainSkill<'_>, &Env<'_>),
    out: &Poe1CalcOutput,
    costs: &Poe1CalcOutput,
) -> Vec<&'static str> {
    let shield = paying_shield(out);
    let mut unpayable = Vec::new();
    for (pool, cost) in [
        ("LifeUnreserved", "LifeCost"),
        ("ManaUnreserved", "ManaCost"),
        ("Rage", "RageCost"),
        ("EnergyShield", "ESCost"),
    ] {
        let extra = if cost == "ManaCost" { shield } else { 0.0 };
        let missing = costs
            .stats
            .get(cost)
            .map_or(0.0, |cost| cost - extra - out.stat(pool));
        if missing > 0.0 && reserved(env, skill, pool, out) < missing {
            unpayable.push(cost);
        }
    }
    unpayable
}

/// How much of the unreserved pool `pool` the skill reserves as a percentage.
fn reserved(env: &Env<'_>, skill: &MainSkill<'_>, pool: &str, out: &Poe1CalcOutput) -> f64 {
    let index = match pool {
        "ManaUnreserved" => 0,
        "LifeUnreserved" => 1,
        _ => return 0.0,
    };
    let Some(group) = skill.group() else {
        return 0.0;
    };
    let percent = reserved_percent(env, group, skill.skill)[index];
    (out.stat(["Mana", "Life"][index]) * percent / 100.0).ceil()
}
