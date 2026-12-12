//! Damage over time that the player takes, and the net recovery with it
//! (`CalcDefence.lua:3839-4222`).

use pob_core::mod_db::{ModStore, ModType};

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::degen::{self as breakdown, DegenRow, NetPool, PoolDegen};
use pob_core::breakdown::lua_format::f;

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
    let scale = crit_effect / out.number("EnemyCritEffect").unwrap_or(1.0);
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

/// The parts of damage over time of each type that life, mana, and energy shield take. `None`
/// for a type without damage.
fn drains(
    env: &Env,
    out: &CalcOutput,
    degen: &[f64; TYPE_COUNT],
) -> [Option<PoolDegen>; TYPE_COUNT] {
    let shield_recovers = number(out, "EnergyShieldRegenRecovery") > 0.0;
    let shield_protects_mana = env.db.flag(&["EnergyShieldProtectsMana"], &cfg());
    std::array::from_fn(|idx| {
        let value = degen[idx];
        if value == 0.0 {
            return None;
        }
        let name = TYPE_NAMES[idx];
        let mana = (number(out, &format!("{name}MindOverMatter"))
            + number(out, "sharedMindOverMatter"))
            / 100.0;
        let bypass = number(out, &format!("{name}EnergyShieldBypass")) / 100.0;
        Some(if !shield_recovers {
            PoolDegen {
                life: value * (1.0 - mana),
                mana: value * mana,
                energy_shield: 0.0,
            }
        } else if shield_protects_mana {
            PoolDegen {
                life: value * (1.0 - mana),
                mana: value * bypass * mana,
                energy_shield: value * (1.0 - bypass) * mana,
            }
        } else {
            PoolDegen {
                life: value * bypass * (1.0 - mana),
                mana: value * bypass * mana,
                energy_shield: value * (1.0 - bypass),
            }
        })
    })
}

/// The sums of the parts of `drains` that life, mana, and energy shield take.
fn drain_totals(split: &[Option<PoolDegen>; TYPE_COUNT]) -> (f64, f64, f64) {
    split.iter().flatten().fold((0.0, 0.0, 0.0), |total, part| {
        (
            total.0 + part.life,
            total.1 + part.mana,
            total.2 + part.energy_shield,
        )
    })
}

/// Damage over time that the player takes of each type, from damage of the types of `base`.
/// `None` for a type without damage. With the rows of the breakdowns, whose source `source`
/// names.
fn taken_damage(
    env: &Env,
    out: &CalcOutput,
    base: &[f64; TYPE_COUNT],
    source: impl Fn(usize) -> Option<String>,
) -> ([Option<f64>; TYPE_COUNT], Vec<DegenRow>) {
    let mut taken = [None; TYPE_COUNT];
    let mut rows = Vec::new();
    for (from, value) in base.iter().enumerate().filter(|(_, value)| **value > 0.0) {
        for (to, share) in taken_as(env, from).into_iter().enumerate() {
            if share > 0.0 {
                let mult = number(out, &format!("{}TakenDotMult", TYPE_NAMES[to]));
                *taken[to].get_or_insert(0.0) += value * share * mult;
                rows.push(DegenRow {
                    source: source(from),
                    from,
                    to,
                    base: *value,
                    percent: share * 100.0,
                    mult,
                });
            }
        }
    }
    (taken, rows)
}

/// Records `<Type><suffix>` of `taken`. Returns the damage of each type.
fn record_types(
    out: &mut CalcOutput,
    taken: [Option<f64>; TYPE_COUNT],
    suffix: &str,
) -> [f64; TYPE_COUNT] {
    for (name, value) in TYPE_NAMES.iter().zip(taken) {
        if let Some(value) = value {
            out.set(&format!("{name}{suffix}"), value);
        }
    }
    taken.map(|value| value.unwrap_or(0.0))
}

/// Sets the damage over time from the modifiers of the player, and the net recovery with it.
/// Returns the damage of each type.
fn build_degen(env: &Env, out: &mut CalcOutput) -> [f64; TYPE_COUNT] {
    let base = TYPE_NAMES.map(|name| {
        let name = format!("{name}Degen");
        env.db.sum(ModType::Base, &[&name], &cfg())
    });
    let (taken, rows) = taken_damage(env, out, &base, |_| None);
    let degen = record_types(out, taken, "BuildDegen");
    if let Some(b) = out.breakdown().filter(|_| !rows.is_empty()) {
        breakdown::degen_tables(b, ("TotalBuildDegen", "BuildDegen"), &rows);
    }
    let total: f64 = degen.iter().sum();
    if total == 0.0 {
        return degen;
    }
    out.set("TotalBuildDegen", total);
    let split = drains(env, out, &degen);
    let (life, mana, shield) = drain_totals(&split);
    let mut pools = Vec::new();
    for (resource, drain) in [
        ("Life", life),
        ("Mana", mana),
        ("EnergyShield", shield),
        ("Ward", 0.0),
    ] {
        let regen = number(out, &format!("{resource}RegenRecovery"));
        out.set(&format!("Net{resource}Regen"), regen - drain);
        pools.push(NetPool {
            regen,
            recoup: 0.0,
            loss: 0.0,
            net: regen - drain,
        });
    }
    out.set("TotalNetRegen", pools.iter().map(|pool| pool.net).sum());
    if let Some(b) = out.breakdown() {
        net_regen(b, "", &split, &pools);
    }
    degen
}

