//! Enemy configuration, boss presets, debuffs, curses, and exposure (`ConfigOptions.lua`
//! and `CalcPerform.lua` upstream).

pub(in crate::calc) mod boss_skill;
pub(super) mod exposure;
pub(super) mod modifiers;

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, ModValue};
use pob_data_gen::constants::Poe2Constants;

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
pub(in crate::calc) const PINNACLE_LEVEL: u32 = 82;

pub(super) fn apply_enemy_config(env: &mut Env, constants: &Poe2Constants) {
    let boss = env
        .config
        .text("enemyIsBoss")
        .unwrap_or("Pinnacle")
        .to_owned();
    let max_enemy = env.misc.max_enemy_level;
    // The tier sets the default level, and a lower level does not lower the defences of the boss
    // (`ConfigTab:UpdateLevel`).
    let is_pinnacle = matches!(boss.as_str(), "Pinnacle" | "Uber");
    let default_level = if is_pinnacle {
        PINNACLE_LEVEL
    } else {
        env.level
    };
    let enemy_level = env
        .config
        .number("enemyLevel")
        .filter(|level| *level > 0.0)
        .map_or(default_level, whole_level)
        .min(max_enemy);
    let defence_level = if is_pinnacle {
        enemy_level.max(PINNACLE_LEVEL)
    } else {
        enemy_level
    };
    env.enemy_level = enemy_level;
    seed_enemy_base(env, constants, &boss, (enemy_level, defence_level));
}

fn seed_boss_presets(env: &mut Env, boss: &str) {
    if !matches!(boss, "Boss" | "Pinnacle" | "Uber") {
        return;
    }
    env.enemy_db.state.set_condition("Unique", true);
    env.enemy_db.state.set_condition("RareOrUnique", true);
    env.enemy_db.add_list(&[
        Mod::number("CurseEffectOnSelf", ModType::More, -50.0).with_source("Unique"),
        Mod::number("ExposureEffectOnSelf", ModType::More, -50.0).with_source("Unique"),
        Mod::number("KnockbackDistanceOnSelf", ModType::More, -75.0).with_source("Unique"),
        Mod::number("SlowEffectOnSelf", ModType::More, -50.0).with_source("Unique"),
        Mod::number("MinimumMovementSpeed", ModType::Base, 20.0).with_source("Unique"),
        Mod::number("PoiseThreshold", ModType::More, 500.0).with_source("Unique"),
    ]);
    env.db
        .add_mod(Mod::number("WarcryPower", ModType::Base, 20.0).with_source("Boss"));
    env.db.state.set_multiplier("EnemyPower", 20.0);
    if boss == "Boss" {
        env.enemy_db
            .add_mod(Mod::number("PoiseThreshold", ModType::More, 213.0).with_source("Map Boss"));
    }
    if matches!(boss, "Pinnacle" | "Uber") {
        env.enemy_db.state.set_condition("PinnacleBoss", true);
        env.enemy_db
            .add_mod(Mod::number("PoiseThreshold", ModType::More, 838.0).with_source("Xesht"));
    }
    if boss == "Uber" {
        env.enemy_db
            .add_mod(Mod::number("DamageTaken", ModType::More, -70.0).with_source("Boss"));
    }
}

fn seed_enemy_base(
    env: &mut Env,
    constants: &Poe2Constants,
    boss: &str,
    (enemy_level, defence_level): (u32, u32),
) {
    let acc = constants.monster_tables.accuracy.at_level(enemy_level);
    env.enemy_db
        .add_mod(Mod::number("Accuracy", ModType::Base, acc).with_source("Base"));
    super::condition_effects::add_effects(&mut env.enemy_db);
    seed_boss_presets(env, boss);
    let default_ele = match boss {
        "Boss" => Some(30.0),
        "Pinnacle" | "Uber" => Some(50.0),
        _ => None,
    };
    for (input, stat) in [
        ("enemyFireResist", "FireResist"),
        ("enemyColdResist", "ColdResist"),
        ("enemyLightningResist", "LightningResist"),
    ] {
        if let Some(val) = env.config.number(input).or(default_ele) {
            env.enemy_db
                .add_mod(Mod::number(stat, ModType::Base, val).with_source("EnemyConfig"));
        }
    }
    let chaos =
        env.config
            .number("enemyChaosResist")
            .or(matches!(boss, "Boss" | "Pinnacle" | "Uber").then_some(0.0));
    if let Some(val) = chaos {
        env.enemy_db
            .add_mod(Mod::number("ChaosResist", ModType::Base, val).with_source("EnemyConfig"));
    }
    seed_enemy_defences(env, constants, boss, defence_level);
}

