//! Evasion, damage reduction, maximum hit, and effective hit pool (`CalcDefence.lua`).

mod avoidance;
mod buffers;
mod damage_chance;
mod degen;
mod enemy_defaults;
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
use pob_data_gen::constants::Poe2Constants;

use self::avoidance::{deflection, evasion};
use self::damage_chance::configured_damage_chance;
pub(in crate::calc) use self::enemy_defaults::options as enemy_option_defaults;
pub(in crate::calc) use self::extra::emit_pre_defence_gear;
pub(super) use self::hitpool::life_recoverable as calculate_life_recoverable;
pub(super) use self::hitpool::reservations as calculate_reservations;
use self::life_loss::{HitTotals, record_life_loss, record_net_life};
pub(super) use self::misc::{apply_proximity_conditions, emit_misc_defence};
use self::pools::{
    PoolInfo, max_hit_for_type, mitigated_hits_to_die, number_of_hits_to_die, pools_info,
};
pub(super) use self::recovery::calculate as calculate_recovery;
use super::output::CalcOutput;
use super::setup::Env;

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
    // Armour removes all of a hit without damage (`calcs.armourReductionF`).
    if armour > 0.0 && raw <= 0.0 {
        return 100.0;
    }
    armour_reduction_fractional(armour, raw).round()
}

fn armour_reduction_fractional(armour: f64, raw: f64) -> f64 {
    if armour <= 0.0 || raw <= 0.0 {
        return 0.0;
    }
    armour / (armour + raw * ARMOUR_RATIO) * 100.0
}

/// Whether the enemy only deals damage over time, and has no hits.
fn damage_over_time(env: &Env) -> bool {
    env.config.text("enemyDamageType") == Some("DamageOverTime")
}

fn enemy_crit(env: &Env, configured_evade: f64, out: &mut CalcOutput) -> f64 {
    let c = cfg();
    let crit_extra_red = env
        .with_enemy()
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
                .unwrap_or(enemy_defaults::CRIT_CHANCE),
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
        .unwrap_or(enemy_defaults::CRIT_DAMAGE)
        + env.enemy_db.sum(ModType::Base, &["CritMultiplier"], &c);
    let crit_dmg_inc = 1.0
        + env
            .enemy_db
            .sum(ModType::Inc, &["CritMultiplier"], &hit_cfg)
            / 100.0;
    let enemy_crit_damage = (crit_dmg_base * crit_dmg_inc).max(0.0);
    let crit_effect =
        1.0 + crit_chance / 100.0 * (enemy_crit_damage / 100.0) * (1.0 - crit_extra_red / 100.0);
    if !damage_over_time(env) {
        out.set("EnemyCritChance", crit_chance);
        out.set("EnemyCritEffect", crit_effect);
    }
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
    /// Flat damage taken of the type.
    pub flat: f64,
}

impl Mitigation {
    /// Damage taken from `raw_damage` of the type (`calcs.takenHitFromDamage`).
    pub(super) fn damage_taken(self, raw_damage: f64) -> f64 {
        let total_reduct = (armour_reduction_fractional(self.applied_armour, raw_damage)
            + self.flat_reduction)
            .min(self.max_reduction);
        let dr = (total_reduct - self.overwhelm).clamp(0.0, self.max_reduction);
        let reduced = raw_damage * self.resist_mult * (1.0 - dr / 100.0);
        ((reduced + self.flat).max(0.0) * self.taken).round()
    }
}

fn enemy_damages(env: &Env, constants: &Poe2Constants) -> ([f64; TYPE_COUNT], f64) {
    let (defaults, default_pen) = enemy_defaults::damages(env, constants);
    let mut damages = defaults;
    for (damage, name) in damages.iter_mut().zip(TYPE_NAMES) {
        let configured = env.config.number(&format!("enemy{name}Damage"));
        *damage = configured.unwrap_or(*damage).max(0.0);
    }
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

/// Shares of each damage type taken as each type, as fractions and in percent
/// (`damageShiftTable`, `CalcDefence.lua:2357-2378`).
fn taken_as_matrix(
    env: &Env,
) -> (
    [[f64; TYPE_COUNT]; TYPE_COUNT],
    [[f64; TYPE_COUNT]; TYPE_COUNT],
) {
    let c = cfg();
    let mut matrix = [[0.0; TYPE_COUNT]; TYPE_COUNT];
    let mut percents = [[0.0; TYPE_COUNT]; TYPE_COUNT];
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
        percents[src] = matrix[src];
        percents[src][src] = 100.0 - total;
        for cell in &mut matrix[src] {
            *cell /= 100.0;
        }
        matrix[src][src] = 1.0 - total / 100.0;
    }
    (matrix, percents)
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
    let cap = env.misc.damage_reduction_cap;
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
        flat: taken::taken_flat(env, name),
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
    constants: &Poe2Constants,
    out: &mut CalcOutput,
    mut detail: Option<&mut StatBreakdown>,
) {
    let enemy_acc = enemy_accuracy(env, constants);
    let max_evade = env.game_constants.default_max_evade_chance_percent;
    let (configured_evade, configured_not_hit) =
        evasion(env, enemy_acc, max_evade, out, detail.as_deref_mut());
    let (deflect_multi, effective_deflect_multi) = deflection(env, enemy_acc, out);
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
    let (matrix, percents) = taken_as_matrix(env);
    let converted = convert_damage(&enemy_damage, &percents);
    if !damage_over_time(env) {
        taken::taken_damage_breakdown(out, &enemy_damage, &percents, &converted);
    }
    let mut mits = [Mitigation {
        applied_armour: 0.0,
        flat_reduction: 0.0,
        resist_mult: 1.0,
        taken: 1.0,
        max_reduction: 90.0,
        total_dr: 0.0,
        overwhelm: 0.0,
        flat: 0.0,
    }; TYPE_COUNT];
    for dst in 0..TYPE_COUNT {
        let m = mitigation_of(env, out, dst, converted[dst], overwhelm, deflect_multi);
        out.set(&format!("{}DamageReduction", TYPE_NAMES[dst]), m.total_dr);
        mits[dst] = m;
    }

    taken::taken_multipliers(env, out);
    taken::taken_hits(env, out, &converted, detail.as_deref_mut());
    for (mit, name) in mits.iter_mut().zip(TYPE_NAMES) {
        mit.taken = number(out, &format!("{name}AfterReductionTakenHitMulti"));
    }
    hitpool::calculate(env, out);
    misc::stun_avoid_chance(env, out, number(out, "totalTakenHit"));
    extra::emit_extra(env, out);
    let pools = &pools_info(env, out);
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
    degen::calculate(env, &damages, out);
}