/// `breakdown.Net<Pool>Regen`, `NetWardRegen`, and `TotalNetRegen`, or the `Comprehensive`
/// ones, of the life, mana, energy shield, and ward `pools` (`CalcDefence.lua:3972-3991` and
/// `4221-4243`).
fn net_regen(
    b: &mut Breakdowns,
    prefix: &str,
    split: &[Option<PoolDegen>; TYPE_COUNT],
    pools: &[NetPool],
) {
    let [life, mana, shield, ward] = pools else {
        return;
    };
    breakdown::net_regen(b, prefix, split, &[*life, *mana, *shield]);
    let ward_line = format!("{} ^8(total runic ward regen)", f(ward.regen, 1));
    b.set(format!("{prefix}NetWardRegen"), vec![ward_line]);
    // The comprehensive total lists the ward before the energy shield.
    let shield = ("Energy Shield", shield.net);
    let ward = ("Runic Ward", ward.net);
    let (third, fourth) = if prefix.is_empty() {
        (shield, ward)
    } else {
        (ward, shield)
    };
    let totals = [("Life", life.net), ("Mana", mana.net), third, fourth];
    breakdown::total_net_regen(b, prefix, &totals);
}

/// Sets the damage over time from the modifiers of the player and from the enemy, whose damage of
/// each type is `damages`, and the net recovery.
pub(super) fn calculate(env: &Env, damages: &[f64; TYPE_COUNT], out: &mut CalcOutput) {
    let over_time = env.config.text("enemyDamageType") == Some("DamageOverTime");
    let of_build = build_degen(env, out);
    let base = if over_time {
        *damages
    } else {
        ailment_damage(env, out)
    };
    let source = |idx: usize| {
        Some(if over_time {
            let name = format!("enemy{}Damage", TYPE_NAMES[idx]);
            let configured = env.config.number(&name).is_some();
            if configured { "Config" } else { "Default" }.to_owned()
        } else if idx == CHAOS {
            "Poison".to_owned()
        } else {
            "Ignite".to_owned()
        })
    };
    let (taken, rows) = taken_damage(env, out, &base, source);
    let of_enemy = record_types(out, taken, "EnemyDegen");
    if of_enemy.iter().sum::<f64>() == 0.0 {
        return;
    }
    if let Some(b) = out.breakdown() {
        breakdown::degen_tables(b, ("TotalDegen", "EnemyDegen"), &rows);
    }
    let degen: [f64; TYPE_COUNT] = std::array::from_fn(|idx| of_build[idx] + of_enemy[idx]);
    out.set("TotalDegen", degen.iter().sum());
    let split = drains(env, out, &degen);
    let (life, mana, shield) = drain_totals(&split);
    let pool = |name: &str, drain: f64, loss: f64| {
        let regen = number(out, &format!("{name}RegenRecovery"));
        let recoup = number(out, &format!("{name}RecoupRecoveryAvg"));
        NetPool {
            regen,
            recoup,
            loss,
            net: regen + recoup - drain - loss,
        }
    };
    let pools = [
        pool("Life", life, number(out, "LifeLossLostAvg")),
        pool("Mana", mana, 0.0),
        pool("EnergyShield", shield, 0.0),
    ];
    let ward = number(out, "WardRegenRecovery");
    let ward = NetPool {
        regen: ward,
        recoup: 0.0,
        loss: 0.0,
        net: ward,
    };
    for (name, pool) in ["Life", "Mana", "EnergyShield", "Ward"]
        .into_iter()
        .zip(pools.iter().chain([&ward]))
    {
        out.set(&format!("ComprehensiveNet{name}Regen"), pool.net);
    }
    let total = pools.iter().map(|pool| pool.net).sum::<f64>() + ward.net;
    out.set("ComprehensiveTotalNetRegen", total);
    if let Some(b) = out.breakdown() {
        let [life, mana, shield] = pools;
        net_regen(b, "Comprehensive", &split, &[life, mana, shield, ward]);
    }
}
