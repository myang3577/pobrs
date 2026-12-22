//! Enemy defenses and monster tables.

use std::collections::BTreeMap;

use pob_core::mod_db::{Mod, ModType};
use pob_data_gen::constants::Poe1Constants;

use super::config::Config;
use super::modlib::round;
use super::weapon::DAMAGE_TYPES;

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
pub(super) fn level(config: &Config, character_level: u32, constants: &Poe1Constants) -> u32 {
    let max = constants.misc.max_enemy_level;
    if let Some(lvl) = config.enemy_level() {
        return lvl.min(max);
    }
    match config.text("enemyIsBoss").unwrap_or("Pinnacle") {
        "Pinnacle" => 84.min(max),
        "Uber" => 85.min(max),
        _ => character_level.min(max),
    }
}

/// Defenses and attack profile of the enemy, from the config (`enemyDB` of `CalcSetup`).
#[derive(Debug, Clone, Default)]
pub(super) struct Enemy {
    armor: f64,
    evasion: f64,
    /// Hit damage per type in [`DAMAGE_TYPES`] order.
    damage: [f64; 5],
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
    /// More damage that the enemy takes in percent (`-70` for an Uber Pinnacle Boss).
    damage_taken_more: f64,
    resist: [f64; 4],
    max_resist: [f64; 4],
    /// Enemy penetration of player resistances (`enemy<Type>Pen`).
    player_pen: [f64; 4],
}

/// Resistance types of [`Enemy`] in storage order.
const RESIST_TYPES: [&str; 4] = ["Fire", "Cold", "Lightning", "Chaos"];

struct BossDefaults {
    damage: [f64; 5],
    resist: [f64; 4],
    player_pen: [f64; 4],
    armor: f64,
    evasion: f64,
    damage_taken_more: f64,
}

impl BossDefaults {
    fn from_constants(boss_tier: &str, enemy_level: u32, constants: &Poe1Constants) -> Self {
        let misc = &constants.misc;
        let level = match boss_tier {
            "Pinnacle" => enemy_level.max(84),
            "Uber" => enemy_level.max(85),
            _ => enemy_level,
        }
        .min(misc.max_enemy_level);
        let tables = &constants.monster_tables;
        let base_dmg = tables.damage.at_level(level);
        let base_armor = tables.armor.at_level(level);
        let base_evasion = tables.evasion.at_level(level);
        match boss_tier {
            "None" => Self {
                damage: [round(base_dmg * 1.5), 0.0, 0.0, 0.0, 0.0],
                resist: [0.0; 4],
                player_pen: [0.0; 4],
                armor: base_armor,
                evasion: base_evasion,
                damage_taken_more: 0.0,
            },
            "Boss" => {
                let d = round(base_dmg * 1.5 * misc.std_boss_dps_mult);
                Self {
                    damage: [d, d, d, d, round(d / 2.5)],
                    resist: [40.0, 40.0, 40.0, 25.0],
                    player_pen: [0.0; 4],
                    armor: base_armor,
                    evasion: base_evasion,
                    damage_taken_more: 0.0,
                }
            }
            "Uber" => {
                let d = round(base_dmg * 1.5 * misc.uber_boss_dps_mult);
                let pen = misc.uber_boss_pen;
                let bosses = &constants.boss_stats;
                Self {
                    damage: [d, d, d, d, round(d / 4.0)],
                    resist: [50.0, 50.0, 50.0, 30.0],
                    player_pen: [pen, pen, pen, 0.0],
                    armor: round(base_armor * bosses.uber_armor_mean / 100.0),
                    evasion: round(base_evasion * bosses.uber_evasion_mean / 100.0),
                    damage_taken_more: -70.0,
                }
            }
            _ => {
                let d = round(base_dmg * 1.5 * misc.pinnacle_boss_dps_mult);
                let pen = misc.pinnacle_boss_pen;
                let bosses = &constants.boss_stats;
                Self {
                    damage: [d, d, d, d, round(d / 2.5)],
                    resist: [50.0, 50.0, 50.0, 30.0],
                    player_pen: [pen, pen, pen, 0.0],
                    armor: round(base_armor * bosses.pinnacle_armor_mean / 100.0),
                    evasion: round(base_evasion * bosses.pinnacle_evasion_mean / 100.0),
                    damage_taken_more: 0.0,
                }
            }
        }
    }
}

