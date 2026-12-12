//! Outputs of each weapon of an attack (upstream `output.MainHand` and `output.OffHand`).

use super::super::skill::MainSkill;
use super::hands::Passes;
use crate::calc::output::Poe1CalcOutput;

const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

const AILMENTS: [&str; 9] = [
    "Bleed", "Poison", "Ignite", "Chill", "Freeze", "Shock", "Scorch", "Brittle", "Sap",
];

/// Stats of a weapon that the output of an attack has too, combined.
const COMBINED_STATS: &[&str] = &[
    "AccuracyHitChance",
    "AverageDamage",
    "AverageHit",
    "CritChance",
    "CritMultiplier",
    "HitChance",
    "ImpaleChance",
    "ImpaleModifier",
    "ImpaleStoredDamage",
    "Speed",
    "enemyBlockChance",
];

/// Stats that an attack has for its weapons only.
const WEAPON_STATS: [&str; 11] = [
    "Accuracy",
    "CritEffect",
    "DoubleDamageChance",
    "DoubleDamageEffect",
    "EnemyStunDuration",
    "EnemyStunThresholdMod",
    "ImpaleChanceOnCrit",
    "KnockbackChance",
    "KnockbackDistance",
    "PvpAverageHit",
    "ScaledDamageEffect",
];

/// Stats of each damage type that an attack has for its weapons only.
const TYPE_STATS: [&str; 4] = ["MinBase", "MaxBase", "HitAverage", "CritAverage"];

/// Stats of each ailment that an attack has for its weapons only.
const AILMENT_STATS: [&str; 2] = ["ChanceOnHit", "ChanceOnCrit"];

/// Ailments with source damage, which an attack has for its weapons only
/// (`calcAilmentSourceDamage`).
const DAMAGING_AILMENTS: [&str; 3] = ["Bleed", "Poison", "Ignite"];

/// The total and the damage types of the source damage of an ailment.
const SOURCE_KINDS: [&str; 6] = ["Total", "Physical", "Lightning", "Cold", "Fire", "Chaos"];

/// Whether an attack has the stat `name` for its weapons only.
fn is_weapon_stat(name: &str) -> bool {
    let is_of = |kinds: &[&str], stats: &[&str]| {
        let rest = kinds.iter().find_map(|kind| name.strip_prefix(kind));
        rest.is_some_and(|stat| stats.contains(&stat))
    };
    // `BleedPhysicalMin`, `IgniteDotMulti`, or `CritIgniteDotMulti`.
    let without_crit = name.strip_prefix("Crit").unwrap_or(name);
    let source = DAMAGING_AILMENTS
        .iter()
        .find_map(|ailment| without_crit.strip_prefix(ailment));
    let is_source = source.is_some_and(|rest| {
        rest == "DotMulti"
            || SOURCE_KINDS.iter().any(|kind| {
                rest.strip_prefix(kind)
                    .is_some_and(|stat| ["Min", "Max"].contains(&stat))
            })
    });
    WEAPON_STATS.contains(&name)
        || is_of(&DAMAGE_TYPES, &TYPE_STATS)
        || is_of(&AILMENTS, &AILMENT_STATS)
        || is_source
}

/// Stats of the damage that the other stages of an attack do not read.
fn damage_stats() -> impl Iterator<Item = String> {
    ["TotalMin", "TotalMax"]
        .into_iter()
        .map(str::to_owned)
        .chain(
            DAMAGE_TYPES
                .iter()
                .flat_map(|kind| ["Min", "Max", "EffMult"].map(|stat| format!("{kind}{stat}"))),
        )
}

/// Records the stats that an attack has for the weapon `name` only.
pub(in crate::calc::offence) fn record_own(
    name: &str,
    hit: &Poe1CalcOutput,
    out: &mut Poe1CalcOutput,
) {
    let own = hit.stats.iter().filter(|(stat, _)| is_weapon_stat(stat));
    out.stats
        .extend(own.map(|(stat, value)| (format!("{name}.{stat}"), *value)));
}

/// Removes the stats that an attack has for its weapons only from the stats of the attack. The
/// weapons of a dual wielded attack have them already.
pub(in crate::calc::offence) fn keep_for_weapons(
    skill: &MainSkill<'_>,
    both_weapons: bool,
    out: &mut Poe1CalcOutput,
) {
    if !skill.is_attack() {
        return;
    }
    if !both_weapons {
        let attack = out.clone();
        record_own(single_weapon(skill), &attack, out);
    }
    out.stats.retain(|stat, _| !is_weapon_stat(stat));
}

/// Output name of the weapon of an attack with one weapon.
fn single_weapon(skill: &MainSkill<'_>) -> &'static str {
    if skill.has_flag("shieldAttack") {
        "OffHand"
    } else {
        "MainHand"
    }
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
        None => record_weapons(&[(single_weapon(skill), &single)], out),
    }
}

/// A weapon is its output name and the output of its hit pass. A stat that the hit pass lacks is
/// the one of the attack.
fn record_weapons(weapons: &[(&str, &Poe1CalcOutput)], out: &mut Poe1CalcOutput) {
    let mut recorded = Vec::new();
    for (name, hit) in weapons {
        for stat in ["PvpAverageDamage", "PvpTotalDPS"] {
            recorded.extend(
                hit.stats
                    .get(stat)
                    .map(|&value| (format!("{name}.{stat}"), value)),
            );
        }
        for stat in COMBINED_STATS {
            let value = hit.stats.get(*stat).or_else(|| out.stats.get(*stat));
            recorded.extend(value.map(|&value| (format!("{name}.{stat}"), value)));
        }
        for stat in damage_stats() {
            let value = hit.stats.get(&stat);
            recorded.extend(value.map(|&value| (format!("{name}.{stat}"), value)));
        }
    }
    for stat in damage_stats() {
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
        out.set("HitChance", 90.0);
        record_weapons(&[("MainHand", &main), ("OffHand", &off)], &mut out);
        assert_eq!(out.stat("MainHand.Speed"), 2.0);
        assert_eq!(out.stat("OffHand.Speed"), 4.0);
        assert_eq!(out.stat("Speed"), 3.0);
        assert_eq!(out.stat("MainHand.TotalMin"), 10.0);
        assert_eq!(out.stat("OffHand.HitChance"), 90.0);
        assert!(!out.stats.contains_key("TotalMin"));
    }

    #[test]
    fn stats_of_the_hits_are_stats_of_a_weapon() {
        for stat in [
            "Accuracy",
            "FireMinBase",
            "ChaosCritAverage",
            "BleedChanceOnHit",
            "BleedPhysicalMin",
            "IgniteTotalMax",
            "CritPoisonDotMulti",
        ] {
            assert!(is_weapon_stat(stat), "{stat}");
        }
        for stat in [
            "CritChance",
            "BleedChance",
            "FireMin",
            "MainHand.Accuracy",
            "IgniteDPS",
            "PoisonStacks",
        ] {
            assert!(!is_weapon_stat(stat), "{stat}");
        }
    }

    #[test]
    fn each_weapon_keeps_its_own_stats() {
        let mut hit = Poe1CalcOutput::default();
        hit.set("Accuracy", 364.0);
        hit.set("CritChance", 5.0);
        let mut out = Poe1CalcOutput::default();
        record_own("OffHand", &hit, &mut out);
        assert_eq!(out.stat("OffHand.Accuracy"), 364.0);
        assert!(!out.stats.contains_key("OffHand.CritChance"));
    }
}
