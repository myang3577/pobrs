//! The stats that upstream writes into the output of a hit pass (the loops over `passList` in
//! `CalcOffence.lua`). An attack has them for each weapon, in `MainHand` and `OffHand`.

use std::sync::LazyLock;

use super::pass_speed::BRANCH_STATS;
use crate::calc::weapon::DAMAGE_TYPES;

/// Stats of the speed and hit chance loop (`CalcOffence.lua:2202-2519`).
const SPEED: [&str; 15] = [
    "Accuracy",
    "AccuracyHitChance",
    "AverageBurstHits",
    "BrandTicks",
    "CastRate",
    "Cooldown",
    "HitChance",
    "HitSpeed",
    "HitTime",
    "Repeats",
    "Speed",
    "Time",
    "TotemActionSpeed",
    "TriggerTime",
    "enemyBlockChance",
];

/// Stats of the damage loop (`CalcOffence.lua:2637-4005`), without the leech and the gain on hit
/// and on kill (`CalcOffence.lua:3770-3835`), which the leech calculation records.
const DAMAGE: [&str; 37] = [
    "AverageDamage",
    "AverageHit",
    "AverageHitToMonsterLifePercentage",
    "BonusCritDotMultiplier",
    "CritBifurcates",
    "CritChance",
    "CritDamageRolls",
    "CritEffect",
    "CritMultiplier",
    "DamageRolls",
    "DoubleDamageChance",
    "DoubleDamageChanceOnCrit",
    "DoubleDamageEffect",
    "EnemyEnergyShieldRegen",
    "EnemyLifeRegen",
    "EnemyManaRegen",
    "FistOfWarDamageEffect",
    "PreBifurcateCritChance",
    "PreEffectiveCritChance",
    "PvpAverageDamage",
    "PvpAverageHit",
    "PvpTotalDPS",
    "RuthlessBlowAilmentEffect",
    "RuthlessBlowAilmentMultiplier",
    "RuthlessBlowChance",
    "RuthlessBlowHitEffect",
    "RuthlessBlowHitMultiplier",
    "RuthlessBlowMaxCount",
    "ScaledDamageEffect",
    "TotalDPS",
    "TotalMax",
    "TotalMin",
    "TripleDamageChance",
    "TripleDamageChanceOnCrit",
    "TripleDamageEffect",
    "allMult",
    "impaleStoredHitAvg",
];

/// Stats of the ailment loop (`CalcOffence.lua:4214-5699`) that are not per damage type or per
/// ailment.
const AILMENT: [&str; 25] = [
    "BaseBleedDPS",
    "BleedDPS",
    "CausticGroundDPS",
    "ChaosPoisonChance",
    "ChillDurationMod",
    "ChillSourceEffect",
    "EnemyStunDuration",
    "EnemyStunThresholdMod",
    "FreezeDurationMod",
    "IgniteDPS",
    "IgniteDamage",
    "IgniteStacksMax",
    "ImpaleChance",
    "ImpaleChanceOnCrit",
    "ImpaleModifier",
    "ImpaleStoredDamage",
    "KnockbackChance",
    "KnockbackChanceOnCrit",
    "KnockbackChanceOnHit",
    "KnockbackDistance",
    "PoisonDPS",
    "PoisonDamage",
    "TotalIgniteDPS",
    "TotalPoisonAverageDamage",
    "TotalPoisonDPS",
];

/// Stats of each damage type of a hit.
const TYPE_STATS: [&str; 7] = [
    "MinBase",
    "MaxBase",
    "EffMult",
    "CritAverage",
    "Min",
    "Max",
    "HitAverage",
];

/// Ailments with a chance on hit and on critical strike.
const AILMENTS: [&str; 9] = [
    "Bleed", "Poison", "Ignite", "Chill", "Freeze", "Shock", "Scorch", "Brittle", "Sap",
];

/// Ailments with source damage (`calcAilmentSourceDamage`).
const DAMAGING_AILMENTS: [&str; 3] = ["Bleed", "Poison", "Ignite"];

