//! Reservation, life hit pool, mind over matter, guard, aegis, and total pools
//! (`CalcDefence.lua:300-350`, `2860-3220`, `3860`).

use pob_core::mod_db::{ModStore, ModType, ModValue};

use super::{TYPE_NAMES, cfg, number};
use crate::calc::breakdown::calcs::defence::hit_pool as breakdown;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

/// Highest `LifeLossPrevented` and mind over matter shares in percent.
const PERCENT_CAP: f64 = 100.0;

fn sum(env: &Env, name: &str) -> f64 {
    env.db.sum(ModType::Base, &[name], &cfg())
}

fn flag(env: &Env, name: &str) -> bool {
    env.db.flag(&[name], &cfg())
}

/// `Max` of a stat, `0` when no modifier exists.
fn max_of(env: &Env, name: &str) -> f64 {
    env.db.max_val(&[name], &cfg()).unwrap_or(0.0)
}

/// Low and full life thresholds. Pool reservation is in `calc::reservation`.
pub(in crate::calc) fn reservations(env: &Env, out: &mut CalcOutput) {
    let low_life = sum(env, "LowLifePercentage");
    out.set(
        "LowLifePercentage",
        100.0
            * if low_life > 0.0 {
                low_life
            } else {
                env.misc.low_pool_threshold
            },
    );
    let full_life = sum(env, "FullLifePercentage");
    out.set(
        "FullLifePercentage",
        100.0 * if full_life > 0.0 { full_life } else { 1.0 },
    );
}

/// `calcLifeHitPoolWithLossPrevention`, returning infinity when prevention reaches 100%.
pub(super) fn life_hit_pool(
    life: f64,
    max_life: f64,
    prevented: f64,
    below_half_prevented: f64,
) -> f64 {
    let denom = 1.0 - prevented / 100.0;
    if denom <= 0.0 {
        return f64::INFINITY;
    }
    let half = max_life * 0.5;
    let below_denom = 1.0 - below_half_prevented / 100.0;
    let below = life.min(half);
    let below_pool = if below_denom > 0.0 {
        below / below_denom / denom
    } else if below > 0.0 {
        return f64::INFINITY;
    } else {
        0.0
    };
    (life - half).max(0.0) / denom + below_pool
}

/// Recoverable life (`CalcDefence.lua:2862-2875`). The low life config caps it at the low life
/// threshold, then Dissolution of the Flesh replaces it with the cancellable reservation.
pub(in crate::calc) fn life_recoverable(env: &Env, out: &mut CalcOutput) {
    let low_life = env.config.flag("conditionLowLife") == Some(true);
    set_life_recoverable(out, low_life, flag(env, "DamageInsteadReservesLife"));
}

fn set_life_recoverable(out: &mut CalcOutput, low_life: bool, damage_reserves_life: bool) {
    let unreserved = number(out, "LifeUnreserved");
    let life = number(out, "Life");
    let mut recoverable = unreserved;
    if low_life {
        recoverable = (life * number(out, "LowLifePercentage") / 100.0).min(unreserved);
        if recoverable < unreserved {
            out.set_flag("CappingLife", true);
        }
    }
    if damage_reserves_life {
        recoverable = number(out, "LifeCancellableReservation") / 100.0 * life;
    }
    out.set("LifeRecoverable", recoverable.max(1.0));
}

/// The life hit pool with life loss prevention (possibly infinite).
fn life_pools(env: &Env, out: &mut CalcOutput) -> f64 {
    let low = env.config.flag("conditionLowLife") == Some(true);
    let life = number(out, "Life");
    let recoverable = number(out, "LifeRecoverable");
    let prevented = sum(env, "LifeLossPrevented").min(PERCENT_CAP);
    let below_half = sum(env, "LifeLossBelowHalfPrevented");
    let prevented_below_half = (1.0 - prevented / 100.0) * below_half;
    out.set("preventedLifeLoss", prevented);
    out.set("preventedLifeLossBelowHalf", prevented_below_half);
    let portion = if low {
        1.0
    } else {
        (life * 0.5 / recoverable).min(1.0)
    };
    let total = prevented + prevented_below_half * portion;
    out.set("preventedLifeLossTotal", total);
    if let Some(b) = out.breakdown() {
        let parts = (prevented, below_half, prevented_below_half);
        breakdown::prevented_life_loss(b, parts, portion, total);
    }
    let hit_pool = life_hit_pool(recoverable, life, prevented, below_half);
    out.set("LifeHitPool", hit_pool);
    hit_pool
}

