//! Per-type hit stats, leech, and gain on hit and on kill (`CalcOffence.lua:4189-4560` and
//! `4905-4950`).

use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::super::skill_cfg::is_fake_hit;
use super::super::{CombinedHandStats, HandResult};
use crate::calc::damage::{TYPES, is_elemental};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;

const RESOURCES: [&str; 3] = ["Life", "EnergyShield", "Mana"];
/// Default `data.misc.LeechRateBase`.
const LEECH_RATE_BASE: f64 = 0.02;

/// Inputs of the hit stats of one skill.
pub(in crate::calc::offence) struct HitStatsInput<'a> {
    pub env: &'a Env<'a>,
    pub db: &'a dyn ModStore,
    pub setup: &'a SkillSetup,
    pub passes: &'a [HandResult],
    pub comb: &'a CombinedHandStats,
    pub is_attack: bool,
    pub combines_hits: bool,
    pub show_average: bool,
}

/// Leech and gain of one resource in one hand pass.
#[derive(Debug, Clone, Copy, Default)]
struct Gain {
    leech: f64,
    instant: f64,
    proportion: f64,
    duration: f64,
    instances: f64,
    instant_rate: f64,
    on_hit: f64,
    on_hit_rate: f64,
    on_kill: f64,
}

/// Whether the skill gets no leech from its own damage to the resource.
fn no_leech(inp: &HitStatsInput<'_>, cfg: &EvalConfig, resource: &str) -> bool {
    inp.db.flag(&[&format!("CannotLeech{resource}")], cfg)
        || inp
            .env
            .enemy_db
            .flag(&[&format!("CannotLeech{resource}FromSelf")], cfg)
        || inp.db.flag(&[&format!("CannotGain{resource}")], cfg)
}

/// `getBaseLeech`: leech percent of a damage type, including converted physical leech
/// (`CalcOffence.lua:481-512`).
fn base_leech(inp: &HitStatsInput<'_>, cfg: &EvalConfig, resource: &str, index: usize) -> f64 {
    let kind = TYPES[index];
    let blocked = inp.db.flag(
        &[&format!("Condition:No{resource}LeechFrom{kind}Damage")],
        cfg,
    ) || (is_elemental(index)
        && inp
            .db
            .flag(&[&format!("No{resource}LeechFromElementalDamage")], cfg));
    if blocked {
        return 0.0;
    }
    let generic = format!("Damage{resource}Leech");
    let typed = format!("{kind}Damage{resource}Leech");
    let elemental = format!("ElementalDamage{resource}Leech");
    let mut names = vec![generic.as_str(), typed.as_str()];
    if is_elemental(index) {
        names.push(elemental.as_str());
    }
    let convert_elem = is_elemental(index)
        && inp
            .db
            .flag(&[&format!("{resource}LeechBasedOnElementalDamage")], cfg);
    let convert_typed = index != 0
        && inp
            .db
            .flag(&[&format!("{resource}LeechBasedOn{kind}Damage")], cfg);
    let converted = if convert_elem || convert_typed {
        // Force `No{resource}LeechFromPhysicalDamage` to false when reading base physical leech.
        let mut temp_cfg = cfg.clone();
        temp_cfg
            .override_conditions
            .insert(format!("No{resource}LeechFromPhysicalDamage"), false);
        let phys_leech = format!("PhysicalDamage{resource}Leech");
        inp.db.sum(ModType::Base, &[&phys_leech], &temp_cfg)
    } else {
        0.0
    };
    inp.db.sum(ModType::Base, &names, cfg)
        + converted
        + inp
            .env
            .enemy_db
            .sum(ModType::Base, &[&format!("SelfDamage{resource}Leech")], cfg)
            / 100.0
}

fn is_ground_skill(setup: &SkillSetup) -> bool {
    ["mine", "trap", "totem"]
        .iter()
        .any(|flag| setup.skill_flags.contains(*flag))
}

/// Leech percent per resource (`Life`, `EnergyShield`, `Mana`) of a damage type.
fn type_leech(inp: &HitStatsInput<'_>, cfg: &EvalConfig, index: usize) -> [f64; 3] {
    if is_ground_skill(inp.setup) {
        return [
            inp.db.sum(ModType::Base, &["DamageLifeLeechToPlayer"], cfg),
            0.0,
            0.0,
        ];
    }
    let mut leech = RESOURCES.map(|resource| base_leech(inp, cfg, resource, index));
    if inp.db.flag(&["GhostReaver"], cfg) && !no_leech(inp, cfg, "Life") {
        leech[1] += leech[0];
        leech[0] = 0.0;
    }
    leech
}

