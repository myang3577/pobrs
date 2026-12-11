//! Hit pool construction and iterative pool-drain simulation (`CalcDefence.lua`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::ehp_keys::{self, MomPools};
use super::{cfg, flag};
use crate::calc::{
    buffs::gems::ally_pools::{AllyPool, active_ally_pools},
    modlib::{modifier, round},
    output::Poe1CalcOutput,
    setup::Env,
};

pub(super) const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

pub(super) fn is_elemental(kind: &str) -> bool {
    matches!(kind, "Lightning" | "Cold" | "Fire")
}

/// Armour reduction in percent without rounding (`calcs.armourReductionF`).
pub(super) fn armour_reduction_f(armour: f64, raw: f64) -> f64 {
    if armour == 0.0 && raw == 0.0 {
        return 0.0;
    }
    armour / (armour + raw * 5.0) * 100.0
}

/// Per-type hit mitigation parameters used by `taken_hit_from_damage` and max-hit quadratic.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct HitTypeInfo {
    pub(super) resist_mult: f64,
    pub(super) eff_applied_armour: f64,
    pub(super) flat_dr_pct: f64,
    pub(super) overwhelm_pct: f64,
    pub(super) after_reduction_taken_mult: f64,
    pub(super) taken_flat: f64,
    pub(super) damage_reduction_pct: f64,
    pub(super) total_hit_pool: f64,
    pub(super) enemy_damage_mult: f64,
}

/// Pool parameters shared between EHP and max-hit smoothing (`CalcDefence.lua` lines 2289-2640).
#[derive(Debug, Clone)]
pub(super) struct PoolSpec {
    pub(super) life: f64,
    pub(super) life_unreserved: f64,
    pub(super) life_recoverable: f64,
    pub(super) mana_unreserved: f64,
    pub(super) es_cap: f64,
    pub(super) ward: f64,
    pub(super) ward_bypass: f64,
    pub(super) ward_avoid_break: f64,
    pub(super) eb_protects_mana: bool,
    pub(super) prevented_life_loss: f64,
    pub(super) prevented_below_half: f64,
    pub(super) prevented_total: f64,
    pub(super) shared_mom: f64,
    pub(super) typed_mom: [f64; 5],
    pub(super) es_bypass: [f64; 5],
    pub(super) shared_aegis: f64,
    pub(super) shared_ele_aegis: f64,
    pub(super) typed_aegis: [f64; 5],
    pub(super) shared_guard: f64,
    pub(super) shared_guard_rate: f64,
    pub(super) typed_guard: [f64; 5],
    pub(super) typed_guard_rate: [f64; 5],
    pub(super) ally_pools: Vec<AllyPool>,
    /// Number of hits that Vaal Arctic Armour weakens, and the share of them that it prevents.
    pub(super) arctic_hits: f64,
    pub(super) arctic_mitigation: f64,
}

pub(super) fn build_shift_table(env: &Env<'_>) -> [[f64; 5]; 5] {
    let cfg = cfg();
    let mut table = [[0.0; 5]; 5];
    for (from_idx, from) in DAMAGE_TYPES.iter().enumerate() {
        let mut dest_total = 0.0;
        let ele = is_elemental(from);
        for (to_idx, to) in DAMAGE_TYPES.iter().enumerate() {
            if to_idx == from_idx {
                continue;
            }
            let base_key = format!("{from}DamageTakenAs{to}");
            let hit_key = format!("{from}DamageFromHitsTakenAs{to}");
            let mut val = env.db.sum(ModType::Base, &[&base_key, &hit_key], &cfg);
            if ele {
                let ele_base = format!("ElementalDamageTakenAs{to}");
                let ele_hit = format!("ElementalDamageFromHitsTakenAs{to}");
                val += env.db.sum(ModType::Base, &[&ele_base, &ele_hit], &cfg);
            }
            table[from_idx][to_idx] = val;
            dest_total += val;
        }
        table[from_idx][from_idx] = (100.0 - dest_total).max(0.0);
    }
    table
}

