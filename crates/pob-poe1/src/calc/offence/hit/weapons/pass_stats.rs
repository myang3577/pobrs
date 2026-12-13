//! The stats that upstream writes into the output of a hit pass (the loops over `passList` in
//! `CalcOffence.lua`). An attack has them for each weapon, in `MainHand` and `OffHand`.

use std::collections::HashMap;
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

/// Stats that an attack has for its weapons only (stripped from the top-level skill output).
const WEAPON_ONLY_FIXED: [&str; 28] = [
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
const WEAPON_ONLY_TYPE_STATS: [&str; 4] = ["MinBase", "MaxBase", "HitAverage", "CritAverage"];

/// Stats of each ailment that an attack has for its weapons only.
const WEAPON_ONLY_AILMENT_STATS: [&str; 2] = ["ChanceOnHit", "ChanceOnCrit"];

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

/// Classification of a pass stat for hand table recording and top-level cleanup.
pub(super) struct StatRule {
    /// `MainHand.<stat>` and `OffHand.<stat>` when the pass writes this stat into its hand table.
    pub(super) keys: Option<[String; 2]>,
    /// Whether an attack keeps this stat on its weapons only (stripped from top-level `out`).
    pub(super) weapon_only: bool,
}

/// Lookup table of every stat that belongs in a hand table or is weapon-only, initialized once.
pub(super) static STAT_RULES: LazyLock<HashMap<String, StatRule>> = LazyLock::new(|| {
    let mut map: HashMap<String, StatRule> = HashMap::with_capacity(256);
    let hand_stats = SPEED
        .into_iter()
        .chain(DAMAGE)
        .chain(AILMENT)
        .map(str::to_owned)
        .chain(each_of(&DAMAGE_TYPES, &TYPE_STATS))
        .chain(each_of(&AILMENTS, &AILMENT_STATS))
        .chain(each_of(&NON_DAMAGING_AILMENTS, &NON_DAMAGING_STATS))
        .chain(ailment_sources())
        .filter(|stat| !BRANCH_STATS.contains(&stat.as_str()));
    for stat in hand_stats {
        let keys = [format!("MainHand.{stat}"), format!("OffHand.{stat}")];
        map.insert(
            stat,
            StatRule {
                keys: Some(keys),
                weapon_only: false,
            },
        );
    }
    let weapon_only = WEAPON_ONLY_FIXED
        .into_iter()
        .map(str::to_owned)
        .chain(each_of(&DAMAGE_TYPES, &WEAPON_ONLY_TYPE_STATS))
        .chain(each_of(&AILMENTS, &WEAPON_ONLY_AILMENT_STATS))
        .chain(ailment_sources());
    for stat in weapon_only {
        map.entry(stat)
            .and_modify(|rule| rule.weapon_only = true)
            .or_insert(StatRule {
                keys: None,
                weapon_only: true,
            });
    }
    map
});

#[cfg(test)]
mod tests {
    use super::*;

    fn is_hand_stat(name: &str) -> bool {
        STAT_RULES.get(name).is_some_and(|rule| rule.keys.is_some())
    }

    fn is_weapon_stat(name: &str) -> bool {
        STAT_RULES.get(name).is_some_and(|rule| rule.weapon_only)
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
        let keys = STAT_RULES.get("Speed").and_then(|rule| rule.keys.as_ref());
        assert_eq!(
            keys,
            Some(&["MainHand.Speed".to_owned(), "OffHand.Speed".to_owned()])
        );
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