/// Ailments without damage, which have a duration and an effect for each pass.
const NON_DAMAGING_AILMENTS: [&str; 6] = ["Chill", "Freeze", "Shock", "Scorch", "Brittle", "Sap"];

/// Stats of a non-damaging ailment.
const NON_DAMAGING_STATS: [&str; 2] = ["Duration", "EffectMod"];

/// Stats of an ailment.
const AILMENT_STATS: [&str; 3] = ["ChanceOnHit", "ChanceOnCrit", "Chance"];

/// Source damage of a damaging ailment, such as `BleedPhysicalMin` or `IgniteTotalMax`, and its
/// damage over time multiplier, such as `IgniteDotMulti` or `CritIgniteDotMulti`.
fn ailment_sources() -> impl Iterator<Item = String> {
    DAMAGING_AILMENTS.into_iter().flat_map(|ailment| {
        let kinds = ["Total"].into_iter().chain(DAMAGE_TYPES);
        let ranges =
            kinds.flat_map(move |kind| ["Min", "Max"].map(|end| format!("{ailment}{kind}{end}")));
        [
            format!("{ailment}DotMulti"),
            format!("Crit{ailment}DotMulti"),
        ]
        .into_iter()
        .chain(ranges)
    })
}

/// `<prefix><suffix>` for each prefix and suffix of the lists.
fn each_of<'a>(prefixes: &'a [&str], suffixes: &'a [&str]) -> impl Iterator<Item = String> + 'a {
    prefixes.iter().flat_map(move |prefix| {
        suffixes
            .iter()
            .map(move |suffix| format!("{prefix}{suffix}"))
    })
}

/// A stat that upstream writes into the output of a hit pass, with its key in the table of each
/// weapon.
pub(in crate::calc::offence) struct HandStat {
    pub(in crate::calc::offence) stat: String,
    /// `MainHand.<stat>` and `OffHand.<stat>`.
    pub(in crate::calc::offence) keys: [String; 2],
}

/// The stats that the hand tables take from the output of a pass: the stats that upstream writes
/// into it, without the leech, which the leech calculation records, and without the stats of
/// [`BRANCH_STATS`].
pub(in crate::calc::offence) static HAND_STATS: LazyLock<Vec<HandStat>> = LazyLock::new(|| {
    let fixed = SPEED
        .into_iter()
        .chain(DAMAGE)
        .chain(AILMENT)
        .map(str::to_owned);
    fixed
        .chain(each_of(&DAMAGE_TYPES, &TYPE_STATS))
        .chain(each_of(&AILMENTS, &AILMENT_STATS))
        .chain(each_of(&NON_DAMAGING_AILMENTS, &NON_DAMAGING_STATS))
        .chain(ailment_sources())
        .filter(|stat| !BRANCH_STATS.contains(&stat.as_str()))
        .map(|stat| HandStat {
            keys: [format!("MainHand.{stat}"), format!("OffHand.{stat}")],
            stat,
        })
        .collect()
});

#[cfg(test)]
mod tests {
    use super::*;

    fn is_hand_stat(name: &str) -> bool {
        HAND_STATS.iter().any(|hand| hand.stat == name)
    }

    #[test]
    fn stats_of_the_passes() {
        for stat in [
            "Accuracy",
            "FireMinBase",
            "ChaosCritAverage",
            "BleedChanceOnHit",
            "ShockDuration",
            "BleedPhysicalMin",
            "IgniteTotalMax",
            "CritPoisonDotMulti",
            "allMult",
        ] {
            assert!(is_hand_stat(stat), "{stat}");
        }
        for stat in [
            "Repeats",
            "LifeLeech",
            "ManaOnKill",
            "BleedDuration",
            "IgniteDuration",
            "PoisonStacks",
            "LifeLeechRate",
            "CombinedDPS",
        ] {
            assert!(!is_hand_stat(stat), "{stat}");
        }
        let keys = HAND_STATS
            .iter()
            .find(|hand| hand.stat == "Speed")
            .map(|hand| &hand.keys);
        assert_eq!(
            keys,
            Some(&["MainHand.Speed".to_owned(), "OffHand.Speed".to_owned()])
        );
    }
}