/// Sums leech amounts from hit damage across all damage types for one pass.
fn damage_leech_totals(
    inp: &HitStatsInput<'_>,
    hand: &HandResult,
    cfg: &EvalConfig,
    crit: bool,
    blocked: [bool; 3],
) -> [f64; 3] {
    let mut total = [0.0; 3];
    for index in 0..TYPES.len() {
        if !hand.hits.can_deal[index] {
            continue;
        }
        let average = if crit {
            hand.hits.stored_crit_avg[index] * hand.hits.crit_mult[index]
        } else {
            hand.hits.stored_hit_avg[index] * hand.hits.normal_mult[index]
        };
        for (slot, percent) in type_leech(inp, cfg, index).into_iter().enumerate() {
            if percent > 0.0 && !blocked[slot] {
                total[slot] += average * percent / 100.0;
            }
        }
    }
    total
}

/// Leech of one hit pass (`pass == 1` is the critical strike pass), capped per instance.
fn pass_leech(
    inp: &HitStatsInput<'_>,
    hand: &HandResult,
    out: &CalcOutput,
    crit: bool,
) -> [f64; 3] {
    let mut cfg = hand.cfg.clone();
    cfg.conditions.insert("CriticalStrike".to_owned(), crit);
    let blocked = RESOURCES.map(|resource| no_leech(inp, &cfg, resource));
    let mut total = if cfg.flags.contains(ModFlags::HIT) {
        damage_leech_totals(inp, hand, &cfg, crit, blocked)
    } else {
        [0.0; 3]
    };
    total[0] += inp
        .setup
        .data
        .get("lifeLeechPerUse")
        .copied()
        .unwrap_or(0.0);
    total[2] += inp
        .setup
        .data
        .get("manaLeechPerUse")
        .copied()
        .unwrap_or(0.0);
    for (slot, resource) in RESOURCES.iter().enumerate() {
        total[slot] = total[slot].min(
            out.number(&format!("Max{resource}LeechInstance"))
                .unwrap_or(0.0),
        );
    }
    total
}

fn instant_proportion(inp: &HitStatsInput<'_>, cfg: &EvalConfig, resource: &str) -> f64 {
    inp.db
        .sum(ModType::Base, &[&format!("Instant{resource}Leech")], cfg)
        .clamp(0.0, 100.0)
        / 100.0
}

/// Gain on hit and on kill of the resources, zero for traps, mines, and totems.
fn on_hit_and_kill(inp: &HitStatsInput<'_>, cfg: &EvalConfig, slot: usize) -> (f64, f64) {
    let resource = RESOURCES[slot];
    if is_ground_skill(inp.setup) || inp.db.flag(&[&format!("CannotGain{resource}")], cfg) {
        return (0.0, 0.0);
    }
    let outside = resource == "Life" && inp.db.flag(&["CannotRecoverLifeOutsideLeech"], cfg);
    if outside {
        return (0.0, 0.0);
    }
    let on_hit = if is_fake_hit(cfg) {
        0.0
    } else {
        inp.db
            .sum(ModType::Base, &[&format!("{resource}OnHit")], cfg)
            + inp
                .env
                .enemy_db
                .sum(ModType::Base, &[&format!("Self{resource}OnHit")], cfg)
    };
    let on_kill = inp
        .db
        .sum(ModType::Base, &[&format!("{resource}OnKill")], cfg)
        .floor();
    (on_hit, on_kill)
}

fn pass_gains(inp: &HitStatsInput<'_>, hand: &HandResult, out: &CalcOutput) -> [Gain; 3] {
    let crit = hand.crit_chance / 100.0;
    let (crit_leech, hit_leech) = (
        pass_leech(inp, hand, out, true),
        pass_leech(inp, hand, out, false),
    );
    let hit_rate = hand.hit_chance / 100.0
        * inp.comb.hit_speed.unwrap_or(inp.comb.speed)
        * hand.dps_multiplier;
    let mut proportions = RESOURCES.map(|resource| instant_proportion(inp, &hand.cfg, resource));
    if inp.db.flag(&["ManaLeechRecoversEnergyShield"], &hand.cfg) {
        proportions[1] = (proportions[1] + proportions[2]).min(1.0);
    }
    let leech_rate_base = inp.env.misc("LeechRateBase", LEECH_RATE_BASE);
    let mut gains = [Gain::default(); 3];
    for (slot, resource) in RESOURCES.iter().enumerate() {
        let total = crit_leech[slot] * crit + hit_leech[slot] * (1.0 - crit);
        let proportion = proportions[slot];
        let gain = &mut gains[slot];
        gain.proportion = proportion;
        gain.instant = total * proportion;
        gain.leech = total * (1.0 - proportion);
        let pool = out.number(resource).unwrap_or(0.0);
        if pool != 0.0 && leech_rate_base > 0.0 {
            gain.duration = gain.leech / pool / leech_rate_base;
            gain.instances = gain.duration * hit_rate;
        }
        gain.instant_rate = gain.instant * hit_rate;
        (gain.on_hit, gain.on_kill) = on_hit_and_kill(inp, &hand.cfg, slot);
        gain.on_hit_rate = gain.on_hit * hit_rate;
    }
    gains
}

