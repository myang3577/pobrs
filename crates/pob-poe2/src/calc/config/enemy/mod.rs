//! Enemy configuration, boss presets, debuffs, curses, and exposure (`ConfigOptions.lua`
//! and `CalcPerform.lua` upstream).

mod ailments;
pub(in crate::calc) mod boss_skill;
pub(super) mod defaults;
pub(super) mod exposure;
pub(super) mod modifiers;

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModTag, ModType};
use pob_data_gen::constants::Poe2Constants;

pub(in crate::calc) use self::ailments::{CurrentAilments, shock_stack_count};
use crate::calc::setup::Env;

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "The level is in the range of `u32`."
)]
fn whole_level(level: f64) -> u32 {
    level.round().clamp(1.0, f64::from(u32::MAX)) as u32
}

/// Level of a Pinnacle or Uber boss without a config value.
const PINNACLE_LEVEL: u32 = 82;

/// The boss tier of the enemy.
pub(in crate::calc) fn boss_tier<'a>(env: &'a Env<'_>) -> &'a str {
    env.config.text("enemyIsBoss").unwrap_or("Pinnacle")
}

/// Whether the tier has at least [`PINNACLE_LEVEL`].
fn is_pinnacle(boss: &str) -> bool {
    matches!(boss, "Pinnacle" | "Uber")
}

/// Level of the enemy without a config value.
fn default_level(env: &Env) -> u32 {
    if is_pinnacle(boss_tier(env)) {
        PINNACLE_LEVEL
    } else {
        env.level
    }
}

/// Level of the enemy defences. A lower enemy level does not lower the defences of the boss
/// (`ConfigTab:UpdateLevel`).
pub(in crate::calc) fn defence_level(env: &Env) -> u32 {
    if is_pinnacle(boss_tier(env)) {
        env.enemy_level.max(PINNACLE_LEVEL)
    } else {
        env.enemy_level
    }
}

pub(super) fn apply_enemy_config(env: &mut Env, constants: &Poe2Constants) {
    let boss = boss_tier(env).to_owned();
    env.enemy_level = env
        .config
        .number("enemyLevel")
        .filter(|level| *level > 0.0)
        .map_or(default_level(env), whole_level)
        .min(env.misc.max_enemy_level);
    seed_enemy_base(env, constants, &boss);
}

fn seed_boss_presets(env: &mut Env, boss: &str) {
    if !matches!(boss, "Boss" | "Pinnacle" | "Uber") {
        return;
    }
    let unique = |name, kind, value| Mod::number(name, kind, value).with_source("Unique");
    let mut mods = vec![
        Mod::flag("Condition:Unique"),
        Mod::flag("Condition:RareOrUnique"),
        unique("CurseEffectOnSelf", ModType::More, -50.0),
        unique("ExposureEffectOnSelf", ModType::More, -50.0),
        unique("KnockbackDistanceOnSelf", ModType::More, -75.0),
        unique("SlowEffectOnSelf", ModType::More, -50.0),
        unique("MinimumMovementSpeed", ModType::Base, 20.0),
        unique("PoiseThreshold", ModType::More, 500.0),
    ];
    if is_pinnacle(boss) {
        mods.push(Mod::flag("Condition:PinnacleBoss"));
        mods.push(Mod::number("PoiseThreshold", ModType::More, 838.0).with_source("Xesht"));
    } else {
        mods.push(Mod::number("PoiseThreshold", ModType::More, 213.0).with_source("Map Boss"));
    }
    for m in mods {
        let m = m.with_tag(ModTag::condition("Effective"));
        env.enemy_db.add_mod(m);
    }
    env.db
        .add_mod(Mod::number("WarcryPower", ModType::Base, 20.0).with_source("Boss"));
    env.db.state.set_multiplier("EnemyPower", 20.0);
    if boss == "Uber" {
        env.enemy_db
            .add_mod(Mod::number("DamageTaken", ModType::More, -70.0).with_source("Boss"));
    }
}

fn seed_enemy_base(env: &mut Env, constants: &Poe2Constants, boss: &str) {
    let accuracy = &constants.monster_tables.accuracy;
    let acc = accuracy.at_level(env.enemy_level);
    env.enemy_db
        .add_mod(Mod::number("Accuracy", ModType::Base, acc).with_source("Base"));
    env.enemy_db.add_mod(
        Mod::flag("Condition:AgainstDamageOverTime")
            .with_source("Base")
            .with_flags(ModFlags::DOT)
            .with_tag(ModTag::ActorCondition {
                actor: Some("player".to_owned()),
                var: Some("Combat".to_owned()),
                neg: false,
            }),
    );
    super::condition_effects::add_effects(&mut env.enemy_db);
    let implied = super::condition_effects::implied_conditions();
    env.enemy_db.add_list(&implied);
    seed_boss_presets(env, boss);
    let (elemental, chaos) = default_resists(boss);
    for (input, stat, default) in [
        ("enemyFireResist", "FireResist", elemental),
        ("enemyColdResist", "ColdResist", elemental),
        ("enemyLightningResist", "LightningResist", elemental),
        ("enemyChaosResist", "ChaosResist", chaos),
    ] {
        let value = env.config.number(input).unwrap_or(default);
        env.enemy_db
            .add_mod(Mod::number(stat, ModType::Base, value).with_source("EnemyConfig"));
    }
    seed_enemy_defences(env, constants, boss);
}