/// Energy shield bypass of each type, and the minimum over all types.
fn bypass(env: &Env, out: &mut CalcOutput) {
    let mut any = false;
    let mut minimum: f64 = 100.0;
    for name in TYPE_NAMES {
        let key = format!("{name}EnergyShieldBypass");
        let value = if flag(env, "UnblockedDamageDoesBypassES") {
            100.0
        } else {
            match env.db.override_val(&[&key], &cfg()) {
                Some(ModValue::Number(n)) => n,
                _ => sum(env, &key),
            }
        };
        any |= value != 0.0;
        let value = value.clamp(0.0, 100.0);
        minimum = minimum.min(value);
        out.set(&key, value);
    }
    out.set_flag("AnyBypass", any);
    out.set("MinimumBypass", minimum);
}

/// Effective life and hit pool when `share` percent of the damage is taken from mana first.
fn mana_protected(
    out: &CalcOutput,
    life_hit: f64,
    source: f64,
    hit_source: f64,
    share: f64,
) -> (f64, f64) {
    let recoverable = number(out, "LifeRecoverable");
    let fraction = share / 100.0;
    if share >= 100.0 {
        return (recoverable + source, life_hit + hit_source);
    }
    let protect = |pool: f64, source: f64| {
        let protected = source / fraction * (1.0 - fraction);
        (pool - protected).max(0.0) + pool.min(protected) / (1.0 - fraction)
    };
    (protect(recoverable, source), protect(life_hit, hit_source))
}

/// Mana, and the energy shield that protects it, as a source pool against a bypass fraction.
fn source_pools(
    env: &Env,
    out: &CalcOutput,
    life_hit: f64,
    bypass: f64,
    shared: bool,
) -> (f64, f64) {
    let mut pool = number(out, "ManaUnreserved").max(0.0);
    let mut hit = pool;
    if !(flag(env, "EnergyShieldProtectsMana") && bypass < 1.0) {
        return (pool, hit);
    }
    let cap = number(out, "EnergyShieldRecoveryCap");
    if bypass <= 0.0 {
        pool += cap;
        return (pool, pool);
    }
    let protected = if shared {
        (pool / bypass - pool).min(cap)
    } else {
        cap / (1.0 - bypass) * bypass
    };
    let life = number(out, "LifeRecoverable");
    let (base, base_hit) = (pool, hit);
    pool = (base - protected).max(-life) + (base + life).min(protected) / bypass;
    hit = (base_hit - protected).max(-life_hit) + (base_hit + life_hit).min(protected) / bypass;
    (pool, hit)
}

/// Mind over matter: shared and per type effective life and hit pools.
fn mind_over_matter(env: &Env, out: &mut CalcOutput, life_hit: f64) -> (bool, [f64; 5]) {
    let shared = sum(env, "DamageTakenFromManaBeforeLife").min(PERCENT_CAP);
    out.set("sharedMindOverMatter", shared);
    let mut only_shared = shared > 0.0;
    let mut any_specific = false;
    let shared_hit = if shared > 0.0 {
        let (source, hit_source) = source_pools(
            env,
            out,
            life_hit,
            number(out, "MinimumBypass") / 100.0,
            true,
        );
        let (life, hit) = mana_protected(out, life_hit, source, hit_source, shared);
        out.set("sharedManaEffectiveLife", life);
        out.set("sharedMoMHitPool", hit);
        let bypass = number(out, "MinimumBypass") / 100.0;
        mom_breakdown(
            env,
            out,
            "sharedMindOverMatter".to_owned(),
            (source, bypass),
            shared,
        );
        hit
    } else {
        out.set("sharedManaEffectiveLife", number(out, "LifeRecoverable"));
        out.set("sharedMoMHitPool", life_hit);
        life_hit
    };
    let mut mom_hits = [shared_hit; 5];
    for (idx, name) in TYPE_NAMES.iter().enumerate() {
        let mom =
            sum(env, &format!("{name}DamageTakenFromManaBeforeLife")).min(PERCENT_CAP - shared);
        out.set(&format!("{name}MindOverMatter"), mom);
        let bypass = number(out, &format!("{name}EnergyShieldBypass"));
        let (life, hit) = if mom > 0.0 || (bypass > number(out, "MinimumBypass") && shared > 0.0) {
            any_specific = true;
            only_shared = false;
            let (source, hit_source) = source_pools(env, out, life_hit, bypass / 100.0, false);
            let pools = mana_protected(out, life_hit, source, hit_source, mom + shared);
            out.set(&format!("{name}ManaEffectiveLife"), pools.0);
            let name = format!("{name}MindOverMatter");
            mom_breakdown(env, out, name, (source, bypass / 100.0), mom + shared);
            pools
        } else {
            (number(out, "sharedManaEffectiveLife"), shared_hit)
        };
        out.set(&format!("{name}ManaEffectiveLife"), life);
        out.set(&format!("{name}MoMHitPool"), hit);
        mom_hits[idx] = hit;
    }
    out.set_flag("OnlySharedMindOverMatter", only_shared);
    out.set_flag("AnySpecificMindOverMatter", any_specific);
    (any_specific, mom_hits)
}

