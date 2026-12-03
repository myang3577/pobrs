//! Enemy configuration, boss presets, debuffs, curses, and exposure (`ConfigOptions.lua`
//! and `CalcPerform.lua` upstream).

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModTag, ModType, ModValue};
use pob_data_gen::constants::GameConstantsBundle;

use super::super::setup::Env;

pub(super) fn apply_enemy_config(env: &mut Env, constants: Option<&GameConstantsBundle>) {
    let boss = env
        .config
        .text("enemyIsBoss")
        .unwrap_or("Pinnacle")
        .to_owned();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Level clamped."
    )]
    let max_enemy = env.misc("MaxEnemyLevel", 85.0) as u32;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Level clamped."
    )]
    let enemy_level = match boss.as_str() {
        "Pinnacle" | "Uber" => env
            .config
            .number("enemyLevel")
            .map_or(82, |n| (n.round() as u32).max(82).min(max_enemy)),
        _ => env.config.number("enemyLevel").map_or_else(
            || env.level.min(max_enemy),
            |n| (n.round() as u32).clamp(1, max_enemy),
        ),
    };
    env.enemy_level = enemy_level;
    seed_enemy_base(env, constants, &boss, enemy_level);
    apply_enemy_inputs(env);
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
    constants: Option<&GameConstantsBundle>,
    boss: &str,
    enemy_level: u32,
) {
    let acc = constants
        .and_then(|c| c.monster_stat_at_level("monsterAccuracyTable", enemy_level))
        .unwrap_or(0.0);
    env.enemy_db.add_list(&[
        Mod::number("Accuracy", ModType::Base, acc).with_source("Base"),
        Mod::number("DamageTaken", ModType::Inc, 10.0)
            .with_source("Base")
            .with_tag(ModTag::condition("Intimidated")),
        Mod::number("DamageTaken", ModType::Inc, 10.0)
            .with_source("Base")
            .with_flags(ModFlags::SPELL)
            .with_tag(ModTag::condition("Unnerved")),
        Mod::number("Evasion", ModType::Inc, -15.0)
            .with_source("Base")
            .with_tag(ModTag::condition("Maimed")),
        Mod::number("Evasion", ModType::More, -20.0)
            .with_source("Base")
            .with_tag(ModTag::condition("Blinded")),
        Mod::number("Accuracy", ModType::More, -20.0)
            .with_source("Base")
            .with_tag(ModTag::condition("Blinded")),
    ]);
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
    seed_enemy_defences(env, constants, boss, enemy_level);
}

fn seed_enemy_defences(
    env: &mut Env,
    constants: Option<&GameConstantsBundle>,
    boss: &str,
    enemy_level: u32,
) {
    let (armour_mult, evasion_mult) = match boss {
        "Pinnacle" => (1.5, 1.249_090_909_090_909),
        "Uber" => (1.25, 1.165_714_285_714_285_7),
        _ => (1.0, 1.0),
    };
    let armour = env.config.number("enemyArmour").or_else(|| {
        constants
            .and_then(|c| c.monster_stat_at_level("monsterArmourTable", enemy_level))
            .map(|base| (base * armour_mult).round())
    });
    if let Some(val) = armour {
        env.enemy_db
            .add_mod(Mod::number("Armour", ModType::Base, val).with_source("Config"));
    }
    let evasion = env.config.number("enemyEvasion").or_else(|| {
        constants
            .and_then(|c| c.monster_stat_at_level("monsterEvasionTable", enemy_level))
            .map(|base| (base * evasion_mult).round())
    });
    if let Some(val) = evasion {
        env.enemy_db
            .add_mod(Mod::number("Evasion", ModType::Base, val).with_source("Config"));
    }
}

fn apply_enemy_scalars(env: &mut Env) {
    if let Some(val) = env.config.number("enemyPhysicalReduction") {
        env.enemy_db.add_mod(
            Mod::number("PhysicalDamageReduction", ModType::Base, val).with_source("EnemyConfig"),
        );
    }
    if env.config.flag("enemyMaxResist") == Some(true) {
        env.enemy_db
            .add_mod(Mod::flag("DoNotChangeMaxResFromConfig").with_source("EnemyConfig"));
    }
    if let Some(val) = env.config.number("enemyBlockChance") {
        env.enemy_db
            .add_mod(Mod::number("BlockChance", ModType::Base, val).with_source("Config"));
    }
    if let Some(dist) = env.config.number("enemyDistance") {
        env.db.state.set_multiplier("enemyDistance", dist);
    }
    if let Some(stacks) = env.config.number("ShockStacks") {
        env.enemy_db.state.set_multiplier("ShockStacks", stacks);
    }
    if let Some(val) = env.config.number("conditionShockEffect") {
        env.enemy_db.add_mod(
            Mod::number("ShockVal", ModType::Base, val)
                .with_source("Shock")
                .with_tag(ModTag::condition("ShockedConfig")),
        );
    }
    if let Some(stacks) = env.config.number("multiplierWitheredStackCount") {
        env.enemy_db.state.set_multiplier("WitheredStack", stacks);
    }
}

