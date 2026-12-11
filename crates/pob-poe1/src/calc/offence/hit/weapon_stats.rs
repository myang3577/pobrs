//! Outputs of each weapon of an attack (upstream `output.MainHand` and `output.OffHand`).

use super::super::skill::MainSkill;
use super::hands::Passes;
use crate::calc::output::Poe1CalcOutput;

const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

/// Stats of a weapon that the output of an attack has too, combined.
const COMBINED_STATS: &[&str] = &[
    "Accuracy",
    "AccuracyHitChance",
    "AverageDamage",
    "AverageHit",
    "CritChance",
    "CritMultiplier",
    "EnemyStunDuration",
    "EnemyStunThresholdMod",
    "HitChance",
    "ImpaleChance",
    "ImpaleModifier",
    "ImpaleStoredDamage",
    "KnockbackChance",
    "KnockbackDistance",
    "Speed",
    "enemyBlockChance",
];

/// Stats that an attack has for its weapons only.
fn weapon_stats() -> impl Iterator<Item = String> {
    ["TotalMin", "TotalMax"]
        .into_iter()
        .map(str::to_owned)
        .chain(
            DAMAGE_TYPES
                .iter()
                .flat_map(|kind| ["Min", "Max", "EffMult"].map(|stat| format!("{kind}{stat}"))),
        )
}

/// Records the stats of each weapon of an attack in `out`. A single weapon has the stats of the
/// attack.
pub(in crate::calc::offence) fn record(
    skill: &MainSkill<'_>,
    passes: &Passes<'_, '_>,
    out: &mut Poe1CalcOutput,
) {
    if !skill.is_attack() {
        return;
    }
    let single = out.clone();
    match &passes.hands {
        Some((main, off)) => record_weapons(&[("MainHand", main), ("OffHand", &off.out)], out),
        None if skill.has_flag("shieldAttack") => record_weapons(&[("OffHand", &single)], out),
        None => record_weapons(&[("MainHand", &single)], out),
    }
}

/// A weapon is its output name and the output of its hit pass. A stat that the hit pass lacks is
/// the one of the attack.
fn record_weapons(weapons: &[(&str, &Poe1CalcOutput)], out: &mut Poe1CalcOutput) {
    let mut recorded = Vec::new();
    for (name, hit) in weapons {
        for stat in COMBINED_STATS {
            let value = hit.stats.get(*stat).or_else(|| out.stats.get(*stat));
            recorded.extend(value.map(|&value| (format!("{name}.{stat}"), value)));
        }
        for stat in weapon_stats() {
            let value = hit.stats.get(&stat);
            recorded.extend(value.map(|&value| (format!("{name}.{stat}"), value)));
        }
        let crit = hit.stat("CritChance") / 100.0;
        let effect = 1.0 - crit + crit * hit.stat("CritMultiplier");
        recorded.push((format!("{name}.CritEffect"), effect));
    }
    for stat in weapon_stats() {
        out.stats.remove(&stat);
    }
    out.stats.extend(recorded);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_weapon_has_its_own_stats() {
        let mut main = Poe1CalcOutput::default();
        main.set("Speed", 2.0);
        main.set("TotalMin", 10.0);
        let mut off = Poe1CalcOutput::default();
        off.set("Speed", 4.0);
        let mut out = Poe1CalcOutput::default();
        out.set("Speed", 3.0);
        out.set("TotalMin", 10.0);
        out.set("EnemyStunDuration", 0.35);
        record_weapons(&[("MainHand", &main), ("OffHand", &off)], &mut out);
        assert_eq!(out.stat("MainHand.Speed"), 2.0);
        assert_eq!(out.stat("OffHand.Speed"), 4.0);
        assert_eq!(out.stat("Speed"), 3.0);
        assert_eq!(out.stat("MainHand.TotalMin"), 10.0);
        assert_eq!(out.stat("OffHand.EnemyStunDuration"), 0.35);
        assert!(!out.stats.contains_key("TotalMin"));
    }
}