/// Combines a stat of the hand passes like `combineStat(stat, "DPS")`.
fn combine(inp: &HitStatsInput<'_>, gains: &[[Gain; 3]], slot: usize, f: fn(&Gain) -> f64) -> f64 {
    let sum: f64 = gains.iter().map(|g| f(&g[slot])).sum();
    if gains.len() == 2 && !inp.combines_hits {
        sum / 2.0
    } else {
        sum
    }
}

fn skill_mod(inp: &HitStatsInput<'_>, names: &[&str]) -> f64 {
    let cfg = &inp.passes[0].cfg;
    (1.0 + inp.db.sum(ModType::Inc, names, cfg) / 100.0) * inp.db.more(names, cfg)
}

/// Emits the leech rates of one resource from its combined instances (`CalcOffence.lua:4905`).
fn record_rates(inp: &HitStatsInput<'_>, out: &mut CalcOutput, slot: usize, g: &[Gain; 3]) {
    let cfg = &inp.passes[0].cfg;
    let mut rate = [0.0; 3];
    let mut per_hit = [0.0; 3];
    let mut instances = [g[0].instances, g[1].instances, g[2].instances];
    for (i, resource) in RESOURCES.iter().enumerate() {
        let pool = out.number(resource).unwrap_or(0.0);
        let base = pool * inp.env.misc("LeechRateBase", LEECH_RATE_BASE);
        let instance_rate = base * skill_mod(inp, &[&format!("{resource}LeechRate")]);
        out.set(&format!("{resource}LeechInstanceRate"), instance_rate);
        rate[i] = instances[i] * instance_rate;
        per_hit[i] = instance_rate;
    }
    if inp.db.flag(&["ImmortalAmbition"], cfg) {
        rate[1] += rate[0];
        per_hit[1] += per_hit[0];
        rate[0] = 0.0;
        per_hit[0] = 0.0;
    }
    if inp.db.flag(&["UnaffectedByNonInstantLifeLeech"], cfg) {
        rate[0] = 0.0;
        per_hit[0] = 0.0;
        instances[0] = 0.0;
    }
    let resource = RESOURCES[slot];
    let max_rate = out
        .number(&format!("Max{resource}LeechRate"))
        .unwrap_or(0.0);
    let recovery = out
        .number(&format!("{resource}RecoveryRateMod"))
        .unwrap_or(1.0);
    out.set(&format!("{resource}LeechInstances"), instances[slot]);
    let (instant, instant_rate, duration) =
        (g[slot].instant, g[slot].instant_rate, g[slot].duration);
    let leech_rate = instant_rate + rate[slot].min(max_rate) * recovery;
    let leech_per_hit = instant + per_hit[slot].min(max_rate) * duration * recovery;
    out.set(&format!("{resource}LeechRate"), leech_rate);
    out.set(&format!("{resource}LeechPerHit"), leech_per_hit);
    if inp.show_average {
        out.set(
            &format!("{resource}LeechGainPerHit"),
            leech_per_hit + g[slot].on_hit,
        );
    } else {
        out.set(
            &format!("{resource}LeechGainRate"),
            leech_rate + g[slot].on_hit_rate,
        );
    }
}

