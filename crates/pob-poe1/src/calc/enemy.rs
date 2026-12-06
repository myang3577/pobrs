//! Enemy defences and monster tables.

use pob_data_gen::constants::GameConstantsBundle;

use super::config::Config;
use super::modlib::round;
use super::setup::boss_skill::BossSkill;
use super::weapon::DAMAGE_TYPES;

/// Fallback for `data.misc.MaxEnemyLevel`.
const DEFAULT_MAX_ENEMY_LEVEL: u32 = 85;
/// Mean Pinnacle boss armour multiplier from `Data/Bosses.lua` (`PinnacleArmourMean`).
const PINNACLE_ARMOUR_MEAN: f64 = 150.0;
/// Mean Pinnacle boss evasion multiplier from `Data/Bosses.lua` (`PinnacleEvasionMean`).
const PINNACLE_EVASION_MEAN: f64 = 124.909_090_909_090_9;
/// Mean Uber boss armour multiplier from `Data/Bosses.lua`.
const UBER_ARMOUR_MEAN: f64 = 125.0;
/// Mean Uber boss evasion multiplier from `Data/Bosses.lua`.
const UBER_EVASION_MEAN: f64 = 116.571_428_571_428_6;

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

/// Enemy level: the config value, or else the boss placeholder (84/85) or character level, up to
/// the maximum enemy level (`ConfigTab:UpdateLevel`).
pub(super) fn level(
    config: &Config,
    character_level: u32,
    constants: Option<&GameConstantsBundle>,
) -> u32 {
    let max = max_level(constants);
    if let Some(lvl) = config.enemy_level() {
        return lvl.min(max);
    }
    if constants
        .and_then(|c| c.misc_const("pinnacleBossDPSMult"))
        .is_some()
    {
        match config.text("enemyIsBoss").unwrap_or("Pinnacle") {
            "Pinnacle" => return 84.min(max),
            "Uber" => return 85.min(max),
            _ => {}
        }
    }
    character_level.min(max)
}

/// Defences and attack profile of the enemy, from the config (`enemyDB` of `CalcSetup`).
#[derive(Debug, Clone, Default)]
pub(super) struct Enemy {
    pub(super) armour: f64,
    pub(super) evasion: f64,
    pub(super) block: f64,
    /// Configured hit damage per type in [`DAMAGE_TYPES`] order, if any value is present.
    damage: Option<[f64; 5]>,
    /// Enemy critical strike chance in percent before player evasion (`enemyCritChance`).
    pub(super) crit_chance: f64,
    /// Enemy critical strike bonus multiplier in percent (`enemyCritDamage`).
    pub(super) crit_damage: f64,
    /// Enemy physical damage reduction overwhelm in percent (`enemyPhysicalOverwhelm`).
    pub(super) physical_overwhelm: f64,
    /// Enemy damage category (`Average`, `Melee`, `Projectile`, `Spell`, `SpellProjectile`, ...).
    pub(super) damage_type: String,
    /// Enemy attack or cast time in milliseconds.
    pub(super) skill_time_ms: f64,
    /// Multiplier to damage taken by the enemy (e.g. `0.3` for Uber Pinnacle Boss).
    pub(super) damage_taken_mult: f64,
    resist: [f64; 4],
    max_resist: [f64; 4],
    /// Enemy penetration of player resistances (`enemy<Type>Pen`).
    player_pen: [f64; 4],
}

/// Resistance types of [`Enemy`] in storage order.
const RESIST_TYPES: [&str; 4] = ["Fire", "Cold", "Lightning", "Chaos"];

/// Lowest value of the enemy maximum resistance (`data.misc.EnemyMaxResist`).
const ENEMY_MAX_RESIST: f64 = 75.0;
/// Highest value of the enemy maximum resistance (`data.misc.MaxResistCap`).
const MAX_RESIST_CAP: f64 = 90.0;

struct BossDefaults {
    level: u32,
    damage: [f64; 5],
    resist: [f64; 4],
    player_pen: [f64; 4],
    armour: f64,
    evasion: f64,
    damage_taken_mult: f64,
}