pub(super) fn calc_life_hit_pool(
    life: f64,
    max_life: f64,
    prevented: f64,
    prevented_below_half: f64,
) -> f64 {
    let life = life.max(0.0);
    let half = max_life * 0.5;
    let above = (life - half).max(0.0);
    let below = life.min(half);
    let above_pool = if above == 0.0 {
        0.0
    } else if prevented >= 100.0 {
        f64::INFINITY
    } else {
        above / (1.0 - prevented / 100.0)
    };
    let below_pool = if below == 0.0 {
        0.0
    } else if prevented >= 100.0 || prevented_below_half >= 100.0 {
        f64::INFINITY
    } else {
        below / (1.0 - prevented_below_half / 100.0) / (1.0 - prevented / 100.0)
    };
    above_pool + below_pool
}

fn calc_mom_eb_pool(
    life_pool: f64,
    mom_effect: f64,
    es_bypass: f64,
    mana_unreserved: f64,
    es_cap: f64,
    eb_protects_mana: bool,
) -> f64 {
    let life_pool = life_pool.max(0.0);
    let mana = mana_unreserved.max(0.0);
    let max_mom = if mom_effect < 1.0 && life_pool.is_finite() {
        life_pool / (1.0 - mom_effect) - life_pool
    } else {
        f64::INFINITY
    };
    let max_mana = mana.min(max_mom).floor();
    let max_es = if eb_protects_mana && es_bypass < 1.0 {
        let eb_limit = if life_pool.is_finite() {
            (life_pool + max_mana) / (1.0 - (1.0 - es_bypass) * mom_effect) - (life_pool + max_mana)
        } else {
            f64::INFINITY
        };
        es_cap
            .min(max_mom * (1.0 - es_bypass))
            .min(eb_limit)
            .floor()
    } else {
        0.0
    };
    let mana_used = (max_mom - max_es).min(max_mana).floor();
    life_pool + mana_used + max_es
}

fn read_aegis(env: &Env<'_>, cfg: &EvalConfig) -> (f64, f64, [f64; 5]) {
    let shared = env.db.max_val(&["AegisValue"], cfg).unwrap_or(0.0).max(0.0);
    let ele = env
        .db
        .max_val(&["ElementalAegisValue"], cfg)
        .unwrap_or(0.0)
        .max(0.0);
    let mut typed = [0.0; 5];
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        typed[i] = env
            .db
            .max_val(&[&format!("{kind}AegisValue")], cfg)
            .unwrap_or(0.0)
            .max(0.0);
    }
    (shared, ele, typed)
}

fn read_guard(env: &Env<'_>, cfg: &EvalConfig) -> (f64, f64, [f64; 5], [f64; 5]) {
    let shared_rate = env
        .db
        .sum(ModType::Base, &["GuardAbsorbRate"], cfg)
        .clamp(0.0, 100.0);
    let shared = if shared_rate > 0.0 {
        let base = env.db.sum(ModType::Base, &["GuardAbsorbLimit"], cfg);
        (base * modifier(&env.db, cfg, &["GuardAbsorbLimit"])).max(0.0)
    } else {
        0.0
    };
    let mut rates = [0.0; 5];
    let mut limits = [0.0; 5];
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let rate = env
            .db
            .sum(ModType::Base, &[&format!("{kind}GuardAbsorbRate")], cfg)
            .clamp(0.0, 100.0);
        rates[i] = rate;
        if rate > 0.0 {
            let name = format!("{kind}GuardAbsorbLimit");
            let base = env.db.sum(ModType::Base, &[&name], cfg);
            limits[i] = (base * modifier(&env.db, cfg, &[&name])).max(0.0);
        }
    }
    (shared, shared_rate, limits, rates)
}

fn read_es_bypass(env: &Env<'_>, cfg: &EvalConfig) -> ([f64; 5], f64) {
    let mut bypass = [0.0; 5];
    let mut min_bypass = 100.0_f64;
    let unblocked_bypass = flag(env, "UnblockedDamageDoesBypassES");
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let val = if unblocked_bypass {
            100.0
        } else {
            let mut v = env
                .db
                .override_val(&[&format!("{kind}EnergyShieldBypass")], cfg)
                .and_then(|x| x.as_number())
                .unwrap_or_else(|| {
                    env.db
                        .sum(ModType::Base, &[&format!("{kind}EnergyShieldBypass")], cfg)
                });
            if *kind == "Chaos" && !flag(env, "ChaosNotBypassEnergyShield") {
                v += 100.0;
            }
            v.clamp(0.0, 100.0)
        };
        bypass[i] = val;
        min_bypass = min_bypass.min(val);
    }
    (bypass, min_bypass)
}

