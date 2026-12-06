//! Evasion, damage reduction, maximum hit, and effective hit pool (`CalcDefence.lua`).

mod avoidance;
mod damage_chance;
mod extra;
mod hitpool;
mod life_loss;
mod misc;
mod pools;
mod recoup;
mod recovery;
mod reduce;
mod taken;

use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType, ModValue};
use pob_data_gen::constants::GameConstantsBundle;

use self::avoidance::{deflection, evasion};
use self::damage_chance::configured_damage_chance;
pub(in crate::calc) use self::extra::emit_pre_defence_gear;
pub(super) use self::hitpool::life_recoverable as calculate_life_recoverable;
pub(super) use self::hitpool::reservations as calculate_reservations;
use self::life_loss::{HitTotals, record_life_loss, record_net_life};
pub(super) use self::misc::{apply_proximity_conditions, emit_misc_defence};
use self::pools::{
    PoolInfo, max_hit_for_type, mitigated_hits_to_die, number_of_hits_to_die, pools_info,
};
pub(super) use self::recovery::{ES_RECHARGE_BASE, calculate as calculate_recovery};
use super::breakdown::defence as breakdown;
use super::output::CalcOutput;
use super::setup::Env;

/// Default enemy damage of the config placeholders when `monsterDamageTable` is absent.
const FALLBACK_ENEMY_DAMAGE: f64 = 965.0;
/// Default enemy chaos damage: 40% of the fallback main damage.
const FALLBACK_CHAOS_DAMAGE: f64 = 386.0;
/// Default enemy critical hit chance in percent.
const ENEMY_CRIT_CHANCE: f64 = 5.0;
/// Default enemy critical damage bonus in percent.
const ENEMY_CRIT_DAMAGE: f64 = 30.0;
/// Armour ratio of the armour formula (`data.misc.ArmourRatio`).
pub(super) const ARMOUR_RATIO: f64 = 10.0;
/// Number of incoming hit damage types in `[Physical, Lightning, Cold, Fire, Chaos]`.
pub(super) const TYPE_COUNT: usize = 5;

pub(super) const TYPE_NAMES: [&str; TYPE_COUNT] =
    ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

fn is_ele(index: usize) -> bool {
    (1..=3).contains(&index)
}

pub(super) fn cfg() -> EvalConfig {
    EvalConfig::default()
}

fn modifier(env: &Env, names: &[&str]) -> f64 {
    (1.0 + env.db.sum(ModType::Inc, names, &cfg()) / 100.0) * env.db.more(names, &cfg())
}

/// Configured `EHPUnluckyWorstOf`, snapped to the allowed list values 1, 2 and 4.
pub(super) fn unlucky_worst_of(env: &Env) -> f64 {
    match env.config.number("EHPUnluckyWorstOf").unwrap_or(1.0) {
        n if n >= 4.0 => 4.0,
        n if n >= 2.0 => 2.0,
        _ => 1.0,
    }
}

pub(super) fn number(out: &CalcOutput, name: &str) -> f64 {
    out.number(name).unwrap_or(0.0)
}

fn armour_reduction(armour: f64, raw: f64) -> f64 {
    armour_reduction_fractional(armour, raw).round()
}

fn armour_reduction_fractional(armour: f64, raw: f64) -> f64 {
    if armour <= 0.0 || raw <= 0.0 {
        return 0.0;
    }
    armour / (armour + raw * ARMOUR_RATIO) * 100.0
}

