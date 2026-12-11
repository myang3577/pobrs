//! Damage over time from the enemy, and the net recovery with it (`CalcDefence.lua:3987-4222`).

use pob_core::mod_db::{ModStore, ModType};

use super::{TYPE_COUNT, TYPE_NAMES, cfg, is_ele, number};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

const PHYSICAL: usize = 0;
const FIRE: usize = 3;
const CHAOS: usize = 4;
/// Crit chance of the enemy above which its critical hits count as a source of Ignite.
const CRIT_THRESHOLD: f64 = 10.1;

/// Share of damage over time of `source` that the player takes as each type
/// (`damageOverTimeShiftTable`).
fn taken_as(env: &Env, source: usize) -> [f64; TYPE_COUNT] {
    let c = cfg();
    let mut shares: [f64; TYPE_COUNT] = std::array::from_fn(|target| {
        if target == source {
            return 0.0;
        }
        let mut names = vec![format!(
            "{}DamageTakenAs{}",
            TYPE_NAMES[source], TYPE_NAMES[target]
        )];
        if is_ele(source) {
            names.push(format!("ElementalDamageTakenAs{}", TYPE_NAMES[target]));
        }
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        env.db.sum(ModType::Base, &names, &c) / 100.0
    });
    let total: f64 = shares.iter().sum();
    shares[source] = (1.0 - total).max(0.0);
    shares
}

/// Damage over time from the ailments that the hits of the enemy inflict.
fn ailment_damage(env: &Env, out: &CalcOutput) -> [f64; TYPE_COUNT] {
    let c = cfg();
    let avoided = |ailment: &str| number(out, &format!("{ailment}AvoidChance"));
    let effect = |ailment: &str| number(out, &format!("Self{ailment}Effect"));
    let crit_chance = number(out, "EnemyCritChance");
    let crit_effect =
        1.0 + crit_chance / 100.0 * 0.5 * (1.0 - number(out, "CritExtraDamageReduction") / 100.0);
    let scale = crit_effect / number(out, "EnemyCritEffect");
    let taken = |types: &[usize]| -> f64 {
        types
            .iter()
            .map(|idx| number(out, &format!("{}TakenDamage", TYPE_NAMES[*idx])))
            .sum()
    };
    let mut damage = [0.0; TYPE_COUNT];
    let base_chance = env.enemy_db.sum(
        ModType::Base,
        &["IgniteChance", "ElementalAilmentChance", "AilmentChance"],
        &c,
    );
    let crits_ignite = (crit_chance > CRIT_THRESHOLD || base_chance > 0.0)
        && crit_chance > 0.0
        && !env
            .db
            .flag(&["CritsOnYouDontAlwaysApplyElementalAilments"], &c);
    if (base_chance > 0.0 || crits_ignite)
        && avoided("Ignite") < 100.0
        && number(out, "SelfIgniteDuration") != 0.0
    {
        let all: Vec<usize> = (0..TYPE_COUNT).collect();
        let sources = if env.enemy_db.flag(&["AllDamageIgnites"], &c) {
            all.as_slice()
        } else {
            &[FIRE]
        };
        damage[FIRE] +=
            taken(sources) * env.misc.ignite_percent_base * scale * effect("Ignite") / 100.0;
    }
    if env.enemy_db.sum(ModType::Base, &["PoisonChance"], &c) > 0.0
        && avoided("Poison") < 100.0
        && number(out, "SelfPoisonDuration") != 0.0
    {
        damage[CHAOS] +=
            taken(&[PHYSICAL, CHAOS]) * env.misc.poison_percent_base * scale * effect("Poison")
                / 100.0;
    }
    damage
}

/// The parts of damage over time of each type that life, mana, and energy shield take.
fn drains(env: &Env, out: &CalcOutput, degen: &[f64; TYPE_COUNT]) -> (f64, f64, f64) {
    let shield_recovers = number(out, "EnergyShieldRegenRecovery") > 0.0;
    let shield_protects_mana = env.db.flag(&["EnergyShieldProtectsMana"], &cfg());
    let mut total = (0.0, 0.0, 0.0);
    for (idx, value) in degen.iter().enumerate().filter(|(_, value)| **value != 0.0) {
        let name = TYPE_NAMES[idx];
        let mana = (number(out, &format!("{name}MindOverMatter"))
            + number(out, "sharedMindOverMatter"))
            / 100.0;
        let bypass = number(out, &format!("{name}EnergyShieldBypass")) / 100.0;
        if !shield_recovers {
            total.0 += value * (1.0 - mana);
            total.1 += value * mana;
            continue;
        }
        if shield_protects_mana {
            total.0 += value * (1.0 - mana);
            total.2 += value * (1.0 - bypass) * mana;
        } else {
            total.0 += value * bypass * (1.0 - mana);
            total.2 += value * (1.0 - bypass);
        }
        total.1 += value * bypass * mana;
    }
    total
}

/// Sets the damage over time from the enemy, whose damage of each type is `damages`, and the net
/// recovery.
pub(super) fn calculate(env: &Env, damages: &[f64; TYPE_COUNT], out: &mut CalcOutput) {
    let over_time = env.config.text("enemyDamageType") == Some("DamageOverTime");
    let base = if over_time {
        *damages
    } else {
        ailment_damage(env, out)
    };
    let mut degen = [0.0; TYPE_COUNT];
    let mut takes = [false; TYPE_COUNT];
    for (source, value) in base.iter().enumerate().filter(|(_, value)| **value > 0.0) {
        for (target, share) in taken_as(env, source).into_iter().enumerate() {
            if share > 0.0 {
                let mult = number(out, &format!("{}TakenDotMult", TYPE_NAMES[target]));
                degen[target] += value * share * mult;
                takes[target] = true;
            }
        }
    }
    for idx in (0..TYPE_COUNT).filter(|idx| takes[*idx]) {
        out.set(&format!("{}EnemyDegen", TYPE_NAMES[idx]), degen[idx]);
    }
    let total: f64 = degen.iter().sum();
    if total == 0.0 {
        return;
    }
    out.set("TotalDegen", total);
    let (life, mana, shield) = drains(env, out, &degen);
    let life = number(out, "LifeRegenRecovery") + number(out, "LifeRecoupRecoveryAvg")
        - life
        - number(out, "LifeLossLostAvg");
    let mana = number(out, "ManaRegenRecovery") + number(out, "ManaRecoupRecoveryAvg") - mana;
    let ward = number(out, "WardRegenRecovery");
    let shield = number(out, "EnergyShieldRegenRecovery")
        + number(out, "EnergyShieldRecoupRecoveryAvg")
        - shield;
    out.set("ComprehensiveNetLifeRegen", life);
    out.set("ComprehensiveNetManaRegen", mana);
    out.set("ComprehensiveNetWardRegen", ward);
    out.set("ComprehensiveNetEnergyShieldRegen", shield);
    out.set("ComprehensiveTotalNetRegen", life + mana + ward + shield);
}