struct MomPoolInput {
    life_hit_pool: f64,
    es_bypass: [f64; 5],
    min_bypass: f64,
    mana_unreserved: f64,
    es_cap: f64,
    eb_protects_mana: bool,
}

fn compute_mom_pools(
    env: &Env<'_>,
    cfg: &EvalConfig,
    input: &MomPoolInput,
) -> (f64, [f64; 5], [f64; 5], f64) {
    let shared_mom = env
        .db
        .sum(ModType::Base, &["DamageTakenFromManaBeforeLife"], cfg)
        .clamp(0.0, 100.0);
    let shared_mom_pool = if shared_mom > 0.0 {
        calc_mom_eb_pool(
            input.life_hit_pool,
            shared_mom / 100.0,
            input.min_bypass / 100.0,
            input.mana_unreserved,
            input.es_cap,
            input.eb_protects_mana,
        )
    } else {
        input.life_hit_pool
    };
    let mut typed_mom = [0.0; 5];
    let mut mom_hit_pools = [shared_mom_pool; 5];
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let own = env
            .db
            .sum(
                ModType::Base,
                &[&format!("{kind}DamageTakenFromManaBeforeLife")],
                cfg,
            )
            .clamp(0.0, 100.0 - shared_mom);
        typed_mom[i] = own;
        if own > 0.0 || (input.es_bypass[i] > input.min_bypass && shared_mom > 0.0) {
            mom_hit_pools[i] = calc_mom_eb_pool(
                input.life_hit_pool,
                (own + shared_mom) / 100.0,
                input.es_bypass[i] / 100.0,
                input.mana_unreserved,
                input.es_cap,
                input.eb_protects_mana,
            );
        }
    }
    (shared_mom, typed_mom, mom_hit_pools, shared_mom_pool)
}

pub(super) fn apply_bypass_buffer(pool: f64, buffer: f64, bypass_pct: f64) -> f64 {
    if bypass_pct <= 0.0 {
        return pool + buffer;
    }
    // Damage that bypasses the buffer completely gains nothing from it.
    if bypass_pct >= 100.0 {
        return pool;
    }
    let bypass = bypass_pct / 100.0;
    let protected = buffer / (1.0 - bypass) * bypass;
    (pool - protected).max(0.0) + pool.min(protected) / bypass
}

fn apply_guard_pool(pool: f64, i: usize, spec: &PoolSpec) -> f64 {
    let guard_rate = if spec.shared_guard_rate > 0.0 {
        spec.shared_guard_rate
    } else {
        spec.typed_guard_rate[i]
    };
    if guard_rate <= 0.0 {
        return pool;
    }
    let guard = if spec.shared_guard > 0.0 {
        spec.shared_guard
    } else {
        spec.typed_guard[i]
    };
    if guard_rate >= 100.0 {
        return pool + guard;
    }
    let gr = guard_rate / 100.0;
    let protected = guard / gr * (1.0 - gr);
    (pool - protected).max(0.0) + pool.min(protected) / (1.0 - gr)
}

fn total_pool_for_type(i: usize, kind: &str, mom_pool: f64, spec: &PoolSpec) -> f64 {
    let mut pool = mom_pool;
    if spec.es_bypass[i] < 100.0 && !spec.eb_protects_mana {
        pool = apply_bypass_buffer(pool, spec.es_cap, spec.es_bypass[i]);
    }
    pool = apply_bypass_buffer(pool, spec.ward, spec.ward_bypass);
    let ele_aegis = if is_elemental(kind) {
        spec.typed_aegis[i] + spec.shared_ele_aegis
    } else {
        0.0
    };
    pool += spec.typed_aegis[i].max(spec.shared_aegis).max(ele_aegis);
    let mut pool = apply_guard_pool(pool, i, spec);
    // Undo ally pool drains in reverse order to recover the incoming hit (`CalcDefence.lua:3221`).
    for ally in spec.ally_pools.iter().rev() {
        pool = apply_bypass_buffer(pool, ally.life, (1.0 - ally.percent) * 100.0);
    }
    pool
}