fn enemy_accuracy(env: &Env, constants: &Poe2Constants) -> f64 {
    let table_acc = constants
        .monster_tables
        .accuracy
        .at_level(env.enemy_level)
        .round();
    let v = env.enemy_db.combine(&["Accuracy"], &cfg()).round();
    if v > 0.0 { v } else { table_acc }
}

/// Damage of each type after the conversion of damage taken as another type. Upstream divides by
/// 100 after each product, and adds the damage of the type itself first
/// (`CalcDefence.lua:2380-2401`).
fn convert_damage(
    enemy_damage: &[f64; TYPE_COUNT],
    percents: &[[f64; TYPE_COUNT]; TYPE_COUNT],
) -> [f64; TYPE_COUNT] {
    let mut converted: [f64; TYPE_COUNT] =
        std::array::from_fn(|idx| enemy_damage[idx] * percents[idx][idx] / 100.0);
    for (src, row) in percents.iter().enumerate() {
        for (dst, percent) in row.iter().enumerate().filter(|(dst, _)| *dst != src) {
            converted[dst] += enemy_damage[src] * percent / 100.0;
        }
    }
    converted
}

/// Writes the maximum hit taken of each type, and the second lowest hit.
fn record_maximum_hits(
    env: &Env,
    out: &mut CalcOutput,
    pools: &PoolInfo,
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
        } else {
            out.set_unbounded(&key, f64::INFINITY);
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
    pools: &PoolInfo,
    taken_hits: &[f64; TYPE_COUNT],
    chances: (f64, f64, f64),
) {
    let (configured_not_hit, effective_deflect_multi, total_damage) = chances;
    let dmg_hits = number_of_hits_to_die(env, out, pools, taken_hits);
    if dmg_hits.is_finite() {
        out.set("NumberOfDamagingHits", dmg_hits);
    }
    let dmg_info = configured_damage_chance(env, out, effective_deflect_multi);
    if !damage_over_time(env) {
        out.set("ConfiguredDamageChance", dmg_info.configured_damage_chance);
    }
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
    let total_hits = mitigated_hits / (1.0 - configured_not_hit / 100.0);
    let survival = total_hits * enemy_skill_time;
    out.set_unbounded("NumberOfMitigatedDamagingHits", mitigated_hits);
    out.set_unbounded("TotalNumberOfHits", total_hits);
    out.set_unbounded("TotalEHP", total_hits * total_damage);
    out.set_unbounded("EHPSurvivalTime", survival);
    if !damage_over_time(env) {
        damage_chance::record_breakdowns(env, out, &dmg_info, effective_deflect_multi);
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
    let base_ms = env
        .config
        .number("enemySpeed")
        .unwrap_or(enemy_defaults::SKILL_TIME);
    let speed_inc = env.enemy_db.sum(ModType::Inc, &["Speed"], &c);
    let chains_cap = env.misc.temporal_chains_effect_cap;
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

#[cfg(test)]
mod tests {
    use super::convert_damage;

    #[test]
    fn damage_taken_as_its_own_type_is_multiplied_and_divided_like_upstream() {
        // 972.211445 * 100 / 100 is the next float above 972.211445, which decides the hit count.
        let mut percents = [[0.0; 5]; 5];
        for (idx, row) in percents.iter_mut().enumerate() {
            row[idx] = 100.0;
        }
        percents[1] = [0.0, 50.0, 0.0, 50.0, 0.0];
        let converted = convert_damage(&[972.211_445, 100.0, 0.0, 10.0, 0.0], &percents);
        assert_eq!(converted, [972.211_445_000_000_1, 50.0, 0.0, 60.0, 0.0]);
    }
}