/// Records the breakdown `name` of mind over matter that takes `share` percent of the damage from
/// `source`, which energy shield protects against the bypass fraction.
fn mom_breakdown(env: &Env, out: &mut CalcOutput, name: String, source: (f64, f64), share: f64) {
    let (source, bypass) = source;
    let effective_life = number(out, &name.replace("MindOverMatter", "ManaEffectiveLife"));
    if let Some(b) = out.breakdown() {
        let mom = breakdown::MindOverMatter {
            source,
            with_energy_shield: flag(env, "EnergyShieldProtectsMana") && bypass < 1.0,
            share,
            effective_life,
        };
        breakdown::mind_over_matter(b, name, &mom);
    }
}

/// Guard absorb rates and aegis values; returns whether a specific type has one.
fn guard_and_aegis(env: &Env, out: &mut CalcOutput) -> bool {
    let mut specific = false;
    let shared_rate = sum(env, "GuardAbsorbRate").min(PERCENT_CAP);
    out.set("sharedGuardAbsorbRate", shared_rate);
    if shared_rate > 0.0 {
        let limit = env.db.combine(&["GuardAbsorbLimit"], &cfg());
        out.set("sharedGuardAbsorb", limit);
        if let Some(b) = out.breakdown() {
            breakdown::absorb(b, "sharedGuardAbsorb", "guard", (limit, shared_rate));
        }
    }
    let mut any_guard = false;
    for name in TYPE_NAMES {
        let rate = sum(env, &format!("{name}GuardAbsorbRate")).min(PERCENT_CAP);
        out.set(&format!("{name}GuardAbsorbRate"), rate);
        if rate > 0.0 {
            specific = true;
            any_guard = true;
            let limit = env
                .db
                .combine(&[&format!("{name}GuardAbsorbLimit")], &cfg());
            out.set(&format!("{name}GuardAbsorb"), limit);
            if let Some(b) = out.breakdown() {
                breakdown::absorb(b, &format!("{name}GuardAbsorb"), "guard", (limit, rate));
            }
        }
    }
    out.set_flag("AnyGuard", any_guard);
    let shared = max_of(env, "AegisValue");
    let shared_elemental = max_of(env, "ElementalAegisValue");
    out.set("sharedAegis", shared);
    out.set("sharedElementalAegis", shared_elemental);
    let mut any_aegis = shared > 0.0 || shared_elemental > 0.0;
    specific |= shared_elemental > 0.0;
    for (idx, name) in TYPE_NAMES.iter().enumerate() {
        let value = max_of(env, &format!("{name}AegisValue"));
        if value > 0.0 {
            specific = true;
            any_aegis = true;
        }
        out.set(&format!("{name}Aegis"), value.max(0.0));
        if super::is_ele(idx) {
            out.set(
                &format!("{name}AegisDisplay"),
                value.max(0.0) + shared_elemental,
            );
        }
    }
    out.set_flag("AnyAegis", any_aegis);
    specific
}

/// Sets the percentage of hits that an ally takes before the player, and the life of the ally.
fn ally_pool(env: &Env, out: &mut CalcOutput, name: &str, percent: f64) {
    out.set(&format!("{name}AllyDamageMitigation"), percent);
    if percent != 0.0 {
        let key = format!("Total{name}Life");
        let configured = env
            .db
            .override_val(&[&key], &cfg())
            .and_then(|value| value.as_number());
        let life = configured.unwrap_or_else(|| sum(env, &key));
        out.set(&key, life);
        if let Some(b) = out.breakdown().filter(|_| configured.is_some()) {
            breakdown::ally_life_override(b, &key, life);
        }
    }
}

