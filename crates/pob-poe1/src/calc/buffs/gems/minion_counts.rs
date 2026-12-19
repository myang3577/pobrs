//! Number of the minions that the player has (`CalcPerform.lua:1476-1546`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModTag, ModType};
use pob_data_gen::game_data::SkillDef;

use super::buff_effect::{build_skill_buff_setup, skill_cfg};
use super::{GemEffect, GemGroup, link_supports};
use crate::calc::modlib;
use crate::calc::offense::skill::groups::is_enabled;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

#[derive(Default)]
struct MinionCounts {
    total: f64,
    non_vaal: f64,
    permanent: f64,
}

fn eval_minion_limit(
    env: &Env<'_>,
    active: &GemEffect<'_>,
    group: &GemGroup<'_>,
    limit_stat: &str,
) -> f64 {
    let global = EvalConfig::default();
    if let Some(over) = env
        .db
        .override_val(&[limit_stat], &global)
        .and_then(|v| v.as_number())
    {
        return over.floor();
    }
    let (linked, types) = link_supports(&group.supports, active.skill, &env.gear);
    let cfg = skill_cfg(active, &types, group.slot.as_deref());
    let setup = build_skill_buff_setup(env, active, &linked, &types, &cfg, env.constants);
    (modlib::value(&setup.skill_db, &cfg, limit_stat)
        * setup.skill_db.more(&["ActiveMinionLimit"], &cfg))
    .floor()
}

/// Minion types that the skill `skill` with the supports `linked` summons.
fn summoned_types<'a>(
    env: &Env<'a>,
    skill: &'a SkillDef,
    linked: &[GemEffect<'a>],
) -> BTreeSet<&'a str> {
    let own = if base_flag(skill, "spectre") {
        &env.doc.meta.specters
    } else {
        &skill.minion_list
    };
    let added = linked
        .iter()
        .flat_map(|support| &support.skill.add_minion_list);
    own.iter().chain(added).map(String::as_str).collect()
}

fn base_flag(skill: &SkillDef, name: &str) -> bool {
    let set = skill.stat_sets.first();
    set.is_some_and(|set| set.base_flags.iter().any(|flag| flag == name))
}

fn count_active_minions(
    env: &mut Env<'_>,
    active: &GemEffect<'_>,
    group: &GemGroup<'_>,
    counts: &mut BTreeMap<String, MinionCounts>,
    out: &mut Poe1CalcOutput,
) -> bool {
    let (linked, types) = link_supports(&group.supports, active.skill, &env.gear);
    let damageable = types.contains("CreatesMinion") && !types.contains("MinionsAreUndamagable");
    let is_vaal = types.contains("Vaal");
    let is_perm = base_flag(active.skill, "permanentMinion");
    for minion_id in summoned_types(env, active.skill, &linked) {
        let Some(minion) = env.data.minions.get(minion_id) else {
            continue;
        };
        if minion.hostile {
            continue;
        }
        let limit_stat = minion.limit.as_deref();
        let count = limit_stat.map_or(1.0, |stat| {
            let c = eval_minion_limit(env, active, group, stat);
            let max_c = c.max(out.stat(stat));
            out.set(stat, max_c);
            env.db.state.set_stat(stat, max_c);
            c
        });
        let key =
            limit_stat.map_or_else(|| format!("{}:{minion_id}", active.skill.id), str::to_owned);
        let entry = counts.entry(key).or_default();
        entry.total = entry.total.max(count);
        if !is_vaal {
            entry.non_vaal = entry.non_vaal.max(count);
        }
        if is_perm {
            entry.permanent = entry.permanent.max(count);
        }
    }
    damageable
}

/// Counts enabled summoned minions and sets `Condition:OnlyMinion`,
/// `Condition:HaveDamageableMinion`, and summoned minion multipliers (`CalcPerform.lua:1476-1546`).
pub(in crate::calc) fn count_summoned_minions(
    env: &mut Env<'_>,
    groups: &[GemGroup<'_>],
    out: &mut Poe1CalcOutput,
) {
    let mut counts: BTreeMap<String, MinionCounts> = BTreeMap::new();
    let mut have_damageable = false;
    for group in groups {
        for active in &group.actives {
            // A disabled skill summons nothing (`CalcPerform.lua:1478`).
            if !is_enabled(env, group.spec, active.spec, active.effect.skill) {
                continue;
            }
            have_damageable |= count_active_minions(env, &active.effect, group, &mut counts, out);
        }
    }
    if have_damageable {
        env.db.state.set_condition("HaveDamageableMinion", true);
    }
    let mut summoned = 0.0;
    for entry in counts.values() {
        summoned += entry.total;
        add_combat_mult(env, "Multiplier:SummonedMinion", entry.total);
        if entry.non_vaal > 0.0 {
            add_combat_mult(env, "Multiplier:NonVaalSummonedMinion", entry.non_vaal);
        }
        if entry.permanent > 0.0 {
            add_combat_mult(env, "Multiplier:PermanentMinion", entry.permanent);
        }
    }
    let override_count = env
        .config
        .input_number("multiplierSummonedMinion")
        .filter(|&v| v != 0.0);
    let effective = override_count.unwrap_or(summoned);
    env.db
        .state
        .set_condition("OnlyMinion", (effective - 1.0).abs() < f64::EPSILON);
}

fn add_combat_mult(env: &mut Env<'_>, name: &str, value: f64) {
    env.db.add_mod(
        Mod::number(name, ModType::Base, value)
            .with_source("Config")
            .with_tag(ModTag::condition("Combat")),
    );
}
