//! Enemy defences and monster tables.

use pob_data_gen::constants::GameConstantsBundle;

use super::config::Config;
use super::weapon::DAMAGE_TYPES;

/// Fallback for `data.misc.MaxEnemyLevel`.
const DEFAULT_MAX_ENEMY_LEVEL: u32 = 85;

/// Highest enemy level (`data.misc.MaxEnemyLevel`).
pub(super) fn max_level(constants: Option<&GameConstantsBundle>) -> u32 {
    constants
        .and_then(|bundle| bundle.misc_const("MaxEnemyLevel"))
        .filter(|level| *level >= 1.0)
        .map_or(DEFAULT_MAX_ENEMY_LEVEL, whole_level)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "levels are small, positive, and clamped to the u32 range"
)]
/// Rounds a level up to a whole number.
pub(super) fn whole_level(value: f64) -> u32 {
    value.clamp(0.0, f64::from(u32::MAX)).ceil() as u32
}

/// Enemy level: the config value, or else the character level, up to the maximum enemy level
/// (`ConfigTab:UpdateLevel`).
pub(super) fn level(
    config: &Config,
    character_level: u32,
    constants: Option<&GameConstantsBundle>,
) -> u32 {
    config
        .enemy_level()
        .unwrap_or(character_level)
        .min(max_level(constants))
}

/// Defences of the enemy, from the config (`enemyDB` of `CalcSetup`).
#[derive(Debug, Clone, Default)]
pub(super) struct Enemy {
    pub(super) armour: f64,
    pub(super) evasion: f64,
    pub(super) block: f64,
    /// Configured hit damage per type in [`DAMAGE_TYPES`] order, if any value is present.
    damage: Option<[f64; 5]>,
    /// Average damage multiplier from the enemy critical strikes.
    pub(super) crit_effect: f64,
    resist: [f64; 4],
    max_resist: [f64; 4],
    penetration: [f64; 3],
}

/// Resistance types of [`Enemy`] in storage order.
const RESIST_TYPES: [&str; 4] = ["Fire", "Cold", "Lightning", "Chaos"];

/// Lowest value of the enemy maximum resistance (`data.misc.EnemyMaxResist`).
const ENEMY_MAX_RESIST: f64 = 75.0;
/// Highest value of the enemy maximum resistance (`data.misc.MaxResistCap`).
const MAX_RESIST_CAP: f64 = 90.0;

impl Enemy {
    /// Reads the enemy config values. Missing values are zero, like an empty `enemyDB`.
    pub(super) fn from_config(config: &Config) -> Self {
        let get = |name: String| config.number(&name).unwrap_or(0.0);
        let mut enemy = Self {
            armour: get("enemyArmour".to_owned()),
            evasion: get("enemyEvasion".to_owned()),
            block: get("enemyBlockChance".to_owned()),
            damage: Self::damage_from(config),
            crit_effect: 1.0
                + config.number("enemyCritChance").unwrap_or(5.0) / 100.0
                    * config.number("enemyCritDamage").unwrap_or(30.0)
                    / 100.0,
            ..Self::default()
        };
        for (i, kind) in RESIST_TYPES.iter().enumerate() {
            enemy.resist[i] = get(format!("enemy{kind}Resist"));
            enemy.max_resist[i] = config
                .input_number(&format!("enemy{kind}Resist"))
                .unwrap_or(ENEMY_MAX_RESIST)
                .clamp(ENEMY_MAX_RESIST, MAX_RESIST_CAP);
            if let Some(slot) = enemy.penetration.get_mut(i) {
                *slot = get(format!("enemy{kind}Pen"));
            }
        }
        enemy
    }

    fn damage_from(config: &Config) -> Option<[f64; 5]> {
        let mut damage = [0.0; 5];
        let mut any = false;
        for (slot, kind) in damage.iter_mut().zip(DAMAGE_TYPES) {
            if let Some(value) = config.number(&format!("enemy{kind}Damage")) {
                *slot = value;
                any = true;
            }
        }
        any.then_some(damage)
    }

    /// Configured hit damage of one type (`enemy<Type>Damage`), before critical strikes.
    pub(super) fn damage(&self, kind: &str) -> Option<f64> {
        let index = DAMAGE_TYPES.iter().position(|k| *k == kind)?;
        self.damage.map(|damage| damage[index])
    }

    fn index(kind: &str) -> usize {
        RESIST_TYPES.iter().position(|k| *k == kind).unwrap_or(3)
    }

    /// Resistance to a damage type, within the floor and the maximum (`calcResistForType`).
    pub(super) fn resist(&self, kind: &str, floor: f64) -> f64 {
        let i = Self::index(kind);
        self.resist[i].min(self.max_resist[i]).max(floor)
    }

    /// Configured penetration of an element, applied through `<Element>Penetration`.
    pub(super) fn penetration(&self, kind: &str) -> f64 {
        self.penetration
            .get(Self::index(kind))
            .copied()
            .unwrap_or(0.0)
    }
}

/// Reads a monster table entry (`data.monster*Table[level]`) from the game constants.
pub(super) fn table_value(
    constants: Option<&GameConstantsBundle>,
    name: &str,
    level: u32,
) -> Option<f64> {
    let index = usize::try_from(level.max(1) - 1).ok()?;
    let table = constants?.monster_tables.get(name)?;
    table.get(index).or_else(|| table.last()).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_is_capped_at_the_maximum() {
        let config = Config::default();
        assert_eq!(level(&config, 100, None), 85);
        assert_eq!(level(&config, 60, None), 60);
    }
}
