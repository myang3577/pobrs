//! Recoup recovery from the damage taken in the hit simulation (`CalcDefence.lua:3442`).

use pob_core::mod_db::ModStore;

use super::{TYPE_COUNT, TYPE_NAMES, cfg, is_ele, number};
use crate::calc::breakdown::calcs::defence::recoup as breakdown;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

/// Resources that can have recoup, in upstream order.
const RESOURCES: [&str; 3] = ["Life", "Mana", "EnergyShield"];
/// Default seconds of a pseudo recoup.
const PSEUDO_SECONDS: f64 = 4.0;

/// Recovery of the damage that a resource recoups, per damage type and in total.
fn total_recoup(out: &CalcOutput, kind: &str, recoupable: &[f64; TYPE_COUNT]) -> f64 {
    let (all, elemental) = damage_totals(recoupable);
    let mut total = number(out, &format!("{kind}Recoup")) / 100.0 * all;
    let elemental_rate = number(out, &format!("Elemental{kind}Recoup"));
    if elemental_rate > 0.0 && elemental > 0.0 {
        total += elemental_rate / 100.0 * elemental;
    }
    for (damage, amount) in TYPE_NAMES.iter().zip(recoupable) {
        let rate = number(out, &format!("{damage}{kind}Recoup"));
        if rate > 0.0 && *amount > 0.0 {
            total += rate / 100.0 * amount;
        }
    }
    total
}

fn pseudo_seconds(out: &CalcOutput, kind: &str) -> f64 {
    out.number(&format!(
        "PhysicalDamageMitigated{kind}PseudoRecoupDuration"
    ))
    .unwrap_or(PSEUDO_SECONDS)
}

/// Pseudo recoup that the regeneration of an earlier resource recovers as `target` as well
/// (`<Source>RegenerationRecovers<Target>`). Returns the amount and the seconds. A later source
/// replaces an earlier one.
fn passed_on(env: &Env, out: &CalcOutput, raw: &[f64; 3], target: usize) -> Option<(f64, f64)> {
    let c = cfg();
    let to = RESOURCES[target];
    let blocked = env.db.flag(
        &[
            &format!("UnaffectedBy{to}Regen"),
            &format!("No{to}Regen"),
            &format!("CannotGain{to}"),
        ],
        &c,
    );
    if blocked {
        return None;
    }
    let mut found = None;
    for (index, from) in RESOURCES[..target].iter().enumerate() {
        if raw[index] != 0.0
            && env
                .db
                .flag(&[&format!("{from}RegenerationRecovers{to}")], &c)
        {
            let rate = number(out, &format!("{to}RecoveryRateMod"))
                / number(out, &format!("{from}RecoveryRateMod"));
            found = Some((raw[index] * rate, pseudo_seconds(out, from)));
        }
    }
    found
}

/// Writes the recoupable damage and the recoup recovery of every resource. `recoupable` is the
/// damage the hit simulation took per damage type. `hits` holds the mitigated hits to die and
/// the survival time, which can be infinite.
pub(super) fn record_recoup(
    env: &Env,
    out: &mut CalcOutput,
    recoupable: &[f64; TYPE_COUNT],
    hits: (f64, f64),
) {
    let (mitigated_hits, survival) = hits;
    for (damage, value) in TYPE_NAMES.iter().zip(recoupable) {
        out.set(&format!("{damage}RecoupableDamageTaken"), *value);
    }
    let physical_mitigated =
        mitigated_hits * (number(out, "PhysicalTakenDamage") - number(out, "PhysicalTakenHit"));
    let c = cfg();
    let raw: [f64; 3] = std::array::from_fn(|idx| {
        number(
            out,
            &format!("PhysicalDamageMitigated{}PseudoRecoup", RESOURCES[idx]),
        ) / 100.0
            * physical_mitigated
    });
    for (index, kind) in RESOURCES.iter().enumerate() {
        let time = if env
            .db
            .flag(&[&format!("4Second{kind}Recoup"), "4SecondRecoup"], &c)
        {
            4.0
        } else {
            8.0
        };
        let total = total_recoup(out, kind, recoupable);
        let pseudo_time = pseudo_seconds(out, kind);
        let pseudo = if env.db.flag(&[&format!("UnaffectedBy{kind}Regen")], &c) {
            0.0
        } else {
            raw[index]
        };
        let extra = passed_on(env, out, &raw, index);
        out.set(&format!("Total{kind}RecoupRecovery"), total);
        out.set(&format!("Total{kind}PseudoRecoup"), pseudo);
        let extra_of = |wait: f64| extra.map_or(0.0, |(amount, secs)| amount / (wait + secs));
        let max = total / time + pseudo / pseudo_time + extra_of(0.0);
        let avg =
            total / (survival + time) + pseudo / (survival + pseudo_time) + extra_of(survival);
        out.set(&format!("{kind}RecoupRecoveryMax"), max);
        out.set(&format!("{kind}RecoupRecoveryAvg"), avg);
        let recoup = breakdown::RecoupRecovery {
            resource: kind,
            damage: damage_totals(recoupable),
            rates: (
                number(out, &format!("{kind}Recoup")),
                number(out, &format!("Elemental{kind}Recoup")),
            ),
            by_type: TYPE_NAMES
                .iter()
                .zip(recoupable)
                .map(|(name, damage)| (*name, number(out, &format!("{name}{kind}Recoup")), *damage))
                .collect(),
            total,
            time,
            pseudo: (pseudo, pseudo_time),
            extra,
            survival,
            per_second: (max, avg),
        };
        if let Some(b) = out.breakdown() {
            breakdown::recoup_recovery(b, &recoup);
        }
    }
}

/// Recoupable damage of all types and of the elemental types.
fn damage_totals(recoupable: &[f64; TYPE_COUNT]) -> (f64, f64) {
    let all = recoupable.iter().sum();
    let elemental = (0..TYPE_COUNT)
        .filter(|idx| is_ele(*idx))
        .map(|idx| recoupable[idx])
        .sum();
    (all, elemental)
}