/// Elemental and chaos resistance of the enemy without config values.
fn default_resists(boss: &str) -> (f64, f64) {
    let elemental = match boss {
        "Boss" => 30.0,
        "Pinnacle" | "Uber" => 50.0,
        _ => 0.0,
    };
    (elemental, 0.0)
}

/// Armour and evasion of the enemy without config values.
fn default_defences(constants: &Poe2Constants, boss: &str, level: u32) -> (f64, f64) {
    let (armour_mult, evasion_mult) = match boss {
        "Pinnacle" => (1.5, 1.249_090_909_090_909),
        "Uber" => (1.25, 1.165_714_285_714_285_7),
        _ => (1.0, 1.0),
    };
    let tables = &constants.monster_tables;
    (
        (tables.armour.at_level(level) * armour_mult).round(),
        (tables.evasion.at_level(level) * evasion_mult).round(),
    )
}

fn seed_enemy_defences(env: &mut Env, constants: &Poe2Constants, boss: &str) {
    let (armour, evasion) = default_defences(constants, boss, defence_level(env));
    let armour = env.config.number("enemyArmour").unwrap_or(armour);
    let evasion = env.config.number("enemyEvasion").unwrap_or(evasion);
    env.enemy_db.add_list(&[
        Mod::number("Armour", ModType::Base, armour).with_source("Config"),
        Mod::number("Evasion", ModType::Base, evasion).with_source("Config"),
    ]);
}

/// `skill_mods` are the modifiers of the main skill and its supports. Upstream reads the ailment
/// magnitude from the skill modifier list with the skill configuration (`CalcPerform.lua:3341`).
pub(super) fn apply_enemy_debuffs(env: &mut Env, skill_mods: &[Mod], skill_cfg: &EvalConfig) {
    let cfg = EvalConfig::default();
    let mut skill_db = ModDB::new();
    skill_db.add_list(skill_mods);
    apply_withered(env, &cfg);
    apply_armour_break(env, &cfg);
    ailments::apply_chill_and_shock(env, &cfg, skill_cfg, &skill_db);
    super::self_slows::apply_self_slows(env);
    mark_slowed(env, &cfg);
    exposure::apply_exposure_debuffs(env, &cfg);
}

fn apply_withered(env: &mut Env, cfg: &EvalConfig) {
    let stacks = env
        .enemy_db
        .get_multiplier("WitheredStack", cfg)
        .clamp(0.0, 10.0);
    if stacks <= 0.0 {
        return;
    }
    let Some(per_stack) = env.db.max_val(&["WitherEffectStack"], cfg) else {
        return;
    };
    env.enemy_db.add_mod(
        Mod::number("DamageTakenOverTime", ModType::Inc, per_stack * stacks)
            .with_source("Withered"),
    );
}

pub(super) fn apply_armour_break(env: &mut Env, cfg: &EvalConfig) {
    if !env.enemy_db.get_condition("ArmourFullyBroken", cfg) {
        return;
    }
    let inc = env.db.sum(ModType::Inc, &["FullyBrokenArmourEffect"], cfg);
    let eff = 25.0 * (1.0 + inc / 100.0);
    let stats: Vec<&str> = if env
        .db
        .flag(&["FullyBrokenArmourIncreasesAllDamageFromHits"], cfg)
    {
        vec!["DamageTaken"]
    } else {
        let elements = [
            ("ArmourBreakColdDamageTaken", "ColdDamageTaken"),
            ("ArmourBreakFireDamageTaken", "FireDamageTaken"),
            ("ArmourBreakLightningDamageTaken", "LightningDamageTaken"),
        ];
        std::iter::once("PhysicalDamageTaken")
            .chain(
                elements
                    .into_iter()
                    .filter(|(flag, _)| env.db.flag(&[flag], cfg))
                    .map(|(_, stat)| stat),
            )
            .collect()
    };
    for stat in stats {
        env.enemy_db.add_mod(
            Mod::number(stat, ModType::Inc, eff)
                .with_source("Fully Broken Armour")
                .with_flags(ModFlags::HIT),
        );
    }
}

/// `Condition:Slowed`: a negative increase of the speed of the enemy slows it
/// (`CalcPerform.lua:916-928`).
fn mark_slowed(env: &mut Env, cfg: &EvalConfig) {
    if env.enemy_db.flag(&["UnaffectedBySlows"], cfg) {
        return;
    }
    let slow: f64 = ["ActionSpeed", "MovementSpeed", "TemporalChainsActionSpeed"]
        .iter()
        .flat_map(|name| env.enemy_db.tabulate(Some(ModType::Inc), &[name], cfg))
        .filter_map(|entry| entry.value.as_number())
        .filter(|value| *value < 0.0)
        .sum();
    if slow != 0.0 {
        env.enemy_db.add_mod(Mod::flag("Condition:Slowed"));
    }
}