/// Life that damage can take before the player dies (`LifeRecoverable`).
fn life_recoverable(env: &Env<'_>, out: &mut Poe1CalcOutput) -> f64 {
    let life = out.stat("Life");
    let life_unreserved = out.stats.get("LifeUnreserved").copied().unwrap_or(life);
    let mut recoverable = if env.config.flag("conditionLowLife") {
        let cap = life * out.stat("LowLifePercentage") / 100.0;
        if cap < life_unreserved {
            out.set_flag("CappingLife", true);
        }
        cap.min(life_unreserved)
    } else {
        life_unreserved
    };
    if flag(env, "DamageInsteadReservesLife") {
        recoverable = out.stat("LifeCancellableReservation") / 100.0 * life;
    }
    recoverable.max(1.0)
}

/// Percentage of damage that bypasses ward, and the chance that ward does not break.
fn read_ward(env: &Env<'_>, cfg: &EvalConfig) -> (f64, f64) {
    let sum = |name: &str| env.db.sum(ModType::Base, &[name], cfg);
    let avoid_break = if flag(env, "Condition:WardNotBreak") {
        1.0
    } else {
        (sum("WardAvoidBreakChance") / 100.0).min(1.0)
    };
    (sum("WardBypass").clamp(0.0, 100.0), avoid_break)
}

/// Builds pool state and `<Type>TotalHitPool` (`CalcDefence.lua` lines 2289-2640, 3196-3236).
pub(super) fn build_pools(env: &Env<'_>, out: &mut Poe1CalcOutput) -> (PoolSpec, [f64; 5]) {
    let cfg = cfg();
    let life = out.stat("Life");
    let life_rec = life_recoverable(env, out);
    let prevented = env
        .db
        .sum(ModType::Base, &["LifeLossPrevented"], &cfg)
        .clamp(0.0, 100.0);
    let below_half = env
        .db
        .sum(ModType::Base, &["LifeLossBelowHalfPrevented"], &cfg)
        .clamp(0.0, 99.999);
    let portion = if env.config.flag("conditionLowLife") {
        1.0
    } else {
        (life * 0.5 / life_rec).min(1.0)
    };
    let prevented_total = prevented + (1.0 - prevented / 100.0) * below_half * portion;
    let life_hit_pool = calc_life_hit_pool(life_rec, life, prevented, below_half);
    out.set("LifeRecoverable", life_rec);
    if life_hit_pool.is_finite() {
        out.set("LifeHitPool", life_hit_pool);
    }

    let (es_bypass, min_bypass) = read_es_bypass(env, &cfg);
    let mana_unreserved = out.stat("ManaUnreserved").max(0.0);
    let es_cap = out.stat("EnergyShieldRecoveryCap");
    let eb_protects_mana = flag(env, "EnergyShieldProtectsMana");
    let input = MomPoolInput {
        life_hit_pool,
        es_bypass,
        min_bypass,
        mana_unreserved,
        es_cap,
        eb_protects_mana,
    };
    let (shared_mom, typed_mom, mom_hit_pools, shared_hit_pool) =
        compute_mom_pools(env, &cfg, &input);
    let (_, _, effective_life, shared_effective_life) = compute_mom_pools(
        env,
        &cfg,
        &MomPoolInput {
            life_hit_pool: life_rec,
            ..input
        },
    );
    let ward = out.stat("Ward").max(0.0);
    let (ward_bypass, ward_avoid_break) = read_ward(env, &cfg);
    let (shared_aegis, shared_ele_aegis, typed_aegis) = read_aegis(env, &cfg);
    let (shared_guard, shared_guard_rate, typed_guard, typed_guard_rate) = read_guard(env, &cfg);
    let spec = PoolSpec {
        life,
        life_unreserved: out.stat("LifeUnreserved").max(0.0),
        life_recoverable: life_rec,
        mana_unreserved,
        es_cap,
        ward,
        ward_bypass,
        ward_avoid_break,
        eb_protects_mana,
        prevented_life_loss: prevented,
        prevented_below_half: below_half,
        prevented_total,
        shared_mom,
        typed_mom,
        es_bypass,
        shared_aegis,
        shared_ele_aegis,
        typed_aegis,
        shared_guard,
        shared_guard_rate,
        typed_guard,
        typed_guard_rate,
        ally_pools: active_ally_pools(out),
        arctic_hits: out.stat("VaalArcticArmourLife"),
        arctic_mitigation: out.stat("VaalArcticArmourMitigation"),
    };
    let mut total_hit_pools = [0.0; 5];
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let pool = total_pool_for_type(i, kind, mom_hit_pools[i], &spec);
        total_hit_pools[i] = pool;
        if pool.is_finite() {
            out.set(&format!("{kind}TotalHitPool"), pool);
        }
    }
    let mom = MomPools {
        effective_life,
        shared_effective_life,
        hit_pools: mom_hit_pools,
        shared_hit_pool,
    };
    ehp_keys::record_pools(env, &spec, &mom, out);
    (spec, total_hit_pools)
}

