//! Warnings about skills whose cost is more than the pool that pays it (`Calcs.lua:533-575`).

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, ModStore};

use super::eternal_life::is_blasphemy_triggered;
use super::{CostInput, calculate};
use crate::calc::Poe2GameData;
use crate::calc::offense::{
    mechanics::ammo_skill, prepare_skill_setup, skill_cfg, unarmed_weapon, weapon_disable_reason,
};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::{self, MainSkill};

/// A cost, the pool that pays it, and the output of the warning.
type Payment = (&'static str, &'static str, &'static str);

const FLAT: [Payment; 5] = [
    ("LifeCost", "LifeUnreserved", "LifeCostWarning"),
    ("ManaCost", "ManaUnreserved", "ManaCostWarning"),
    ("ESCost", "EnergyShield", "ESCostWarning"),
    ("RageCost", "Rage", "RageCostWarning"),
    ("WardCost", "Ward", "WardCostWarning"),
];

const PERCENT: [Payment; 2] = [
    (
        "LifePercentCost",
        "LifeUnreservedPercent",
        "LifePercentCostPercentCostWarning",
    ),
    (
        "ManaPercentCost",
        "ManaUnreservedPercent",
        "ManaPercentCostPercentCostWarning",
    ),
];

/// The warnings of a skill with `costs`. A missing pool counts as 0. `shield` is the energy shield
/// that pays mana costs.
fn unpayable<'a>(
    payments: &'a [Payment],
    (pools, costs): (&'a CalcOutput, &'a CalcOutput),
    shield: f64,
) -> impl Iterator<Item = &'static str> + 'a {
    payments.iter().filter_map(move |&(cost, pool, warning)| {
        let extra = if cost == "ManaCost" { shield } else { 0.0 };
        let cost = costs.number(cost)?;
        (pools.number(pool).unwrap_or(0.0) + extra < cost).then_some(warning)
    })
}

/// Sets the warnings of the main skill. `shield` is the energy shield that pays mana costs.
pub(super) fn record_main_skill(out: &mut CalcOutput, shield: f64) {
    let warnings: Vec<_> = unpayable(&FLAT, (out, out), shield).collect();
    for warning in warnings {
        out.set_flag(warning, true);
    }
}

/// The costs of one use of `skill`. `None` when the skill cannot be used.
fn skill_costs(
    env: &Env,
    skill: &MainSkill<'_>,
    slot: Option<&str>,
    game: Poe2GameData<'_>,
) -> Option<CalcOutput> {
    let Poe2GameData {
        data, constants, ..
    } = game;
    let unarmed = unarmed_weapon(env, constants);
    let weapon = env.gear.weapon.as_ref().unwrap_or(&unarmed);
    let (db, setup, level) = prepare_skill_setup(env, skill, weapon, slot, data, constants);
    if weapon_disable_reason(skill.skill, &setup, env).is_some() {
        return None;
    }
    let cfg = skill_cfg(
        env,
        skill.skill,
        &setup,
        Some(weapon),
        Some("MainHandAttack"),
        slot.map(str::to_owned),
    );
    let cost_skill = ammo_skill(skill, data).unwrap_or(skill.skill);
    let input = CostInput {
        db: &db,
        cfg: &cfg,
        gem_cost: skill::level_def(cost_skill, level).map(|level| &level.cost),
        speed: 0.0,
        cooldown: None,
        totem: false,
        use_kind: "cast",
    };
    let mut costs = CalcOutput::default();
    calculate(&input, &mut costs);
    Some(costs)
}

/// Adds a skill with `costs` to the lists of the pools that cannot pay it.
fn add_to_lists(name: &str, costs: &CalcOutput, shield: f64, out: &mut CalcOutput) {
    let warnings: Vec<_> = [&FLAT[..], &PERCENT]
        .into_iter()
        .flat_map(|payments| unpayable(payments, (out, costs), shield))
        .collect();
    for warning in warnings {
        let list = out.strings.entry(format!("{warning}List")).or_default();
        if !list.is_empty() {
            list.push_str(", ");
        }
        list.push_str(name);
    }
}

/// Sets the lists of the skills that cost more than the pools in `out`.
pub(in crate::calc) fn list_unpayable_skills(
    env: &Env,
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    out: &mut CalcOutput,
) {
    let protects = env
        .db
        .flag(&["EnergyShieldProtectsMana"], &EvalConfig::default());
    let shield = if protects {
        out.set_flag("EnergyShieldProtectsMana", true);
        out.number("EnergyShield").unwrap_or(0.0)
    } else {
        0.0
    };
    for group in skill::enabled_groups(doc) {
        let env = env.of_group(doc, group);
        for skill in skill::group_active_skills(group, game.data) {
            if is_blasphemy_triggered(&skill, game.data) {
                continue;
            }
            let Some(costs) = skill_costs(env, &skill, group.slot.as_deref(), game) else {
                continue;
            };
            add_to_lists(&skill.skill.name, &costs, shield, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::record_main_skill;
    use crate::calc::output::CalcOutput;

    #[test]
    fn cost_more_than_the_pool_warns_also_without_the_pool_output() {
        let mut out = CalcOutput::default();
        out.set("RageCost", 10.0);
        out.set("WardCost", 10.0);
        out.set("Ward", 10.0);
        record_main_skill(&mut out, 0.0);
        assert_eq!(out.flag("RageCostWarning"), Some(true));
        assert_eq!(out.flag("WardCostWarning"), None);
    }

    #[test]
    fn reserved_mana_and_the_paying_energy_shield_change_the_mana_warning() {
        let warning = |shield: f64| {
            let mut out = CalcOutput::default();
            out.set("ManaCost", 80.0);
            out.set("Mana", 100.0);
            out.set("ManaUnreserved", 60.0);
            record_main_skill(&mut out, shield);
            out.flag("ManaCostWarning")
        };
        assert_eq!(warning(0.0), Some(true));
        assert_eq!(warning(20.0), None);
    }
}