impl Enemy {
    /// Reads the enemy config values. The boss tier gives the defaults: upstream
    /// resets the placeholders of the build to them (`ConfigOptions.lua`, `enemyIsBoss`).
    pub(super) fn from_config(
        config: &Config,
        enemy_level: u32,
        constants: &Poe1Constants,
    ) -> Self {
        let boss_tier = config.text("enemyIsBoss").unwrap_or("Pinnacle");
        let defaults = BossDefaults::from_constants(boss_tier, enemy_level, constants);
        let crit_chance = config.input_number("enemyCritChance").unwrap_or(5.0);
        let crit_damage = config
            .input_number("enemyCritDamage")
            .unwrap_or(constants.monster.base_critical_strike_multiplier - 100.0);
        let mut enemy = Self {
            armor: config.input_number("enemyArmour").unwrap_or(defaults.armor),
            evasion: config
                .input_number("enemyEvasion")
                .unwrap_or(defaults.evasion),
            damage: Self::damage_from(config, &defaults),
            crit_chance,
            crit_damage,
            physical_overwhelm: config.input_number("enemyPhysicalOverwhelm").unwrap_or(0.0),
            damage_type: config
                .text("enemyDamageType")
                .unwrap_or("Average")
                .to_owned(),
            skill_time_ms: config.input_number("enemySpeed").unwrap_or(700.0),
            damage_taken_more: defaults.damage_taken_more,
            ..Self::default()
        };
        for (i, kind) in RESIST_TYPES.iter().enumerate() {
            enemy.resist[i] = config
                .input_number(&format!("enemy{kind}Resist"))
                .unwrap_or(defaults.resist[i]);
            enemy.max_resist[i] = if config.flag("enemyMaxResist") {
                constants.misc.enemy_max_resist
            } else {
                config
                    .input_number(&format!("enemy{kind}Resist"))
                    .unwrap_or(constants.misc.enemy_max_resist)
                    .clamp(
                        constants.misc.enemy_max_resist,
                        constants.misc.max_resist_cap,
                    )
            };
            let pen_input = format!("enemy{kind}Pen");
            enemy.player_pen[i] = config
                .input_number(&pen_input)
                .unwrap_or(defaults.player_pen[i]);
        }
        enemy
    }

    /// The numbers of the enemy options, by input name.
    pub(super) fn option_numbers(&self, level: u32) -> BTreeMap<String, f64> {
        let mut numbers = BTreeMap::from(
            [
                ("enemyLevel", f64::from(level)),
                ("enemyArmour", self.armor),
                ("enemyEvasion", self.evasion),
                ("enemyCritChance", self.crit_chance),
                ("enemyCritDamage", self.crit_damage),
                ("enemyPhysicalOverwhelm", self.physical_overwhelm),
                ("enemySpeed", self.skill_time_ms),
            ]
            .map(|(name, value)| (name.to_owned(), value)),
        );
        for (kind, value) in DAMAGE_TYPES.iter().zip(self.damage) {
            numbers.insert(format!("enemy{kind}Damage"), value);
        }
        for (i, kind) in RESIST_TYPES.iter().enumerate() {
            numbers.insert(format!("enemy{kind}Resist"), self.resist[i]);
            numbers.insert(format!("enemy{kind}Pen"), self.player_pen[i]);
        }
        numbers
    }

    /// The modifiers of the enemy for its defenses and the damage that it takes.
    pub(super) fn mods(&self) -> Vec<Mod> {
        let mut mods = vec![
            Mod::number("Armour", ModType::Base, self.armor).with_source("Config"),
            Mod::number("Evasion", ModType::Base, self.evasion).with_source("Config"),
        ];
        if self.damage_taken_more != 0.0 {
            mods.push(
                Mod::number("DamageTaken", ModType::More, self.damage_taken_more)
                    .with_source("Boss"),
            );
        }
        mods
    }

