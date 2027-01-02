//! Power stat definitions matching upstream `data.powerStatList` for node power and timeless
//! fallback weight generation.

use pob_build::PowerMetric;
use pob_core::Game;

/// One selectable stat in the node power dropdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PowerStatOption {
    /// Display label.
    pub(crate) label: String,
    /// Metric sent to `compute_node_power`.
    pub(crate) metric: PowerMetric,
}

const NOT_ON_MINIONS: &[&str] = &[
    "AverageDamage",
    "TotalDot",
    "Str",
    "Dex",
    "Int",
    "Spirit",
    "EffectiveLootRarityMod",
    "LightRadiusMod",
];

/// `(label, poe1_stat, poe2_stat)` in upstream `data.powerStatList` order.
const POWER_STATS: &[(&str, &str, &str)] = &[
    ("Full DPS", "FullDPS", "FullDPS"),
    ("Combined DPS", "CombinedDPS", "CombinedDPS"),
    ("Hit DPS", "TotalDPS", "TotalDPS"),
    ("Impale + Hit DPS", "WithImpaleDPS", "WithImpaleDPS"),
    ("Average Hit", "AverageDamage", "AverageDamage"),
    ("Attack/Cast Speed", "Speed", "Speed"),
    ("DoT DPS", "TotalDot", "TotalDot"),
    ("Bleed DPS", "BleedDPS", "BleedDPS"),
    ("Ignite DPS", "IgniteDPS", "IgniteDPS"),
    ("Poison DPS", "PoisonDPS", "PoisonDPS"),
    ("Life", "Life", "Life"),
    ("Life regen", "LifeRegen", "LifeRegen"),
    ("Life leech", "LifeLeechRate", "LifeLeechRateTotal"),
    ("Armour", "Armour", "Armour"),
    ("Evasion", "Evasion", "Evasion"),
    ("Energy Shield", "EnergyShield", "EnergyShield"),
    (
        "Recoverable ES",
        "EnergyShieldRecoveryCap",
        "EnergyShieldRecoveryCap",
    ),
    (
        "Energy Shield regen",
        "EnergyShieldRegen",
        "EnergyShieldRegen",
    ),
    (
        "Energy Shield leech",
        "EnergyShieldLeechRate",
        "EnergyShieldLeechRateTotal",
    ),
    ("Mana", "Mana", "Mana"),
    ("Mana regen", "ManaRegen", "ManaRegen"),
    ("Mana leech", "ManaLeechRate", "ManaLeechRateTotal"),
    ("Runic Ward", "", "Ward"),
    ("Spirit", "", "Spirit"),
    ("Ward", "Ward", ""),
    ("Strength", "Str", "Str"),
    ("Dexterity", "Dex", "Dex"),
    ("Intelligence", "Int", "Int"),
    ("Total Attributes", "TotalAttr", "TotalAttr"),
    ("Melee avoid chance", "MeleeAvoidChance", "MeleeAvoidChance"),
    ("Spell avoid chance", "SpellAvoidChance", "SpellAvoidChance"),
    (
        "Projectile avoid chance",
        "ProjectileAvoidChance",
        "ProjectileAvoidChance",
    ),
    ("Effective Hit Pool", "TotalEHP", "TotalEHP"),
    (
        "Eff. Maximum Hit Taken",
        "SecondMinimalMaximumHitTaken",
        "SecondMinimalMaximumHitTaken",
    ),
    ("Physical Max Hit", "", "PhysicalMaximumHitTaken"),
    ("Lightning Max Hit", "", "LightningMaximumHitTaken"),
    ("Cold Max Hit", "", "ColdMaximumHitTaken"),
    ("Fire Max Hit", "", "FireMaximumHitTaken"),
    ("Chaos Max Hit", "", "ChaosMaximumHitTaken"),
    ("Taken Phys dmg", "PhysicalTakenHit", "PhysicalTakenHit"),
    (
        "Taken Lightning dmg",
        "LightningTakenHit",
        "LightningTakenHit",
    ),
    ("Taken Cold dmg", "ColdTakenHit", "ColdTakenHit"),
    ("Taken Fire dmg", "FireTakenHit", "FireTakenHit"),
    ("Taken Chaos dmg", "ChaosTakenHit", "ChaosTakenHit"),
    ("Crit Chance", "CritChance", "CritChance"),
    ("Crit Multiplier", "CritMultiplier", "CritMultiplier"),
    ("Bleed Chance", "BleedChance", "BleedChance"),
    ("Freeze Chance", "FreezeChance", "FreezeChance"),
    ("Ignite Chance", "IgniteChance", "IgniteChance"),
    ("Shock Chance", "ShockChance", "ShockChance"),
    (
        "Move speed",
        "EffectiveMovementSpeedMod",
        "EffectiveMovementSpeedMod",
    ),
    ("Light Radius", "LightRadiusMod", "LightRadiusMod"),
    ("Block Chance", "BlockChance", "BlockChance"),
    ("Spell Block Chance", "SpellBlockChance", "SpellBlockChance"),
    (
        "Spell Suppression Chance",
        "SpellSuppressionChance",
        "SpellSuppressionChance",
    ),
    ("Rarity of Items found", "", "EffectiveLootRarityMod"),
];