/// Computes `takenHitFromDamage` (`CalcDefence.lua` lines 152-179).
pub(super) fn taken_hit_from_damage(
    raw_damage: f64,
    from_idx: usize,
    shift_table: &[[f64; 5]; 5],
    info: &[HitTypeInfo; 5],
    dr_max: f64,
) -> (f64, [f64; 5]) {
    let mut sum = 0.0;
    let mut damages = [0.0; 5];
    for (to_idx, convert_pct) in shift_table[from_idx].iter().enumerate() {
        let t = &info[to_idx];
        if *convert_pct > 0.0 || t.taken_flat != 0.0 {
            let converted = raw_damage * convert_pct / 100.0;
            let armour_dr = armour_reduction_f(t.eff_applied_armour, converted * t.resist_mult);
            let total_dr = (armour_dr + t.flat_dr_pct).min(dr_max);
            let dr_mult = 1.0 - (total_dr - t.overwhelm_pct).clamp(0.0, dr_max) / 100.0;
            let mit = t.resist_mult * dr_mult;
            let reduced =
                round((converted * mit + t.taken_flat).max(0.0) * t.after_reduction_taken_mult);
            sum += reduced;
            damages[to_idx] = reduced;
        }
    }
    (sum, damages)
}

/// `EnemyDamageMult` of a damage type: `calcLib.mod(enemyDB, nil, "Damage", ...)`
/// (`CalcDefence.lua:1770`).
pub(super) fn enemy_damage_mult(enemy_db: &dyn ModStore, kind: &str) -> f64 {
    enemy_converted_damage_mult(enemy_db, kind, kind)
}

pub(super) fn enemy_converted_damage_mult(
    enemy_db: &dyn ModStore,
    kind: &str,
    source: &str,
) -> f64 {
    let cfg = EvalConfig::default();
    let type_damage = format!("{kind}Damage");
    let source_damage = format!("{source}Damage");
    let mut names = vec!["Damage", type_damage.as_str()];
    if kind != source {
        names.push(source_damage.as_str());
    }
    if matches!(kind, "Fire" | "Cold" | "Lightning")
        || matches!(source, "Fire" | "Cold" | "Lightning")
    {
        names.push("ElementalDamage");
    }
    let inc = enemy_db.sum(ModType::Inc, &names, &cfg);
    (1.0 + inc / 100.0) * enemy_db.more(&names, &cfg)
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{Mod, ModDB};

    use super::*;

    #[test]
    fn delirium_adds_to_the_increased_enemy_damage_instead_of_multiplying() {
        let mut enemy_db = ModDB::new();
        enemy_db.add_mod(Mod::number("Damage", ModType::Inc, 30.0));
        enemy_db.add_mod(Mod::number("Damage", ModType::Inc, -10.0));
        assert!((enemy_damage_mult(&enemy_db, "Physical") - 1.2).abs() < 1e-9);
    }
}