fn seed_enemy_defences(env: &mut Env, constants: &Poe2Constants, boss: &str, enemy_level: u32) {
    let (armour_mult, evasion_mult) = match boss {
        "Pinnacle" => (1.5, 1.249_090_909_090_909),
        "Uber" => (1.25, 1.165_714_285_714_285_7),
        _ => (1.0, 1.0),
    };
    let tables = &constants.monster_tables;
    let armour = env
        .config
        .number("enemyArmour")
        .unwrap_or_else(|| (tables.armour.at_level(enemy_level) * armour_mult).round());
    let evasion = env
        .config
        .number("enemyEvasion")
        .unwrap_or_else(|| (tables.evasion.at_level(enemy_level) * evasion_mult).round());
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
    apply_chill_debuff(env, &cfg, skill_cfg, &skill_db);
    apply_shock_debuff(env, &cfg, skill_cfg, &skill_db);
    super::self_slows::apply_self_slows(env);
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

fn ailment_magnitude_mult(
    env: &Env,
    skill_db: &ModDB<'_>,
    (cfg, skill_cfg): (&EvalConfig, &EvalConfig),
    enemy_stat: &str,
    self_stat: &str,
) -> f64 {
    let names = [enemy_stat, "AilmentMagnitude"];
    let player_inc =
        env.db.sum(ModType::Inc, &names, skill_cfg) + skill_db.sum(ModType::Inc, &names, skill_cfg);
    let player_more = env.db.more(&names, skill_cfg) * skill_db.more(&names, skill_cfg);
    let enemy_inc = env
        .enemy_db
        .sum(ModType::Inc, &[self_stat, "AilmentMagnitude"], cfg);
    let enemy_more = env.enemy_db.more(&[self_stat, "AilmentMagnitude"], cfg);
    ((1.0 + player_inc / 100.0) * player_more * (1.0 + enemy_inc / 100.0) * enemy_more).max(0.0)
}

fn ailment_max_limit(env: &Env, cfg: &EvalConfig, max_stat: &str, default_max: f64) -> f64 {
    match env.db.override_val(&[max_stat], cfg) {
        Some(ModValue::Number(n)) => n,
        _ => default_max + env.db.sum(ModType::Base, &[max_stat], cfg),
    }
}

struct AilmentSpec<'a> {
    condition: &'a str,
    val_stat: &'a str,
    prefix: &'a str,
    default_mag: f64,
    mag_mult: f64,
    max_limit: f64,
}

fn compute_ailment_mag(env: &mut Env, cfg: &EvalConfig, spec: &AilmentSpec<'_>) -> Option<f64> {
    let active = env.enemy_db.get_condition(spec.condition, cfg);
    let val = env.enemy_db.sum(ModType::Base, &[spec.val_stat], cfg);
    let base_key = format!("{}Base", spec.prefix);
    let over_key = format!("{}Override", spec.prefix);
    let min_key = format!("{}Minimum", spec.prefix);
    let keys = [base_key.as_str(), over_key.as_str(), min_key.as_str()];
    let has_mod = env.db.sum(ModType::Base, &keys, cfg) > 0.0;
    if !active && val <= 0.0 && !has_mod {
        return None;
    }
    let mut best = if active {
        spec.default_mag * spec.mag_mult
    } else {
        0.0
    };
    let mut minimum = 0.0_f64;
    for entry in env.db.tabulate(Some(ModType::Base), &keys, cfg) {
        let ModValue::Number(n) = entry.value else {
            continue;
        };
        let is_override = entry.source_mod.name == over_key;
        let scaled = if is_override { n } else { n * spec.mag_mult };
        if is_override {
            env.enemy_db.state.set_condition(spec.condition, true);
        }
        if entry.source_mod.name == min_key {
            minimum += scaled;
        }
        best = best.max(scaled).max(minimum);
    }
    Some(best.max(val).min(spec.max_limit).max(0.0).floor())
}

