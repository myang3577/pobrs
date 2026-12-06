//! Incoming damage profiles from `Data/BossSkills.lua`.

use pob_core::mod_db::{Mod, ModDB, ModStore, ModType};
use pob_data_gen::constants::GameConstantsBundle;

use crate::calc::config::Config;
use crate::calc::enemy::Enemy;
use crate::calc::modlib::round;
use crate::calc::weapon::DAMAGE_TYPES;

pub(in crate::calc) struct BossSkill {
    pub(in crate::calc) damage_type: &'static str,
    pub(in crate::calc) speed: f64,
    pub(in crate::calc) crit_chance: f64,
    damage: &'static [(&'static str, f64, f64)],
    penetration: Option<(&'static str, f64)>,
    damage_multiplier: f64,
    additional_stats: &'static [(&'static str, f64)],
    /// Enemy flags that let the skill bypass player avoidance and mitigation.
    bypass_flags: &'static [&'static str],
}

const UNAVOIDABLE_SPELL: &[&str] = &["CannotBeBlocked", "CannotBeDodged", "CannotBeSuppressed"];
const UNAVOIDABLE_SLAM: &[&str] = &[
    "CannotBeBlocked",
    "CannotBeDodged",
    "CannotBeEvaded",
    "CannotBeSuppressed",
];

impl BossSkill {
    fn from_config(config: &Config) -> Option<Self> {
        let name = config.text("presetBossSkills")?;
        let tier = config.text("enemyIsBoss").unwrap_or("Pinnacle");
        let uber = tier == "Uber";
        let mut skill = Self::preset(name, uber, tier == "Pinnacle")?;
        if uber {
            skill.damage_multiplier = match name {
                "Shaper Slam" => 1.666_666_666_666_7,
                "Sirus Meteor" => 1.52,
                "Maven Fireball" => 2.027_327_586_206_9,
                "Maven Memory Game" => 1.008_620_689_655_2,
                _ => 1.0,
            };
        }
        Some(skill)
    }

    fn preset(name: &str, uber: bool, pinnacle: bool) -> Option<Self> {
        Some(match name {
            "Atziri Flameblast" => Self {
                penetration: Some(("Fire", if uber || pinnacle { 10.0 } else { 8.0 })),
                ..Self::new(
                    "Spell",
                    25_000.0,
                    &[("Fire", 69.748_225_526_961, 0.348_741_127_634_81)],
                )
            },
            "Shaper Ball" => Self {
                penetration: Some(("Cold", if uber { 40.0 } else { 25.0 })),
                ..Self::new(
                    "SpellProjectile",
                    1_400.0,
                    &[("Cold", 11.668_066_430_448, 0.058_340_332_152_239)],
                )
            },
            "Shaper Slam" => Self {
                crit_chance: 0.0,
                bypass_flags: if uber { UNAVOIDABLE_SLAM } else { &[] },
                ..Self::new(
                    "Melee",
                    if uber { 1_755.0 } else { 3_510.0 },
                    &[("Physical", 12.358_683_281_257, 0.061_793_416_406_285)],
                )
            },
            "Shaper Beam" => Self {
                crit_chance: 0.0,
                ..Self::new(
                    "DamageOverTime",
                    1_000.0,
                    &[
                        ("Lightning", 12.589_581_629_68, 0.0),
                        ("Cold", 9.136_364_959_834_3, 0.0),
                        ("Fire", 11.141_451_836_499, 0.0),
                    ],
                )
            },
            "Sirus Meteor" => Self {
                additional_stats: &[
                    ("PhysicalDamageSkillConvertToChaos", 25.0),
                    ("PhysicalDamageSkillConvertToFire", 25.0),
                    ("PhysicalDamageSkillConvertToLightning", 25.0),
                ],
                ..Self::new(
                    "Spell",
                    1_500.0,
                    &[("Physical", 28.179_207_951_973, 0.140_906_383_790_39)],
                )
            },
            "Cortex Ground Degen" => Self {
                crit_chance: 0.0,
                ..Self::new(
                    "DamageOverTime",
                    1_630.0,
                    &[("Physical", 5.301_210_608_721_4, 0.0)],
                )
            },
            "Exarch Ball" => Self {
                crit_chance: 0.0,
                bypass_flags: UNAVOIDABLE_SPELL,
                ..Self::new(
                    "Spell",
                    1_000.0,
                    &[("Fire", 14.924_946_784_635, 0.074_624_733_923_175)],
                )
            },
            "Eater Beam" => Self::new(
                "Spell",
                2_500.0,
                &[("Lightning", 12.164_923_902_598, 0.243_298_478_051_97)],
            ),
            "Maven Fireball" => Self {
                penetration: uber.then_some(("Fire", 30.0)),
                ..Self::new(
                    "SpellProjectile",
                    3_000.0,
                    &[("Fire", 14.977_416_270_256, 0.074_887_081_351_278)],
                )
            },
            "Maven Memory Game" => Self {
                bypass_flags: UNAVOIDABLE_SPELL,
                additional_stats: &[
                    ("PhysicalDamageSkillConvertToCold", 100.0),
                    ("PhysicalDamageSkillConvertToFire", 100.0),
                    ("PhysicalDamageSkillConvertToLightning", 100.0),
                ],
                ..Self::new(
                    "Spell",
                    7_500.0,
                    &[("Physical", 26.072_726_362_104, 0.130_363_631_810_52)],
                )
            },
            _ => return None,
        })
    }