    /// The configured hit damage per type, else the damage of the boss tier.
    fn damage_from(config: &Config, defaults: &BossDefaults) -> [f64; 5] {
        let mut damage = defaults.damage;
        for (value, kind) in damage.iter_mut().zip(DAMAGE_TYPES) {
            if let Some(configured) = config.input_number(&format!("enemy{kind}Damage")) {
                *value = configured;
            }
        }
        damage
    }

    /// Hit damage of one type (`enemy<Type>Damage`), before critical strikes.
    pub(super) fn damage(&self, kind: &str) -> f64 {
        DAMAGE_TYPES
            .iter()
            .position(|k| *k == kind)
            .map_or(0.0, |index| self.damage[index])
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
        (extra, scale): (f64, f64),
    ) -> f64 {
        let i = Self::index(kind);
        fixed
            .unwrap_or((self.resist[i] + extra) * scale)
            .min(self.max_resist[i])
            .max(floor)
    }
}

#[cfg(test)]
mod tests {
    use pob_core::build_xml::BuildDocument;

    use super::*;

    #[test]
    fn level_is_capped_at_the_maximum() -> Result<(), Box<dyn std::error::Error>> {
        let constants = pob_fixtures::poe1_constants()?;
        let doc = BuildDocument::parse(
            r#"<PathOfBuilding><Build className="Witch"/><Config>
            <Input name="enemyIsBoss" string="None"/></Config></PathOfBuilding>"#,
        )?;
        let config = Config::new(doc.active_config());
        assert_eq!(level(&config, 100, &constants), 85);
        assert_eq!(level(&config, 60, &constants), 60);
        assert_eq!(level(&Config::default(), 60, &constants), 84);
        Ok(())
    }

    #[test]
    fn saved_placeholders_do_not_replace_the_defaults_of_the_boss_tier()
    -> Result<(), Box<dyn std::error::Error>> {
        let constants = pob_fixtures::poe1_constants()?;
        let doc = BuildDocument::parse(
            r#"<PathOfBuilding><Build className="Witch"/><Config>
            <Input name="enemyIsBoss" string="None"/>
            <Placeholder name="enemyLevel" number="84"/>
            <Placeholder name="enemyFireDamage" number="2241"/>
            <Placeholder name="enemyFireResist" number="50"/></Config></PathOfBuilding>"#,
        )?;
        let config = Config::new(doc.active_config());
        assert_eq!(level(&config, 60, &constants), 60);
        let enemy = Enemy::from_config(&config, 60, &constants);
        assert!(enemy.damage("Fire").abs() < f64::EPSILON);
        assert!(enemy.resist_with("Fire", 0.0, None, (0.0, 1.0)).abs() < f64::EPSILON);
        Ok(())
    }

    #[test]
    fn boss_defenses_read_the_exported_boss_stats() -> Result<(), Box<dyn std::error::Error>> {
        let constants = pob_fixtures::poe1_constants_with(serde_json::json!({
            "boss_stats": {
                "pinnacle_armor_mean": 200.0,
                "pinnacle_evasion_mean": 140.0,
                "uber_armor_mean": 180.0,
                "uber_evasion_mean": 110.0
            },
            "monster_tables": {
                "monsterArmourTable": [1000.0],
                "monsterEvasionTable": [500.0]
            }
        }))?;
        let enemy_for = |tier: &str| -> Result<Enemy, Box<dyn std::error::Error>> {
            let xml = format!(
                r#"<PathOfBuilding><Build className="Witch"/><Config>
                <Input name="enemyIsBoss" string="{tier}"/></Config></PathOfBuilding>"#
            );
            let doc = BuildDocument::parse(&xml)?;
            Ok(Enemy::from_config(
                &Config::new(doc.active_config()),
                84,
                &constants,
            ))
        };
        let pinnacle = enemy_for("Pinnacle")?;
        assert_eq!(pinnacle.armor, 2000.0);
        assert_eq!(pinnacle.evasion, 700.0);
        let uber = enemy_for("Uber")?;
        assert_eq!(uber.armor, 1800.0);
        assert_eq!(uber.evasion, 550.0);
        Ok(())
    }
}
