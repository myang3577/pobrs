//! Boss skills of the `presetBossSkills` option, exported from `Data/BossSkills.lua`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::constants::StatModTemplate;

/// Default of the `enemyDamageRollRange` option.
const DEFAULT_ROLL_PERCENT: f64 = 70.0;
const DAMAGE_OPTIONS: [(&str, &str); 5] = [
    ("Physical", "enemyPhysicalDamage"),
    ("Lightning", "enemyLightningDamage"),
    ("Cold", "enemyColdDamage"),
    ("Fire", "enemyFireDamage"),
    ("Chaos", "enemyChaosDamage"),
];
const PENETRATION_OPTIONS: [(&str, &str); 4] = [
    ("PhysicalOverwhelm", "enemyPhysicalOverwhelm"),
    ("LightningPen", "enemyLightningPen"),
    ("ColdPen", "enemyColdPen"),
    ("FirePen", "enemyFirePen"),
];

/// A boss skill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossSkillDef {
    /// Whether a Pinnacle boss also uses the Uber version.
    pub pinnacle_is_uber: bool,
    /// The normal version.
    pub base: BossSkillVersion,
    /// The version of an Uber boss.
    pub uber: BossSkillVersion,
}

/// The normal or the Uber version of a boss skill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossSkillVersion {
    /// Value of the `enemyDamageType` option.
    pub damage_type: String,
    /// Use time in milliseconds.
    pub speed: f64,
    /// Critical hit chance in percent. Without one, the skill keeps the usual chance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crit_chance: Option<f64>,
    /// Multiplier of the monster damage by damage type.
    pub damage: BTreeMap<String, BossSkillDamage>,
    /// Penetration and overwhelm in percent.
    pub penetration: BTreeMap<String, f64>,
    /// Modifiers of the enemy.
    pub enemy_mods: Vec<StatModTemplate>,
}

/// Multiplier of the monster damage, which depends on the damage roll.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BossSkillDamage {
    /// Multiplier of the lowest roll.
    pub lowest: f64,
    /// Added multiplier for each percent of the roll.
    pub per_roll_percent: f64,
}

impl BossSkillDef {
    /// Returns the version that a boss of `tier` (`enemyIsBoss`) uses.
    #[must_use]
    pub fn version(&self, tier: &str) -> &BossSkillVersion {
        if tier == "Uber" || (tier == "Pinnacle" && self.pinnacle_is_uber) {
            &self.uber
        } else {
            &self.base
        }
    }
}

impl BossSkillVersion {
    /// Returns the defaults that the skill gives to the number options of the enemy. `roll` is the
    /// `enemyDamageRollRange` input, and `monster_damage` is the damage of a monster with the level
    /// of the enemy.
    pub fn option_defaults(
        &self,
        roll: Option<f64>,
        monster_damage: f64,
    ) -> impl Iterator<Item = (&'static str, f64)> {
        let roll = roll.unwrap_or(DEFAULT_ROLL_PERCENT).clamp(0.0, 100.0);
        let damage = DAMAGE_OPTIONS.map(|(kind, option)| {
            let multiplier = self.damage.get(kind).map_or(0.0, |damage| {
                roll.mul_add(damage.per_roll_percent, damage.lowest)
            });
            (option, (monster_damage * multiplier).round())
        });
        let penetration = PENETRATION_OPTIONS.map(|(kind, option)| {
            let percent = self.penetration.get(kind);
            (option, percent.copied().unwrap_or(0.0))
        });
        damage
            .into_iter()
            .chain(penetration)
            .chain([("enemySpeed", self.speed)])
            .chain(self.crit_chance.map(|chance| ("enemyCritChance", chance)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(value: f64) -> BossSkillVersion {
        BossSkillVersion {
            damage_type: "Spell".to_owned(),
            speed: 1000.0,
            crit_chance: None,
            damage: BTreeMap::from([(
                "Fire".to_owned(),
                BossSkillDamage {
                    lowest: value,
                    per_roll_percent: 0.1,
                },
            )]),
            penetration: BTreeMap::from([("FirePen".to_owned(), 10.0)]),
            enemy_mods: Vec::new(),
        }
    }

    #[test]
    fn the_boss_tier_selects_the_version() {
        let mut skill = BossSkillDef {
            pinnacle_is_uber: false,
            base: version(1.0),
            uber: version(2.0),
        };
        assert_eq!(skill.version("Pinnacle"), &skill.base);
        assert_eq!(skill.version("Uber"), &skill.uber);
        skill.pinnacle_is_uber = true;
        assert_eq!(skill.version("Pinnacle"), &skill.uber);
        assert_eq!(skill.version("Boss"), &skill.base);
    }

    #[test]
    fn the_damage_default_depends_on_the_roll() {
        let default = |roll, option: &str| {
            version(1.0)
                .option_defaults(roll, 100.0)
                .find(|(name, _)| *name == option)
                .map(|(_, value)| value)
        };
        assert_eq!(default(None, "enemyFireDamage"), Some(800.0));
        assert_eq!(default(Some(0.0), "enemyFireDamage"), Some(100.0));
        assert_eq!(default(Some(200.0), "enemyFireDamage"), Some(1100.0));
        assert_eq!(default(None, "enemyColdDamage"), Some(0.0));
        assert_eq!(default(None, "enemyFirePen"), Some(10.0));
        assert_eq!(default(None, "enemyColdPen"), Some(0.0));
        assert_eq!(default(None, "enemySpeed"), Some(1000.0));
        assert_eq!(default(None, "enemyCritChance"), None);
    }
}