fn record_leech(inp: &HitStatsInput<'_>, out: &mut CalcOutput) {
    let gains: Vec<[Gain; 3]> = inp
        .passes
        .iter()
        .map(|hand| pass_gains(inp, hand, out))
        .collect();
    let mut combined = [Gain::default(); 3];
    for (slot, resource) in RESOURCES.iter().enumerate() {
        let c = &mut combined[slot];
        c.duration = combine(inp, &gains, slot, |g| g.duration);
        c.instances = combine(inp, &gains, slot, |g| g.instances);
        c.instant = combine(inp, &gains, slot, |g| g.instant);
        c.instant_rate = combine(inp, &gains, slot, |g| g.instant_rate);
        c.proportion = combine(inp, &gains, slot, |g| g.proportion);
        c.on_hit = combine(inp, &gains, slot, |g| g.on_hit);
        c.on_hit_rate = combine(inp, &gains, slot, |g| g.on_hit_rate);
        c.on_kill = combine(inp, &gains, slot, |g| g.on_kill);
        out.set(&format!("{resource}LeechDuration"), c.duration);
        out.set(&format!("{resource}LeechInstant"), c.instant);
        out.set(&format!("{resource}LeechInstantRate"), c.instant_rate);
        out.set(&format!("{resource}LeechInstantProportion"), c.proportion);
        out.set(&format!("{resource}OnHit"), c.on_hit);
        out.set(&format!("{resource}OnHitRate"), c.on_hit_rate);
        out.set(&format!("{resource}OnKill"), c.on_kill);
        if !inp.is_attack {
            out.set(&format!("{resource}Leech"), gains[0][slot].leech);
        }
    }
    for slot in 0..RESOURCES.len() {
        record_rates(inp, out, slot, &combined);
    }
}

/// Emits the stored and mitigated hit values of each damage type.
fn record_types(inp: &HitStatsInput<'_>, out: &mut CalcOutput) {
    for (index, kind) in TYPES.iter().enumerate() {
        let combined: f64 = inp
            .passes
            .iter()
            .map(|h| {
                h.hits.stored_crit_avg[index] * h.crit_chance / 100.0
                    + h.hits.stored_hit_avg[index] * (1.0 - h.crit_chance / 100.0)
            })
            .sum();
        let divisor = if inp.passes.len() == 2 && !inp.combines_hits {
            2.0
        } else {
            1.0
        };
        out.set(&format!("{kind}StoredCombinedAvg"), combined / divisor);
        if inp.is_attack {
            continue;
        }
        let hits = &inp.passes[0].hits;
        out.set(&format!("{kind}StoredHitMin"), hits.stored_hit_min[index]);
        out.set(&format!("{kind}StoredHitMax"), hits.stored_hit_max[index]);
        out.set(&format!("{kind}StoredHitAvg"), hits.stored_hit_avg[index]);
        out.set(&format!("{kind}StoredCritMin"), hits.stored_crit_min[index]);
        out.set(&format!("{kind}StoredCritMax"), hits.stored_crit_max[index]);
        out.set(&format!("{kind}StoredCritAvg"), hits.stored_crit_avg[index]);
        out.set(
            &format!("{kind}HitAverage"),
            hits.stored_hit_avg[index] * hits.normal_mult[index],
        );
        out.set(
            &format!("{kind}CritAverage"),
            hits.stored_crit_avg[index] * hits.crit_mult[index],
        );
    }
    if !inp.is_attack {
        let hits = &inp.passes[0].hits;
        let total = |values: &[f64; 5]| -> f64 {
            values
                .iter()
                .zip(&hits.normal_mult)
                .map(|(value, mult)| value * mult)
                .sum()
        };
        out.set("TotalMin", total(&hits.stored_hit_min));
        out.set("TotalMax", total(&hits.stored_hit_max));
    }
}

/// Emits the crit stats that upstream keeps next to the critical strike chance.
fn record_crit(inp: &HitStatsInput<'_>, out: &mut CalcOutput) {
    let count = if inp.passes.len() == 2 { 2.0 } else { 1.0 };
    let pre_effective = inp.passes.iter().map(|h| h.pre_effective_crit).sum::<f64>() / count;
    out.set("PreEffectiveCritChance", pre_effective);
    if inp
        .passes
        .iter()
        .all(|h| h.pre_effective_crit_multiplier.is_some())
    {
        let multiplier = inp
            .passes
            .iter()
            .filter_map(|h| h.pre_effective_crit_multiplier)
            .sum::<f64>()
            / count;
        out.set("PreEffectiveCritMultiplier", multiplier);
    }
    if inp.passes.iter().all(|h| h.crit_bifurcates.is_some()) {
        let bifurcates = inp
            .passes
            .iter()
            .filter_map(|h| h.crit_bifurcates)
            .sum::<f64>()
            / count;
        out.set("CritBifurcates", bifurcates);
    }
    out.set("DpsMultiplier", inp.comb.dps_multiplier);
    if !inp.is_attack {
        out.set("PreBifurcateCritChance", inp.passes[0].pre_bifurcate_crit);
    }
}

/// Emits per-type hit stats, leech, gain on hit and on kill, and crit companions.
pub(in crate::calc::offence) fn record(inp: &HitStatsInput<'_>, out: &mut CalcOutput) {
    record_types(inp, out);
    record_leech(inp, out);
    record_crit(inp, out);
}