fn apply_enemy_inputs(env: &mut Env) {
    apply_enemy_scalars(env);
    let delirium = env.config.text("deliriousPercentage");
    if let Some((taken, dmg)) = match delirium {
        Some("20Percent") => Some((-16.0, 6.0)),
        Some("40Percent") => Some((-32.0, 12.0)),
        Some("60Percent") => Some((-48.0, 18.0)),
        Some("80Percent") => Some((-64.0, 24.0)),
        Some("100Percent") => Some((-80.0, 30.0)),
        _ => None,
    } {
        env.enemy_db
            .add_mod(Mod::number("DamageTaken", ModType::More, taken).with_source("Delirious"));
        env.enemy_db
            .add_mod(Mod::number("Damage", ModType::Inc, dmg).with_source("Delirious"));
    }
    for (flag, stat) in [
        ("conditionEnemyFireExposure", "FireExposure"),
        ("conditionEnemyColdExposure", "ColdExposure"),
        ("conditionEnemyLightningExposure", "LightningExposure"),
    ] {
        if env.config.flag(flag) == Some(true) {
            env.enemy_db
                .add_mod(Mod::number(stat, ModType::Base, 20.0).with_source("Config"));
        }
    }
    if env.config.flag("conditionEnemyCriticalWeakness") == Some(true) {
        let stacks = env
            .config
            .number("enemyCriticalWeaknessStacks")
            .unwrap_or(20.0)
            .clamp(0.0, 20.0);
        env.enemy_db.add_mod(
            Mod::number("SelfCritChance", ModType::Base, stacks / 2.0)
                .with_source("Critical Weakness"),
        );
    }
    for (flag, stat, src) in [
        (
            "conditionEnemyCoveredInAsh",
            "FireDamageTaken",
            "Covered in Ash",
        ),
        (
            "conditionEnemyCoveredInFrost",
            "ColdDamageTaken",
            "Covered in Frost",
        ),
    ] {
        if env.config.flag(flag) == Some(true) {
            env.enemy_db
                .add_mod(Mod::number(stat, ModType::Inc, 20.0).with_source(src));
        }
    }
    if env.config.flag("conditionEnemyArmourBroken") == Some(true) {
        let break_val = env.config.number("multiplierArmourBreak").unwrap_or(0.0);
        if break_val < 1.0 {
            env.enemy_db.state.set_condition("ArmourFullyBroken", true);
            env.enemy_db.add_mod(
                Mod::new("Armour", ModType::Override, ModValue::Number(0.0))
                    .with_source("ArmourBreak"),
            );
        } else {
            env.enemy_db.state.set_condition("ArmourBroken", true);
            env.enemy_db.add_mod(
                Mod::number("Armour", ModType::Base, -break_val).with_source("ArmourBreak"),
            );
        }
    }
}

pub(super) fn apply_enemy_debuffs(env: &mut Env) {
    let cfg = EvalConfig::default();
    apply_withered(env, &cfg);
    apply_armour_break(env, &cfg);
    apply_shock_debuff(env, &cfg);
    apply_exposure_debuffs(env, &cfg);
}

fn apply_withered(env: &mut Env, cfg: &EvalConfig) {
    let stacks = env
        .enemy_db
        .state
        .multipliers
        .get("WitheredStack")
        .copied()
        .unwrap_or(0.0)
        .clamp(0.0, 10.0);
    if stacks <= 0.0 {
        return;
    }
    let per_stack = env.db.max_val(&["WitherEffectStack"], cfg).unwrap_or(5.0);
    env.enemy_db.add_mod(
        Mod::number("ChaosDamageTaken", ModType::Inc, per_stack * stacks).with_source("Withered"),
    );
}

fn apply_armour_break(env: &mut Env, cfg: &EvalConfig) {
    if env.enemy_db.state.conditions.get("ArmourFullyBroken") != Some(&true) {
        return;
    }
    let inc = env.db.sum(ModType::Inc, &["FullyBrokenArmourEffect"], cfg);
    let eff = 20.0 * (1.0 + inc / 100.0);
    let stat = if env
        .db
        .flag(&["FullyBrokenArmourIncreasesAllDamageFromHits"], cfg)
    {
        "DamageTaken"
    } else {
        "PhysicalDamageTaken"
    };
    env.enemy_db.add_mod(
        Mod::number(stat, ModType::Inc, eff)
            .with_source("Fully Broken Armour")
            .with_flags(ModFlags::HIT),
    );
}