impl BossDefaults {
    fn from_constants(
        boss_tier: &str,
        enemy_level: u32,
        constants: Option<&GameConstantsBundle>,
    ) -> Option<Self> {
        let bundle = constants?;
        let pinnacle_mult = bundle.misc_const("pinnacleBossDPSMult")?;
        let std_mult = bundle.misc_const("stdBossDPSMult").unwrap_or(10.0 / 11.0);
        let uber_mult = bundle.misc_const("uberBossDPSMult").unwrap_or(10.0 / 4.25);
        let max_lvl = max_level(Some(bundle));
        let default_lvl = match boss_tier {
            "Pinnacle" => enemy_level.max(84).min(max_lvl),
            "Uber" => enemy_level.max(85).min(max_lvl),
            _ => enemy_level.min(max_lvl),
        };
        let base_dmg = table_value(Some(bundle), "monsterDamageTable", default_lvl).unwrap_or(0.0);
        let base_armour =
            table_value(Some(bundle), "monsterArmourTable", default_lvl).unwrap_or(0.0);
        let base_evasion =
            table_value(Some(bundle), "monsterEvasionTable", default_lvl).unwrap_or(0.0);
        match boss_tier {
            "None" => Some(Self {
                level: default_lvl,
                damage: [round(base_dmg * 1.5), 0.0, 0.0, 0.0, 0.0],
                resist: [0.0; 4],
                player_pen: [0.0; 4],
                armour: base_armour,
                evasion: base_evasion,
                damage_taken_mult: 1.0,
            }),
            "Boss" => {
                let d = round(base_dmg * 1.5 * std_mult);
                Some(Self {
                    level: default_lvl,
                    damage: [d, d, d, d, round(d / 2.5)],
                    resist: [40.0, 40.0, 40.0, 25.0],
                    player_pen: [0.0; 4],
                    armour: base_armour,
                    evasion: base_evasion,
                    damage_taken_mult: 1.0,
                })
            }
            "Uber" => {
                let d = round(base_dmg * 1.5 * uber_mult);
                let pen = bundle.misc_const("uberBossPen").unwrap_or(8.0);
                Some(Self {
                    level: default_lvl,
                    damage: [d, d, d, d, round(d / 4.0)],
                    resist: [50.0, 50.0, 50.0, 30.0],
                    player_pen: [pen, pen, pen, 0.0],
                    armour: round(base_armour * UBER_ARMOUR_MEAN / 100.0),
                    evasion: round(base_evasion * UBER_EVASION_MEAN / 100.0),
                    damage_taken_mult: 0.3,
                })
            }
            _ => {
                let d = round(base_dmg * 1.5 * pinnacle_mult);
                let pen = bundle.misc_const("pinnacleBossPen").unwrap_or(3.0);
                Some(Self {
                    level: default_lvl,
                    damage: [d, d, d, d, round(d / 2.5)],
                    resist: [50.0, 50.0, 50.0, 30.0],
                    player_pen: [pen, pen, pen, 0.0],
                    armour: round(base_armour * PINNACLE_ARMOUR_MEAN / 100.0),
                    evasion: round(base_evasion * PINNACLE_EVASION_MEAN / 100.0),
                    damage_taken_mult: 1.0,
                })
            }
        }
    }
}