/// Damage that other sources take before the player.
fn mitigation_sources(env: &Env, out: &mut CalcOutput) {
    let frost_shield = (
        sum(env, "FrostGlobeHealth"),
        sum(env, "FrostGlobeDamageMitigation"),
    );
    out.set("FrostShieldLife", frost_shield.0);
    out.set("FrostShieldDamageMitigation", frost_shield.1);
    if let Some(b) = out.breakdown() {
        breakdown::absorb(b, "FrostShieldLife", "frost shield", frost_shield);
    }
    ally_pool(env, out, "Spectre", sum(env, "TakenFromSpectresBeforeYou"));
    let totem = sum(env, "TakenFromTotemsBeforeYou");
    ally_pool(env, out, "Totem", totem);
    out.set(
        "VaalRejuvenationTotemAllyDamageMitigation",
        sum(env, "takenFromVaalRejuvenationTotemsBeforeYou") + totem,
    );
    out.set(
        "RadianceSentinelAllyDamageMitigation",
        sum(env, "takenFromRadianceSentinelBeforeYou"),
    );
    let from_deflected = sum(env, "TakenFromCompanionBeforeYouFromDeflected");
    let from_hits = sum(env, "TakenFromCompanionBeforeYou");
    let deflect = out.number("DeflectChance").unwrap_or(0.0);
    let companion = from_hits + from_deflected * deflect / 100.0;
    ally_pool(env, out, "Companion", companion);
    if let Some(b) = out
        .breakdown()
        .filter(|_| companion != 0.0 && from_deflected != 0.0)
    {
        let parts = (from_hits, from_deflected);
        breakdown::companion_mitigation(b, parts, deflect, companion);
    }
    let soul_link = sum(env, "TakenFromParentESBeforeYou");
    out.set(
        "SoulLinkMitigation",
        if soul_link == 0.0 {
            sum(env, "TakenFromPartyMemberESBeforeYou")
        } else {
            soul_link
        },
    );
    out.set("VaalArcticArmourLife", sum(env, "VaalArcticArmourMaxHits"));
    let more = env
        .db
        .sum(ModType::More, &["VaalArcticArmourMitigation"], &cfg());
    out.set("VaalArcticArmourMitigation", (-more / 100.0).min(1.0));
}

/// Adds ward, aegis, and guard hit mitigation to `{name}TotalHitPool`.
fn add_hit_pool_buffers(
    out: &CalcOutput,
    name: &str,
    idx: usize,
    ward: f64,
    mut hit_pool: f64,
) -> f64 {
    hit_pool += ward;
    let ele_aegis = if super::is_ele(idx) {
        number(out, &format!("{name}AegisDisplay"))
    } else {
        0.0
    };
    hit_pool += number(out, &format!("{name}Aegis"))
        .max(number(out, "sharedAegis"))
        .max(ele_aegis);
    let guard_rate =
        number(out, "sharedGuardAbsorbRate") + number(out, &format!("{name}GuardAbsorbRate"));
    if guard_rate > 0.0 {
        let guard_absorb =
            number(out, "sharedGuardAbsorb") + number(out, &format!("{name}GuardAbsorb"));
        hit_pool = add_shared_buffer(hit_pool, guard_absorb, guard_rate);
    }
    for ally in ["Spectre", "Totem", "Companion"] {
        let life = number(out, &format!("Total{ally}Life"));
        if life > 0.0 {
            let rate = number(out, &format!("{ally}AllyDamageMitigation"));
            hit_pool = add_shared_buffer(hit_pool, life, rate);
        }
    }
    hit_pool
}

/// Adds a buffer that takes `rate` percent of each hit until it loses `absorb`
/// (`CalcDefence.lua:3642-3694`).
fn add_shared_buffer(hit_pool: f64, absorb: f64, rate: f64) -> f64 {
    if rate >= PERCENT_CAP {
        return hit_pool + absorb;
    }
    let frac = rate / 100.0;
    let protected = absorb / frac * (1.0 - frac);
    (hit_pool - protected).max(0.0) + hit_pool.min(protected) / (1.0 - frac)
}

/// Adds energy shield contribution to a life/MoM pool according to bypass and `EternalLife`.
fn pool_with_es(cap: f64, bypass: f64, divisor: f64, eternal_life: bool, base: f64) -> f64 {
    if bypass >= 1.0 {
        return base;
    }
    if eternal_life {
        return base + cap / (1.0 - bypass) / divisor;
    }
    if bypass > 0.0 {
        let protected = cap / (1.0 - bypass) * bypass / divisor;
        (base - protected).max(0.0) + base.min(protected) / bypass
    } else {
        base + cap / divisor
    }
}

