//! Outputs of each weapon of an attack (upstream `output.MainHand` and `output.OffHand`). Each hit
//! pass has its own table, with the stats that upstream writes into the output of the pass.

pub(super) mod pass_speed;
mod pass_stats;

use super::super::skill::MainSkill;
use super::hands::Passes;
use crate::calc::output::Poe1CalcOutput;
use pass_stats::HAND_STATS;

const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

const AILMENTS: [&str; 9] = [
    "Bleed", "Poison", "Ignite", "Chill", "Freeze", "Shock", "Scorch", "Brittle", "Sap",
];

/// Stats that an attack has for its weapons only.
const WEAPON_STATS: [&str; 28] = [
    "Accuracy",
    "BaseBleedDPS",
    "ChillChance",
    "ChillDurationMod",
    "ChillSourceEffect",
    "FistOfWarDamageEffect",
    "RuthlessBlowAilmentEffect",
    "RuthlessBlowAilmentMultiplier",
    "RuthlessBlowChance",
    "RuthlessBlowHitEffect",
    "RuthlessBlowHitMultiplier",
    "RuthlessBlowMaxCount",
    "CritBifurcates",
    "CritDamageRolls",
    "CritEffect",
    "DamageRolls",
    "DoubleDamageChance",
    "DoubleDamageEffect",
    "EnemyStunDuration",
    "EnemyStunThresholdMod",
    "ImpaleChanceOnCrit",
    "KnockbackChance",
    "KnockbackDistance",
    "PreBifurcateCritChance",
    "PvpAverageHit",
    "ScaledDamageEffect",
    "allMult",
    "enemyBlockChance",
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

/// Output name of the weapon of an attack with one weapon.
pub(in crate::calc::offence) fn single_weapon(skill: &MainSkill<'_>) -> &'static str {
    if skill.has_flag("shieldAttack") {
        "OffHand"
    } else {
        "MainHand"
    }
}

/// The stats of the table `name` from the output of a hit pass and the stats that the pass has
/// apart from its output. The leech calculation records the leech of each pass.
fn table(name: &str, pass: &Poe1CalcOutput, branch_stats: &Poe1CalcOutput) -> Vec<(String, f64)> {
    let hand = usize::from(name == "OffHand");
    let own = HAND_STATS.iter().filter_map(|stat| {
        let value = pass.stats.get(&stat.stat)?;
        Some((stat.keys[hand].clone(), *value))
    });
    let branch = branch_stats
        .stats
        .iter()
        .map(|(stat, value)| (format!("{name}.{stat}"), *value));
    own.chain(branch).collect()
}

/// Records the stats of the hit pass `pass` in the table `name` of `out`.
pub(in crate::calc::offence) fn record(
    name: &str,
    pass: &Poe1CalcOutput,
    branch_stats: &Poe1CalcOutput,
    out: &mut Poe1CalcOutput,
) {
    let recorded = table(name, pass, branch_stats);
    out.stats.extend(recorded);
}

/// Records the stats of the hit passes of an attack in the tables of its weapons. A single weapon
/// pass has the stats of the attack. Then removes the stats of the damage, which the other stages
/// do not read, from the attack.
pub(in crate::calc::offence) fn record_hits(
    skill: &MainSkill<'_>,
    passes: &Passes<'_, '_>,
    out: &mut Poe1CalcOutput,
) {
    if !skill.is_attack() {
        return;
    }
    if let Some((main, off)) = &passes.hands {
        record("MainHand", main, &passes.branch_stats, out);
        record("OffHand", &off.out, &off.branch_stats, out);
    } else {
        let recorded = table(single_weapon(skill), out, &passes.branch_stats);
        out.stats.extend(recorded);
    }
    for stat in damage_stats() {
        out.stats.remove(&stat);
    }
}

/// Records the stats of the ailment pass of an attack with one weapon, then removes the stats
/// that an attack has for its weapons only from the stats of the attack. The weapons of a dual
/// wielded attack have them already.
pub(in crate::calc::offence) fn keep_for_weapons(
    skill: &MainSkill<'_>,
    single_pass: Option<&Poe1CalcOutput>,
    out: &mut Poe1CalcOutput,
) {
    if !skill.is_attack() {
        return;
    }
    if let Some(branch_stats) = single_pass {
        let recorded = table(single_weapon(skill), out, branch_stats);
        out.stats.extend(recorded);
    }
    out.stats.retain(|stat, _| !is_weapon_stat(stat));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_weapon_has_the_stats_of_its_pass() {
        let mut pass = Poe1CalcOutput::default();
        pass.set("Speed", 2.0);
        pass.set("TotalMin", 10.0);
        pass.set("Repeats", 1.0);
        pass.set("LifeLeech", 3.0);
        pass.set("Life", 100.0);
        let mut branch_stats = Poe1CalcOutput::default();
        branch_stats.set("CastRate", 2.5);
        let mut out = Poe1CalcOutput::default();
        record("OffHand", &pass, &branch_stats, &mut out);
        assert_eq!(out.stat("OffHand.Speed"), 2.0);
        assert_eq!(out.stat("OffHand.TotalMin"), 10.0);
        assert_eq!(out.stat("OffHand.CastRate"), 2.5);
        // Upstream sets `Repeats` of a pass only in the branch of its general speed.
        assert!(!out.stats.contains_key("OffHand.Repeats"));
        // The leech calculation records the leech of each pass.
        assert!(!out.stats.contains_key("OffHand.LifeLeech"));
        assert!(!out.stats.contains_key("OffHand.Life"));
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
            "allMult",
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
}