impl Enemy {
    /// Reads the enemy config values with `PoB` boss placeholder fallbacks.
    pub(super) fn from_config_with_constants(
        config: &Config,
        enemy_level: u32,
        constants: Option<&GameConstantsBundle>,
        preset: Option<&BossSkill>,
    ) -> Self {
        let boss_tier = config.text("enemyIsBoss").unwrap_or("Pinnacle");
        let defaults = BossDefaults::from_constants(boss_tier, enemy_level, constants);
        let crit_chance = config.input_number("enemyCritChance").unwrap_or_else(|| {
            preset.map_or_else(
                || config.number("enemyCritChance").unwrap_or(5.0),
                |p| p.crit_chance,
            )
        });
        let crit_damage = config.number("enemyCritDamage").unwrap_or_else(|| {
            constants
                .and_then(|c| {
                    c.monster_constants
                        .get("base_critical_strike_multiplier")
                        .copied()
                })
                .map_or(30.0, |m| m - 100.0)
        });
        let mut enemy = Self {
            armour: config
                .number("enemyArmour")
                .unwrap_or_else(|| defaults.as_ref().map_or(0.0, |d| d.armour)),
            evasion: config
                .number("enemyEvasion")
                .unwrap_or_else(|| defaults.as_ref().map_or(0.0, |d| d.evasion)),
            block: config.number("enemyBlockChance").unwrap_or(0.0),
            damage: preset.map_or_else(
                || Self::damage_from(config, defaults.as_ref(), enemy_level, constants),
                |p| {
                    Some(p.damage(
                        config,
                        table_value(constants, "monsterDamageTable", enemy_level).unwrap_or(0.0),
                    ))
                },
            ),
            crit_chance,
            crit_damage,
            physical_overwhelm: if preset.is_some() {
                config.input_number("enemyPhysicalOverwhelm").unwrap_or(0.0)
            } else {
                config.number("enemyPhysicalOverwhelm").unwrap_or(0.0)
            },
            damage_type: preset
                .map_or_else(
                    || config.text("enemyDamageType").unwrap_or("Average"),
                    |p| p.damage_type,
                )
                .to_owned(),
            skill_time_ms: config.input_number("enemySpeed").unwrap_or_else(|| {
                preset.map_or_else(|| config.number("enemySpeed").unwrap_or(700.0), |p| p.speed)
            }),
            damage_taken_mult: defaults.as_ref().map_or(1.0, |d| d.damage_taken_mult)
                * config.delirious().0,
            ..Self::default()
        };
        for (i, kind) in RESIST_TYPES.iter().enumerate() {
            let def_res = defaults.as_ref().map_or(0.0, |d| d.resist[i]);
            enemy.resist[i] = config
                .number(&format!("enemy{kind}Resist"))
                .unwrap_or(def_res);
            enemy.max_resist[i] = if config.flag("enemyMaxResist") {
                ENEMY_MAX_RESIST
            } else {
                config
                    .input_number(&format!("enemy{kind}Resist"))
                    .unwrap_or(ENEMY_MAX_RESIST)
                    .clamp(ENEMY_MAX_RESIST, MAX_RESIST_CAP)
            };
            let def_pen = defaults.as_ref().map_or(0.0, |d| d.player_pen[i]);
            let pen_input = format!("enemy{kind}Pen");
            enemy.player_pen[i] = preset.map_or_else(
                || config.number(&pen_input).unwrap_or(def_pen),
                |p| {
                    config
                        .input_number(&pen_input)
                        .unwrap_or_else(|| p.penetration(kind))
                },
            );
        }
        let _ = defaults.map(|d| d.level);
        enemy
    }

    fn damage_from(
        config: &Config,
        defaults: Option<&BossDefaults>,
        enemy_level: u32,
        constants: Option<&GameConstantsBundle>,
    ) -> Option<[f64; 5]> {
        let mut damage = [0.0; 5];
        let mut any_configured = false;
        for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
            if let Some(value) = config.number(&format!("enemy{kind}Damage")) {
                damage[i] = value;
                any_configured = true;
            } else if let Some(def) = defaults {
                damage[i] = def.damage[i];
            }
        }
        if any_configured {
            return Some(damage);
        }
        if let Some(def) = defaults {
            let any_default = def.damage.iter().any(|&v| v > 0.0);
            return any_default.then_some(def.damage);
        }
        // Fallback for unit-test constant stubs lacking full Pinnacle boss tables.
        let base_phys = table_value(constants, "monsterDamageTable", enemy_level)?;
        let mult = constants
            .and_then(|c| c.misc_const("pinnacleBossDPSMult"))
            .unwrap_or(8.0 / 4.4);
        damage[0] = round(base_phys * 1.5 * mult);
        Some(damage)
    }

    /// Configured hit damage of one type (`enemy<Type>Damage`), before critical strikes.
    pub(super) fn damage(&self, kind: &str) -> Option<f64> {
        let index = DAMAGE_TYPES.iter().position(|k| *k == kind)?;
        self.damage.map(|damage| damage[index])
    }

    /// Enemy penetration against player resistance of `kind` (`enemy<Type>Pen`).
    pub(super) fn player_pen(&self, kind: &str) -> f64 {
        let Some(idx) = RESIST_TYPES.iter().position(|k| *k == kind) else {
            return 0.0;
        };
        self.player_pen[idx]
    }

    fn index(kind: &str) -> usize {
        RESIST_TYPES.iter().position(|k| *k == kind).unwrap_or(3)
    }

    /// Resistance to a damage type, within the floor and the maximum (`calcResistForType`), with
    /// extra resistance from enemy modifiers such as Scorch and curses.
    pub(super) fn resist_with(
        &self,
        kind: &str,
        floor: f64,
        fixed: Option<f64>,
        extra: f64,
    ) -> f64 {
        let i = Self::index(kind);
        fixed
            .unwrap_or(self.resist[i] + extra)
            .min(self.max_resist[i])
            .max(floor)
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