/// Total pools against each type, and the effective pool against damage over time.
fn total_pools(env: &Env, out: &mut CalcOutput, mom_hits: &[f64; 5]) {
    let ward = if sum(env, "WardBypass") == 0.0 {
        number(out, "Ward")
    } else {
        0.0
    };
    let cap = number(out, "EnergyShieldRecoveryCap");
    let eternal_life = flag(env, "EternalLife");
    for (idx, name) in TYPE_NAMES.iter().enumerate() {
        let bypass = number(out, &format!("{name}EnergyShieldBypass")) / 100.0;
        let divisor = if *name == "Chaos" && !flag(env, "ChaosNotDoubleESDamage") {
            2.0
        } else {
            1.0
        };
        let base_pool = number(out, &format!("{name}ManaEffectiveLife"));
        let base_hit = mom_hits[idx];
        let before_ward = pool_with_es(cap, bypass, divisor, eternal_life, base_pool);
        let pool = before_ward + ward;
        let hit_pool = add_hit_pool_buffers(
            out,
            name,
            idx,
            ward,
            pool_with_es(cap, bypass, divisor, eternal_life, base_hit),
        );
        out.set(&format!("{name}TotalPool"), pool);
        out.set(&format!("{name}TotalHitPool"), hit_pool);
        let dot_mult = number(out, &format!("{name}TakenDotMult"));
        out.set_unbounded(&format!("{name}DotEHP"), pool / dot_mult);
        let life = number(out, "LifeRecoverable");
        if let Some(b) = out.breakdown() {
            let total_pool = breakdown::TotalPool {
                damage_type: name,
                life,
                mana_effective_life: base_pool,
                eternal_life: eternal_life.then_some(cap / divisor),
                chaos_double: divisor > 1.0,
                energy_shield: bypass < 1.0,
                before_ward,
                ward,
                total: pool,
            };
            breakdown::total_pool(b, &total_pool);
            breakdown::dot_ehp(b, name, (pool, dot_mult, pool / dot_mult));
        }
    }
}

/// Sets the pool outputs. Runs after the damage taken multipliers.
pub(in crate::calc) fn calculate(env: &Env, out: &mut CalcOutput) {
    let life_hit = life_pools(env, out);
    bypass(env, out);
    let (mom_specific, mom_hits) = mind_over_matter(env, out, life_hit);
    let specific = guard_and_aegis(env, out) || mom_specific;
    out.set_flag("ehpSectionAnySpecificTypes", specific);
    mitigation_sources(env, out);
    total_pools(env, out, &mom_hits);
}

#[cfg(test)]
mod tests {
    use super::set_life_recoverable;
    use crate::calc::output::CalcOutput;

    /// Outputs of 1000 life with `unreserved` unreserved life and a 35% low life threshold.
    fn life(unreserved: f64) -> CalcOutput {
        let mut out = CalcOutput::default();
        out.set("Life", 1000.0);
        out.set("LifeUnreserved", unreserved);
        out.set("LowLifePercentage", 35.0);
        out.set("LifeCancellableReservation", 80.0);
        out
    }

    #[test]
    fn low_life_caps_unreserved_life_above_the_threshold() {
        let mut out = life(1000.0);
        set_life_recoverable(&mut out, true, false);
        assert_eq!(out.number("LifeRecoverable"), Some(350.0));
        assert_eq!(out.flag("CappingLife"), Some(true));
    }

    #[test]
    fn reservation_at_or_below_the_threshold_does_not_cap() {
        for unreserved in [350.0, 200.0] {
            let mut out = life(unreserved);
            set_life_recoverable(&mut out, true, false);
            assert_eq!(out.number("LifeRecoverable"), Some(unreserved));
            assert_eq!(out.flag("CappingLife"), None, "{unreserved}");
        }
    }

    #[test]
    fn dissolution_of_the_flesh_replaces_the_capped_life() {
        // Upstream sets `CappingLife` before Dissolution of the Flesh replaces the value.
        let mut out = life(1000.0);
        set_life_recoverable(&mut out, true, true);
        assert_eq!(out.number("LifeRecoverable"), Some(800.0));
        assert_eq!(out.flag("CappingLife"), Some(true));
        let mut out = life(1000.0);
        set_life_recoverable(&mut out, false, true);
        assert_eq!(out.number("LifeRecoverable"), Some(800.0));
        assert_eq!(out.flag("CappingLife"), None);
    }
}