fn enemy_crit(env: &Env, configured_evade: f64, out: &mut CalcOutput) -> f64 {
    let c = cfg();
    let crit_extra_red = env
        .db
        .sum(ModType::Base, &["ReduceCritExtraDamage"], &c)
        .min(100.0);
    out.set("CritExtraDamageReduction", crit_extra_red);

    let mut crit_chance = if env.enemy_db.flag(&["NeverCrit"], &c) {
        0.0
    } else if env.enemy_db.flag(&["AlwaysCrit"], &c) {
        100.0
    } else {
        let base = match env.db.override_val(&["enemyCritChance"], &c) {
            Some(ModValue::Number(n)) => n,
            _ => env
                .config
                .number("enemyCritChance")
                .unwrap_or(ENEMY_CRIT_CHANCE),
        };
        let inc = 1.0
            + env.db.sum(ModType::Inc, &["EnemyCritChance"], &c) / 100.0
            + env.enemy_db.sum(ModType::Inc, &["CritChance"], &c) / 100.0;
        (base * inc * (1.0 - configured_evade / 100.0)).clamp(0.0, 100.0)
    };
    if env.db.flag(&["EnemyUnluckyCrit"], &c) {
        crit_chance = crit_chance / 100.0 * crit_chance;
    }

    let hit_cfg = EvalConfig {
        flags: ModFlags::HIT,
        ..EvalConfig::default()
    };
    let crit_dmg_base = env
        .config
        .number("enemyCritDamage")
        .unwrap_or(ENEMY_CRIT_DAMAGE)
        + env.enemy_db.sum(ModType::Base, &["CritMultiplier"], &c);
    let crit_dmg_inc = 1.0
        + (env
            .enemy_db
            .sum(ModType::Inc, &["CritMultiplier"], &hit_cfg)
            + env.db.sum(ModType::Inc, &["EnemyHitCritMultiplier"], &c))
            / 100.0;
    let enemy_crit_damage = (crit_dmg_base * crit_dmg_inc).max(0.0);
    let crit_effect =
        1.0 + crit_chance / 100.0 * (enemy_crit_damage / 100.0) * (1.0 - crit_extra_red / 100.0);
    out.set("EnemyCritChance", crit_chance);
    out.set("EnemyCritEffect", crit_effect);
    crit_effect
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Mitigation {
    pub applied_armour: f64,
    pub flat_reduction: f64,
    pub resist_mult: f64,
    pub taken: f64,
    pub max_reduction: f64,
    pub total_dr: f64,
    pub overwhelm: f64,
}

impl Mitigation {
    pub(super) fn mult_for_raw(self, raw_damage: f64) -> f64 {
        let total_reduct = (armour_reduction_fractional(self.applied_armour, raw_damage)
            + self.flat_reduction)
            .min(self.max_reduction);
        let dr = (total_reduct - self.overwhelm).clamp(0.0, self.max_reduction);
        self.resist_mult * (1.0 - dr / 100.0) * self.taken
    }
}

fn enemy_damages(env: &Env, constants: &GameConstantsBundle) -> ([f64; TYPE_COUNT], f64) {
    let boss = env.config.text("enemyIsBoss").unwrap_or("Pinnacle");
    let dps_mult = match boss {
        "None" => env.misc("normalEnemyDPSMult", 0.227_272_727_272_727_27),
        "Boss" => env.misc("stdBossDPSMult", 0.909_090_909_090_909_1),
        "Uber" => env.misc("uberBossDPSMult", 2.352_941_176_470_588_3),
        _ => env.misc("pinnacleBossDPSMult", 1.818_181_818_181_818_1),
    };
    let chaos_div = if boss == "Uber" { 4.0 } else { 2.5 };
    let (default_ele, default_chaos) = constants
        .monster_stat_at_level("monsterDamageTable", env.enemy_level)
        .map_or((FALLBACK_ENEMY_DAMAGE, FALLBACK_CHAOS_DAMAGE), |base| {
            let ele = (base * 1.5 * dps_mult).round();
            (ele, (ele / chaos_div).round())
        });
    let mut damages = [0.0; TYPE_COUNT];
    for (idx, name) in TYPE_NAMES.iter().enumerate() {
        let fallback = if idx == 4 { default_chaos } else { default_ele };
        damages[idx] = env
            .config
            .number(&format!("enemy{name}Damage"))
            .unwrap_or(fallback)
            .max(0.0);
    }
    let default_pen = match boss {
        "Pinnacle" => env.misc("pinnacleBossPen", 3.0),
        "Uber" => env.misc("uberBossPen", 8.0),
        _ => 0.0,
    };
    (damages, default_pen)
}

fn taken_as_share(env: &Env, c: &EvalConfig, s_name: &str, d_name: &str, ele: bool) -> f64 {
    let mut names = vec![
        format!("{s_name}DamageTakenAs{d_name}"),
        format!("{s_name}DamageFromHitsTakenAs{d_name}"),
    ];
    if ele {
        names.push(format!("ElementalDamageTakenAs{d_name}"));
        names.push(format!("ElementalDamageFromHitsTakenAs{d_name}"));
    }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    env.db.sum(ModType::Base, &refs, c).max(0.0)
}

fn taken_as_matrix(env: &Env) -> [[f64; TYPE_COUNT]; TYPE_COUNT] {
    let c = cfg();
    let mut matrix = [[0.0; TYPE_COUNT]; TYPE_COUNT];
    for (src, s_name) in TYPE_NAMES.iter().enumerate() {
        let mut total = 0.0;
        let ele = is_ele(src);
        for (dst, d_name) in TYPE_NAMES.iter().enumerate() {
            if src == dst {
                continue;
            }
            let share = taken_as_share(env, &c, s_name, d_name, ele);
            matrix[src][dst] = share;
            total += share;
        }
        if total > 100.0 {
            let scale = 100.0 / total;
            for cell in &mut matrix[src] {
                *cell *= scale;
            }
            total = 100.0;
        }
        for cell in &mut matrix[src] {
            *cell /= 100.0;
        }
        matrix[src][src] = 1.0 - total / 100.0;
    }
    matrix
}

fn resist_and_taken_mult(env: &Env, out: &CalcOutput, index: usize) -> (f64, f64) {
    let name = TYPE_NAMES[index];
    let elemental = is_ele(index);
    let resist_mult = taken::resist_multiplier(env, out, name);
    let mut names = vec![
        "DamageTaken".to_owned(),
        format!("{name}DamageTaken"),
        "DamageTakenWhenHit".to_owned(),
        format!("{name}DamageTakenWhenHit"),
    ];
    if elemental {
        names.push("ElementalDamageTaken".to_owned());
        names.push("ElementalDamageTakenWhenHit".to_owned());
    }
    let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
    (resist_mult, modifier(env, &name_refs).max(0.0))
}

fn mitigation_of(
    env: &Env,
    out: &CalcOutput,
    index: usize,
    incoming: f64,
    overwhelm: f64,
    deflect_multi: f64,
) -> Mitigation {
    let c = cfg();
    let name = TYPE_NAMES[index];
    let applied_armour = taken::applied_defence(env, out, index);
    let cap = env.misc("DamageReductionCap", 90.0);
    let global_max = env.db.max_val(&["DamageReductionMax"], &c).unwrap_or(cap);
    let max_reduction = env
        .db
        .max_val(&[&format!("{name}DamageReductionMax")], &c)
        .unwrap_or(cap)
        .min(global_max)
        .clamp(0.0, 90.0);
    let mut flat_names = vec![format!("{name}DamageReduction")];
    if is_ele(index) {
        flat_names.push("ElementalDamageReduction".to_owned());
    }
    let flat_refs: Vec<&str> = flat_names.iter().map(String::as_str).collect();
    let ignore_dr = env
        .db
        .flag(&[&format!("SelfIgnoreBase{name}DamageReduction")], &c);
    let flat_reduction = if ignore_dr {
        0.0
    } else {
        env.db
            .sum(ModType::Base, &flat_refs, &c)
            .clamp(0.0, max_reduction)
    };
    let ovw = if index == 0 { overwhelm } else { 0.0 };
    let armour_dr = armour_reduction(applied_armour, incoming).min(max_reduction);
    let total_dr = if ignore_dr {
        0.0
    } else {
        ((armour_dr + flat_reduction).min(max_reduction) - ovw).clamp(0.0, max_reduction)
    };
    let (resist_mult, taken) = resist_and_taken_mult(env, out, index);
    Mitigation {
        applied_armour,
        flat_reduction,
        resist_mult,
        taken: taken * deflect_multi,
        max_reduction,
        total_dr,
        overwhelm: ovw,
    }
}

fn enemy_damage_mult(env: &Env, idx: usize) -> f64 {
    let c = cfg();
    let name = TYPE_NAMES[idx];
    let mut names = vec!["Damage".to_owned(), format!("{name}Damage")];
    if is_ele(idx) {
        names.push("ElementalDamage".to_owned());
    }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    ((1.0 + env.enemy_db.sum(ModType::Inc, &refs, &c) / 100.0) * env.enemy_db.more(&refs, &c))
        .max(0.0)
}

/// Sets damage reduction, maximum hit, and effective hit pool.
pub(super) fn calculate(
    env: &Env,
    constants: &GameConstantsBundle,
    out: &mut CalcOutput,
    mut detail: Option<&mut StatBreakdown>,
) {
    let enemy_acc = enemy_accuracy(env, constants);
    let max_evade = constants
        .game_constants
        .get("DefaultMaxEvadeChancePercent")
        .copied()
        .unwrap_or(95.0);
    let (configured_evade, configured_not_hit) =
        evasion(env, enemy_acc, max_evade, out, detail.as_deref_mut());
    let (deflect_multi, effective_deflect_multi) = deflection(env, enemy_acc, constants, out);
    let crit_effect = enemy_crit(env, configured_evade, out);

    let (damages, default_pen) = enemy_damages(env, constants);
    let enemy_dmg_mult: [f64; TYPE_COUNT] = std::array::from_fn(|idx| enemy_damage_mult(env, idx));
    let overwhelm = taken::enemy_overwhelm(env, 0);
    let enemy_input = taken::EnemyInput {
        damages,
        default_pen,
        crit_effect,
        damage_mult: enemy_dmg_mult,
    };
    let enemy_damage = taken::enemy_damage(env, &enemy_input, out);
    let matrix = taken_as_matrix(env);
    let converted = convert_damage(&enemy_damage, &matrix);
    let mut mits = [Mitigation {
        applied_armour: 0.0,
        flat_reduction: 0.0,
        resist_mult: 1.0,
        taken: 1.0,
        max_reduction: 90.0,
        total_dr: 0.0,
        overwhelm: 0.0,
    }; TYPE_COUNT];
    for dst in 0..TYPE_COUNT {
        let m = mitigation_of(env, out, dst, converted[dst], overwhelm, deflect_multi);
        out.set(&format!("{}DamageReduction", TYPE_NAMES[dst]), m.total_dr);
        mits[dst] = m;
    }

    if let Some(b) = detail
        .as_deref_mut()
        .filter(|b| b.stat_key == "PhysicalDamageReduction")
    {
        let m = mits[0];
        let armour_dr = armour_reduction(m.applied_armour, converted[0]).min(m.max_reduction);
        breakdown::capture_physical_reduction(
            b,
            env,
            (
                m.applied_armour,
                converted[0],
                armour_dr,
                m.flat_reduction,
                m.overwhelm,
                m.max_reduction,
            ),
        );
    }
    taken::taken_multipliers(env, out);
    taken::taken_hits(env, out, &converted);
    hitpool::calculate(env, out);
    misc::stun_avoid_chance(env, out, number(out, "totalTakenHit"));
    extra::emit_extra(env, out);
    let pools = pools_info(env, out);
    record_maximum_hits(env, out, pools, &mits, &matrix, &enemy_dmg_mult, detail);

    let taken_hits: [f64; TYPE_COUNT] =
        std::array::from_fn(|idx| number(out, &format!("{}TakenHit", TYPE_NAMES[idx])));
    let total_damage = number(out, "totalEnemyDamageIn");
    record_ehp(
        env,
        out,
        pools,
        &taken_hits,
        (configured_not_hit, effective_deflect_multi, total_damage),
    );
}

fn enemy_accuracy(env: &Env, constants: &GameConstantsBundle) -> f64 {
    let table_acc = constants
        .monster_stat_at_level("monsterAccuracyTable", env.enemy_level)
        .unwrap_or(0.0)
        .round();
    let v = env.enemy_db.combine(&["Accuracy"], &cfg());
    if v > 0.0 { v } else { table_acc }
}

/// Damage of each type after the conversion of damage taken as another type.
fn convert_damage(
    enemy_damage: &[f64; TYPE_COUNT],
    matrix: &[[f64; TYPE_COUNT]; TYPE_COUNT],
) -> [f64; TYPE_COUNT] {
    let mut converted = [0.0; TYPE_COUNT];
    for (src, row) in matrix.iter().enumerate() {
        for (dst, share) in row.iter().enumerate() {
            converted[dst] += enemy_damage[src] * share;
        }
    }
    converted
}

/// Writes the maximum hit taken of each type, and the second lowest hit.
fn record_maximum_hits(
    env: &Env,
    out: &mut CalcOutput,
    pools: PoolInfo,
    mits: &[Mitigation; TYPE_COUNT],
    matrix: &[[f64; TYPE_COUNT]; TYPE_COUNT],
    enemy_dmg_mult: &[f64; TYPE_COUNT],
    mut detail: Option<&mut StatBreakdown>,
) {
    let mut min_hit = f64::INFINITY;
    let mut second_min_hit = f64::INFINITY;
    for src in 0..TYPE_COUNT {
        let key = format!("{}MaximumHitTaken", TYPE_NAMES[src]);
        let b = detail.as_deref_mut().filter(|b| b.stat_key == key);
        if let Some(mh) = max_hit_for_type(
            env,
            out,
            pools,
            mits,
            &matrix[src],
            (src, enemy_dmg_mult[src]),
            b,
        ) {
            out.set(&key, mh);
            if mh < min_hit {
                second_min_hit = min_hit;
                min_hit = mh;
            } else if mh < second_min_hit {
                second_min_hit = mh;
            }
        }
    }
    if second_min_hit.is_finite() {
        out.set("SecondMinimalMaximumHitTaken", second_min_hit);
    }
}

/// Writes the hits to die and the effective hit points. `chances` holds the configured not hit
/// chance, the effective deflection multiplier, and the total enemy damage.
fn record_ehp(
    env: &Env,
    out: &mut CalcOutput,
    pools: PoolInfo,
    taken_hits: &[f64; TYPE_COUNT],
    chances: (f64, f64, f64),
) {
    let (configured_not_hit, effective_deflect_multi, total_damage) = chances;
    let dmg_hits = number_of_hits_to_die(env, out, pools, taken_hits);
    if dmg_hits.is_finite() {
        out.set("NumberOfDamagingHits", dmg_hits);
    }
    let dmg_info = configured_damage_chance(env, out, effective_deflect_multi);
    out.set("ConfiguredDamageChance", dmg_info.configured_damage_chance);
    let mitigated_taken: [f64; TYPE_COUNT] =
        std::array::from_fn(|i| taken_hits[i] * dmg_info.per_type_mult[i]);
    let track_recoup = number(out, "anyRecoup") > 0.0;
    let mut totals = HitTotals::default();
    let tracking = (track_recoup || pools.life_loss.is_some()).then_some(&mut totals);
    let mitigated_hits = mitigated_hits_to_die(
        env,
        out,
        pools,
        &mitigated_taken,
        dmg_info.gain_on_hit,
        tracking,
    );
    let enemy_skill_time = enemy_skill_time(env);
    out.set("enemySkillTime", enemy_skill_time);
    // Upstream computes these without a finite check. Infinite values are not stored.
    let total_hits = mitigated_hits / (1.0 - configured_not_hit / 100.0);
    let survival = total_hits * enemy_skill_time;
    if mitigated_hits.is_finite() && configured_not_hit < 100.0 {
        let ehp = total_hits * total_damage;
        out.set("NumberOfMitigatedDamagingHits", mitigated_hits);
        if total_hits.is_finite() && ehp.is_finite() {
            out.set("TotalNumberOfHits", total_hits);
            out.set("TotalEHP", ehp);
            out.set("EHPSurvivalTime", survival);
        }
    }
    if pools.life_loss.is_some() {
        record_life_loss(env, out, totals.life_loss, survival);
    }
    if track_recoup {
        recoup::record_recoup(env, out, &totals.recoupable, (mitigated_hits, survival));
    }
    record_net_life(out);
}

fn enemy_skill_time(env: &Env) -> f64 {
    let c = cfg();
    let base_ms = env.config.number("enemySpeed").unwrap_or(700.0);
    let speed_inc = env.enemy_db.sum(ModType::Inc, &["Speed"], &c);
    let chains_cap = env.misc("TemporalChainsEffectCap", 75.0);
    let unaffected = env.enemy_db.flag(&["UnaffectedBySlows"], &c);
    let inc_of = |name: &str| {
        if unaffected {
            env.enemy_db
                .tabulate(Some(ModType::Inc), &[name], &c)
                .iter()
                .filter_map(|e| e.value.as_number())
                .filter(|v| *v > 0.0)
                .sum()
        } else {
            env.enemy_db.sum(ModType::Inc, &[name], &c)
        }
    };
    let mut action_speed = 1.0
        + (inc_of("TemporalChainsActionSpeed").max(-chains_cap) + inc_of("ActionSpeed")) / 100.0;
    let min_as = env
        .enemy_db
        .max_val(&["MinimumActionSpeed"], &c)
        .unwrap_or(0.0);
    action_speed = action_speed.max(min_as / 100.0);
    if let Some(max_red) = env.enemy_db.max_val(&["MaximumActionSpeedReduction"], &c) {
        action_speed = action_speed.min((100.0 - max_red) / 100.0);
    }
    let time = (base_ms / (1.0 + speed_inc / 100.0).max(1e-6)) / 1000.0;
    // An enemy without action speed never acts, so the survival time is infinite.
    time / action_speed
}