fn shock_magnitude_mult(env: &Env, cfg: &EvalConfig) -> f64 {
    let player_inc = env.db.sum(
        ModType::Inc,
        &["EnemyShockMagnitude", "AilmentMagnitude"],
        cfg,
    );
    let player_more = env
        .db
        .more(&["EnemyShockMagnitude", "AilmentMagnitude"], cfg);
    let enemy_inc = env.enemy_db.sum(
        ModType::Inc,
        &["SelfShockMagnitude", "AilmentMagnitude"],
        cfg,
    );
    let enemy_more = env
        .enemy_db
        .more(&["SelfShockMagnitude", "AilmentMagnitude"], cfg);
    ((1.0 + player_inc / 100.0) * player_more * (1.0 + enemy_inc / 100.0) * enemy_more).max(0.0)
}

fn shock_max_limit(env: &Env, cfg: &EvalConfig) -> f64 {
    match env.db.override_val(&["ShockMax"], cfg) {
        Some(ModValue::Number(n)) => n,
        _ => 100.0 + env.db.sum(ModType::Base, &["ShockMax"], cfg),
    }
}

fn shock_stack_count(env: &Env, cfg: &EvalConfig) -> f64 {
    if !env.db.flag(&["ShockCanStack"], cfg) {
        return 1.0;
    }
    let max_stacks = match env.db.override_val(&["ShockStacksMax"], cfg) {
        Some(ModValue::Number(n)) => n,
        _ => env.db.sum(ModType::Base, &["ShockStacksMax"], cfg).max(1.0),
    };
    env.enemy_db
        .state
        .multipliers
        .get("ShockStacks")
        .copied()
        .unwrap_or(1.0)
        .min(max_stacks)
}

fn apply_shock_debuff(env: &mut Env, cfg: &EvalConfig) {
    let shocked = env.enemy_db.state.conditions.get("Shocked") == Some(&true);
    let shock_val = env.enemy_db.sum(ModType::Base, &["ShockVal"], cfg);
    let has_shock_mod = env.db.sum(
        ModType::Base,
        &["ShockBase", "ShockOverride", "ShockMinimum"],
        cfg,
    ) > 0.0;
    if !shocked && shock_val <= 0.0 && !has_shock_mod {
        return;
    }
    let mag_mult = shock_magnitude_mult(env, cfg);
    let base_shock = env.game_const("BaseShockMagnitude", 20.0);
    let mut best = if shocked { base_shock * mag_mult } else { 0.0 };
    let mut minimum = 0.0_f64;
    for entry in env.db.tabulate(
        Some(ModType::Base),
        &["ShockBase", "ShockOverride", "ShockMinimum"],
        cfg,
    ) {
        let ModValue::Number(val) = entry.value else {
            continue;
        };
        let is_override = entry.source_mod.name == "ShockOverride";
        let scaled = if is_override { val } else { val * mag_mult };
        if is_override {
            env.enemy_db.state.set_condition("Shocked", true);
        }
        if entry.source_mod.name == "ShockMinimum" {
            minimum += scaled;
        }
        best = best.max(scaled).max(minimum);
    }
    let mag = best
        .max(shock_val)
        .min(shock_max_limit(env, cfg))
        .max(0.0)
        .floor();
    let stacks = shock_stack_count(env, cfg);
    env.enemy_db.add_mod(
        Mod::number("DamageTaken", ModType::Inc, mag * stacks)
            .with_source("Shock")
            .with_tag(ModTag::condition("Shocked")),
    );
}

fn apply_exposure_debuffs(env: &mut Env, cfg: &EvalConfig) {
    let exp_mult = env.enemy_db.more(&["ExposureEffectOnSelf"], cfg);
    let exposure_min = match env.db.override_val(&["ExposureMin"], cfg) {
        Some(ModValue::Number(n)) => Some(n),
        _ => None,
    };
    for element in ["Fire", "Cold", "Lightning"] {
        let stat = format!("{element}Exposure");
        let extra = env.db.sum(
            ModType::Base,
            &["ExtraExposure", &format!("Extra{stat}")],
            cfg,
        );
        let inc = env.db.sum(ModType::Inc, &[&format!("{stat}Effect")], cfg);
        let mut mag = 0.0_f64;
        for entry in env.enemy_db.tabulate(Some(ModType::Base), &[&stat], cfg) {
            if let ModValue::Number(val) = entry.value {
                let scaled = ((val + extra) * (1.0 + inc / 100.0) * exp_mult).floor();
                mag = mag.max(scaled);
            }
        }
        if mag > 0.0 {
            if let Some(min_exp) = exposure_min {
                mag = mag.max(min_exp);
            }
            env.enemy_db
                .state
                .set_condition(&format!("Has{stat}"), true);
            env.enemy_db.state.set_condition("HasExposure", true);
            env.db.state.set_condition("AppliedExposureRecently", true);
            env.enemy_db.add_mod(
                Mod::number(&format!("{element}Resist"), ModType::Base, -mag)
                    .with_source("Exposure"),
            );
        }
    }
}
