//! The stats that upstream writes into the output of a hit pass (the loops over `passList` in
//! `CalcOffence.lua`). An attack has them for each weapon, in `MainHand` and `OffHand`.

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

/// Stats of the damage loop (`CalcOffence.lua:2637-4005`). The leech and the gain on hit and on
/// kill are in [`LEECH`].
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

/// Leech and gain on hit and on kill of each pass (`CalcOffence.lua:3770-3835`). The leech
/// calculation keeps them for each weapon.
const LEECH: [&str; 9] = [
    "Leech",
    "LeechDuration",
    "LeechInstances",
    "LeechInstant",
    "LeechInstantProportion",
    "LeechInstantRate",
    "OnHit",
    "OnHitRate",
    "OnKill",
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

/// Whether `name` is `<prefix><suffix>` for a prefix and a suffix of the lists.
fn is_of(name: &str, prefixes: &[&str], suffixes: &[&str]) -> bool {
    prefixes.iter().any(|prefix| {
        name.strip_prefix(prefix)
            .is_some_and(|rest| suffixes.contains(&rest))
    })
}

/// Source damage of a damaging ailment, such as `BleedPhysicalMin` or `IgniteTotalMax`, and its
/// damage over time multiplier, such as `IgniteDotMulti` or `CritIgniteDotMulti`.
fn is_ailment_source(name: &str) -> bool {
    let without_crit = name.strip_prefix("Crit").unwrap_or(name);
    let source = DAMAGING_AILMENTS
        .iter()
        .find_map(|ailment| without_crit.strip_prefix(ailment));
    source.is_some_and(|rest| {
        rest == "DotMulti"
            || ["Total"].iter().chain(&DAMAGE_TYPES).any(|kind| {
                rest.strip_prefix(kind)
                    .is_some_and(|stat| ["Min", "Max"].contains(&stat))
            })
    })
}

/// Whether `name` is a stat of the leech or the gain on hit or on kill of a pass.
pub(in crate::calc::offence) fn is_leech_stat(name: &str) -> bool {
    is_of(name, &["Life", "EnergyShield", "Mana"], &LEECH)
}

/// Whether upstream writes the stat `name` into the output of a hit pass.
pub(in crate::calc::offence) fn is_pass_stat(name: &str) -> bool {
    SPEED.contains(&name)
        || DAMAGE.contains(&name)
        || AILMENT.contains(&name)
        || is_leech_stat(name)
        || is_of(name, &DAMAGE_TYPES, &TYPE_STATS)
        || is_of(name, &AILMENTS, &AILMENT_STATS)
        || is_of(name, &NON_DAMAGING_AILMENTS, &NON_DAMAGING_STATS)
        || is_ailment_source(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_of_the_passes() {
        for stat in [
            "Accuracy",
            "Repeats",
            "FireMinBase",
            "ChaosCritAverage",
            "BleedChanceOnHit",
            "ShockDuration",
            "BleedPhysicalMin",
            "IgniteTotalMax",
            "CritPoisonDotMulti",
            "LifeLeech",
            "ManaOnKill",
            "allMult",
        ] {
            assert!(is_pass_stat(stat), "{stat}");
        }
        for stat in [
            "BleedDuration",
            "IgniteDuration",
            "MainHand.Accuracy",
            "PoisonStacks",
            "LifeLeechRate",
            "CombinedDPS",
        ] {
            assert!(!is_pass_stat(stat), "{stat}");
        }
    }
}