fn apply_chill_debuff(
    env: &mut Env,
    cfg: &EvalConfig,
    skill_cfg: &EvalConfig,
    skill_db: &ModDB<'_>,
) {
    let mag_mult = ailment_magnitude_mult(
        env,
        skill_db,
        (cfg, skill_cfg),
        "EnemyChillMagnitude",
        "SelfChillMagnitude",
    );
    let max_limit = ailment_max_limit(env, cfg, "ChillMax", env.game_constants.chill_max_effect);
    let spec = AilmentSpec {
        condition: "Chilled",
        val_stat: "ChillVal",
        prefix: "Chill",
        default_mag: 30.0,
        mag_mult,
        max_limit,
    };
    let Some(mag) = compute_ailment_mag(env, cfg, &spec) else {
        return;
    };
    // Stacking chill adds no slow, only the `CurrentChill` output (`CalcPerform.lua:3349`).
    if !env.db.flag(&["ChillCanStack"], cfg) {
        // The slowing potency of the enemy scales the slow but not the chill magnitude.
        let slow = mag * super::self_slows::slow_effect_on_self(&env.enemy_db);
        env.enemy_db.add_mod(
            Mod::number("ActionSpeed", ModType::Inc, -slow)
                .with_source("Chill")
                .with_tag(ModTag::condition("Chilled")),
        );
    }
    if env.db.flag(&["ChillEffectIncDamageTaken"], cfg) {
        env.enemy_db.add_mod(
            Mod::number("DamageTaken", ModType::Inc, mag)
                .with_source("Asphyxia's Wrath")
                .with_tag(ModTag::condition("Chilled")),
        );
    }
    env.enemy_db
        .add_mod(Mod::number("Multiplier:ChillEffect", ModType::Base, mag));
}

/// Stacks of Shock on the enemy, limited by `ShockStacksMax` (`CalcPerform.lua:3304`).
pub(in crate::calc) fn shock_stack_count(env: &Env, cfg: &EvalConfig) -> f64 {
    if !env.db.flag(&["ShockCanStack"], cfg) {
        return 1.0;
    }
    let max_stacks = match env.db.override_val(&["ShockStacksMax"], cfg) {
        Some(ModValue::Number(n)) => n,
        _ => env.db.sum(ModType::Base, &["ShockStacksMax"], cfg).max(1.0),
    };
    env.enemy_db
        .get_multiplier("ShockStacks", cfg)
        .min(max_stacks)
}

fn apply_shock_debuff(
    env: &mut Env,
    cfg: &EvalConfig,
    skill_cfg: &EvalConfig,
    skill_db: &ModDB<'_>,
) {
    let mag_mult = ailment_magnitude_mult(
        env,
        skill_db,
        (cfg, skill_cfg),
        "EnemyShockMagnitude",
        "SelfShockMagnitude",
    );
    let max_limit = ailment_max_limit(env, cfg, "ShockMax", 100.0);
    let base_shock = env.game_constants.base_shock_magnitude;
    let spec = AilmentSpec {
        condition: "Shocked",
        val_stat: "ShockVal",
        prefix: "Shock",
        default_mag: base_shock,
        mag_mult,
        max_limit,
    };
    let Some(mag) = compute_ailment_mag(env, cfg, &spec) else {
        return;
    };
    let stacks = shock_stack_count(env, cfg);
    env.enemy_db.add_mod(
        Mod::number("DamageTaken", ModType::Inc, mag * stacks)
            .with_source("Shock")
            .with_tag(ModTag::condition("Shocked")),
    );
    env.enemy_db.add_mod(Mod::number(
        "Multiplier:ShockEffect",
        ModType::Base,
        mag * stacks,
    ));
}
