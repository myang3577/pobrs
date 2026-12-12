//! Chill and Shock of the player on the enemy (`CalcPerform.lua:3339-3448` upstream).

use pob_core::mod_db::{
    EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, ModValue, MultiplierTag,
};

use crate::calc::setup::Env;

/// The Chill and Shock magnitudes of the player on the enemy (`CurrentChill` and `CurrentShock`).
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct CurrentAilments {
    pub chill: f64,
    pub shock: f64,
}

/// Applies the Chill and Shock of the player, then raises the `ChillEffect` and `ShockEffect`
/// multipliers of the enemy to them (`CalcPerform.lua:3440-3448`).
pub(super) fn apply_chill_and_shock(
    env: &mut Env,
    cfg: &EvalConfig,
    skill_cfg: &EvalConfig,
    skill_db: &ModDB<'_>,
) {
    apply_chill_debuff(env, cfg, skill_cfg, skill_db);
    apply_shock_debuff(env, cfg, skill_cfg, skill_db);
    let current = env.current_ailments;
    raise_multiplier(env, cfg, "Multiplier:ChillEffect", current.chill);
    raise_multiplier(env, cfg, "Multiplier:ShockEffect", current.shock);
}

fn raise_multiplier(env: &mut Env, cfg: &EvalConfig, name: &str, current: f64) {
    let existing = env.enemy_db.sum(ModType::Base, &[name], cfg);
    if existing < current {
        env.enemy_db
            .add_mod(Mod::number(name, ModType::Base, current - existing));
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
    let player_db = env.with_enemy();
    let player_inc = player_db.sum(ModType::Inc, &names, skill_cfg)
        + skill_db.sum(ModType::Inc, &names, skill_cfg);
    let player_more = player_db.more(&names, skill_cfg) * skill_db.more(&names, skill_cfg);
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
    // Upstream runs the block of the ailment in every build: its test of the sum is true at 0.
    if already_applied(env, cfg, "Chilled") {
        return;
    }
    let mag = compute_ailment_mag(env, cfg, &spec);
    env.current_ailments.chill = match mag {
        Some(mag) if env.db.flag(&["ChillCanStack"], cfg) => mag * chill_stacks(env, cfg),
        Some(mag) => mag,
        None => 0.0,
    };
    mark_applied(env, "Chilled");
    let Some(mag) = mag else {
        return;
    };
    // The stacks of Shock, not of Chill, scale the slow of a Chill that can stack
    // (`CalcPerform.lua:3352`).
    let stacks = if env.db.flag(&["ChillCanStack"], cfg) {
        limited_shock_stacks(env, cfg)
    } else {
        1.0
    };
    if stacks > 0.0 {
        // The slowing potency of the enemy scales the slow but not the chill magnitude.
        let slow = mag * super::super::self_slows::slow_effect_on_self(&env.enemy_db) * stacks;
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
}

/// Stacks of Chill on the enemy, up to `ChillStacksMax` (`CalcPerform.lua:3350`).
fn chill_stacks(env: &Env, cfg: &EvalConfig) -> f64 {
    let max_stacks = match env.db.override_val(&["ChillStacksMax"], cfg) {
        Some(ModValue::Number(n)) => n,
        _ => env.db.sum(ModType::Base, &["ChillStacksMax"], cfg),
    };
    env.enemy_db
        .get_multiplier("ChillStacks", cfg)
        .min(max_stacks)
}

/// Stacks of Shock on the enemy, limited by `ShockStacksMax` (`CalcPerform.lua:3304`).
pub(in crate::calc) fn shock_stack_count(env: &Env, cfg: &EvalConfig) -> f64 {
    if env.db.flag(&["ShockCanStack"], cfg) {
        limited_shock_stacks(env, cfg)
    } else {
        1.0
    }
}

fn limited_shock_stacks(env: &Env, cfg: &EvalConfig) -> f64 {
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
    // Upstream runs the block of the ailment in every build: its test of the sum is true at 0.
    if already_applied(env, cfg, "Shocked") {
        return;
    }
    let mag = compute_ailment_mag(env, cfg, &spec);
    env.current_ailments.shock = mag.map_or(0.0, |mag| mag * shock_stack_count(env, cfg));
    mark_applied(env, "Shocked");
    let Some(mag) = mag else {
        return;
    };
    if env.db.flag(&["ShockCanStack"], cfg) {
        // The stacks scale the modifiers through a multiplier (`CalcPerform.lua:3370`).
        let limit = match env.db.override_val(&["ShockStacksMax"], cfg) {
            Some(ModValue::Number(n)) => n,
            _ => env.db.sum(ModType::Base, &["ShockStacksMax"], cfg),
        };
        let stacked = |name: &str, source: &str| {
            Mod::number(name, ModType::Inc, mag)
                .with_source(source)
                .with_tag(ModTag::condition("Shocked"))
                .with_tag(ModTag::Multiplier(MultiplierTag {
                    var: "ShockStacks".to_owned(),
                    limit: Some(limit),
                    ..MultiplierTag::default()
                }))
        };
        env.enemy_db.add_mod(stacked("DamageTaken", "Shock"));
        env.enemy_db
            .add_mod(stacked("DamageTakenByShock", "Shock Stacks"));
    } else {
        env.enemy_db.add_mod(
            Mod::number("DamageTaken", ModType::Inc, mag)
                .with_source("Shock")
                .with_tag(ModTag::condition("Shocked")),
        );
    }
}

/// The ailment of the player is already on the enemy: upstream does not apply it again
/// (`CalcPerform.lua:3398`).
fn already_applied(env: &Env, cfg: &EvalConfig, condition: &str) -> bool {
    env.enemy_db
        .flag(&[&format!("Condition:Already{condition}")], cfg)
}

/// `Condition:Already<condition>`: the enemy has the ailment of the player
/// (`CalcPerform.lua:3436`).
fn mark_applied(env: &mut Env, condition: &str) {
    env.enemy_db.add_mod(
        Mod::flag(&format!("Condition:Already{condition}")).with_tag(ModTag::condition(condition)),
    );
}