/// The `(label, stat)` pairs of `game` in upstream order. The sort drop-down of the unique items
/// lists them.
pub(crate) fn item_sort_stats(game: Game) -> Vec<(&'static str, &'static str)> {
    POWER_STATS
        .iter()
        .filter_map(|&(label, poe1, poe2)| {
            let stat = match game {
                Game::Poe1 => poe1,
                Game::Poe2 => poe2,
            };
            (!stat.is_empty()).then_some((label, stat))
        })
        .collect()
}

fn has_minion_copy(stat: &str) -> bool {
    !stat.contains("DPS") && !NOT_ON_MINIONS.contains(&stat)
}

/// All node power stat options for `game`, starting with `Offense/Defense`.
#[must_use]
pub(crate) fn power_stat_options(game: Game) -> Vec<PowerStatOption> {
    let known = item_sort_stats(game);
    let mut out = Vec::with_capacity(1 + known.len() * 2);
    out.push(PowerStatOption {
        label: "Offense/Defense".to_owned(),
        metric: PowerMetric::OffenseDefense,
    });
    for &(label, stat) in &known {
        out.push(PowerStatOption {
            label: label.to_owned(),
            metric: PowerMetric::Stat(stat.to_owned()),
        });
    }
    for &(label, stat) in &known {
        if has_minion_copy(stat) {
            out.push(PowerStatOption {
                label: format!("Minion {label}"),
                metric: PowerMetric::Stat(format!("Minion{stat}")),
            });
        }
    }
    out
}

/// The stats of `game` available for Timeless Jewel fallback weight generation (excludes
/// `Offense/Defense`).
#[must_use]
pub(crate) fn timeless_fallback_stats(game: Game) -> Vec<(String, String)> {
    power_stat_options(game)
        .into_iter()
        .filter_map(|opt| match opt.metric {
            PowerMetric::Stat(stat) => Some((opt.label, stat)),
            PowerMetric::OffenseDefense => None,
        })
        .collect()
}

/// Display label of `metric` in `game`.
#[must_use]
pub(crate) fn metric_label(game: Game, metric: &PowerMetric) -> String {
    power_stat_options(game)
        .into_iter()
        .find(|opt| &opt.metric == metric)
        .map_or_else(
            || match metric {
                PowerMetric::OffenseDefense => "Offense/Defense".to_owned(),
                PowerMetric::Stat(stat) => stat.clone(),
            },
            |opt| opt.label,
        )
}

#[cfg(test)]
mod tests {
    use pob_build::PowerMetric;
    use pob_core::Game;

    use super::{power_stat_options, timeless_fallback_stats};

    #[test]
    fn matches_upstream_stat_counts_and_minion_copies() {
        let poe1 = power_stat_options(Game::Poe1);
        let poe2 = power_stat_options(Game::Poe2);
        assert_eq!(poe1.len(), 84);
        assert_eq!(poe2.len(), 96);
        let poe1_minions = poe1
            .iter()
            .filter(|opt| opt.label.starts_with("Minion "))
            .count();
        assert_eq!(poe1_minions, 35);
        assert!(poe2.iter().any(|o| o.label == "Spirit"));
        assert!(poe2.iter().any(|o| o.label == "Runic Ward"));
        assert!(
            poe2.iter()
                .any(|o| o.metric == PowerMetric::Stat("LifeLeechRateTotal".to_owned()))
        );
        assert_eq!(timeless_fallback_stats(Game::Poe1).len(), 83);
        assert_eq!(
            timeless_fallback_stats(Game::Poe1)[0],
            ("Full DPS".to_owned(), "FullDPS".to_owned())
        );
    }
}