    const fn new(
        damage_type: &'static str,
        speed: f64,
        damage: &'static [(&'static str, f64, f64)],
    ) -> Self {
        Self {
            damage_type,
            speed,
            crit_chance: 5.0,
            damage,
            penetration: None,
            damage_multiplier: 1.0,
            additional_stats: &[],
            bypass_flags: &[],
        }
    }

    /// Resolves the incoming damage per type from the monster damage table `base`.
    ///
    /// Without the table, the saved placeholders hold the preset damage.
    pub(in crate::calc) fn damage(&self, config: &Config, base: Option<f64>) -> [f64; 5] {
        let roll = config
            .number("enemyDamageRollRange")
            .unwrap_or(70.0)
            .clamp(0.0, 100.0);
        DAMAGE_TYPES.map(|kind| {
            let name = format!("enemy{kind}Damage");
            let Some(base) = base else {
                return config.number(&name).unwrap_or(0.0);
            };
            config.input_number(&name).unwrap_or_else(|| {
                self.damage
                    .iter()
                    .find(|&&(name, _, _)| name == kind)
                    .map_or(0.0, |&(_, min, step)| {
                        round(base * (min + roll * step) * self.damage_multiplier)
                    })
            })
        })
    }

    pub(in crate::calc) fn penetration(&self, kind: &str) -> f64 {
        self.penetration
            .filter(|&(name, _)| name == kind)
            .map_or(0.0, |(_, value)| value)
    }

    fn add_mods(&self, db: &mut ModDB<'_>, enemy_db: &mut ModDB<'_>, config: &Config) {
        db.add_mod(Mod::flag("BossSkillActive").with_source("Config"));
        for &(name, amount) in self.additional_stats {
            enemy_db.add_mod(
                Mod::number(name, ModType::Base, amount).with_source("BossSkillAdditionalData"),
            );
        }
        for &name in self.bypass_flags {
            enemy_db.add_mod(Mod::flag(name).with_source("BossSkillAdditionalData"));
        }
        if config.text("presetBossSkills") == Some("Atziri Flameblast")
            && matches!(
                config.text("enemyIsBoss").unwrap_or("Pinnacle"),
                "Pinnacle" | "Uber"
            )
        {
            enemy_db.add_mod(
                Mod::number("Damage", ModType::Inc, 60.0).with_source("Alluring Abyss Map Mod"),
            );
        }
    }
}

/// Resolves the selected incoming hit profile and adds its modifiers to the two actors.
pub(super) fn setup(
    db: &mut ModDB<'_>,
    enemy_db: &mut ModDB<'_>,
    config: &Config,
    level: u32,
    constants: Option<&GameConstantsBundle>,
) -> Enemy {
    let preset = BossSkill::from_config(config);
    if let Some(skill) = &preset {
        skill.add_mods(db, enemy_db, config);
    }
    Enemy::from_config_with_constants(config, level, constants, preset.as_ref())
}

#[cfg(test)]
mod tests {
    use pob_core::build_xml::BuildDocument;

    use super::{BossSkill, Config};

    #[test]
    fn damage_keeps_saved_placeholders_without_the_monster_damage_table()
    -> Result<(), Box<dyn std::error::Error>> {
        let doc = BuildDocument::parse(
            r#"<PathOfBuilding><Build level="90" className="Witch"/><Config><ConfigSet id="1">
            <Input name="presetBossSkills" string="Eater Beam"/>
            <Placeholder name="enemyLightningDamage" number="5000"/>
            </ConfigSet></Config></PathOfBuilding>"#,
        )?;
        let config = Config::from_document(&doc);
        let skill = BossSkill::from_config(&config).ok_or("missing preset")?;
        // The saved placeholder wins only when the table is missing; 70% roll gives 2920.
        assert_eq!(skill.damage(&config, None), [0.0, 5000.0, 0.0, 0.0, 0.0]);
        let [_, lightning, ..] = skill.damage(&config, Some(100.0));
        assert!((lightning - 2920.0).abs() < f64::EPSILON);
        Ok(())
    }
}
