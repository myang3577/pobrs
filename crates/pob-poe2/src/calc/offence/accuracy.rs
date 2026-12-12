//! Attack accuracy, hit chance, and enemy block mitigation (`CalcOffence.lua`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};

use super::super::setup::Env;
use super::skill_cfg::is_fake_hit;

/// Hit chance evaluation outputs for one weapon/spell pass.
pub(super) struct HitChanceResult {
    pub acc_hit: f64,
    pub hit_chance: f64,
    pub uncapped_acc_hit: Option<f64>,
    pub accuracy: Option<AttackAccuracy>,
    pub enemy_block: f64,
}

#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct AttackAccuracy {
    pub rating: f64,
    pub enemy_evasion: f64,
    pub hit_mod: f64,
}

/// Chance to hit an enemy with `evasion` (`calcs.hitChance`).
pub(in crate::calc) fn raw_hit_chance(acc: f64, evasion: f64, capped: bool) -> f64 {
    if acc < 0.0 {
        return 5.0;
    }
    let denom = acc + evasion * 0.3;
    if denom <= 0.0 {
        return if evasion == 0.0 { 100.0 } else { 5.0 };
    }
    let raw = (acc * 1.25 / denom * 100.0).round();
    if capped {
        raw.clamp(5.0, 100.0)
    } else {
        raw.max(5.0)
    }
}

/// Enemy block chance for an attack or spell pass (`CalcOffence.lua:2819-2823`).
pub(super) fn enemy_block_chance(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    is_attack: bool,
) -> f64 {
    let enemy_cfg = EvalConfig::default();
    if is_attack && env.enemy_db.flag(&["CannotBlockAttacks"], &enemy_cfg) || is_fake_hit(cfg) {
        return 0.0;
    }
    (env.enemy_db
        .sum(ModType::Base, &["BlockChance"], cfg)
        .min(100.0)
        - db.sum(ModType::Base, &["reduceEnemyBlock"], cfg))
    .max(0.0)
}

/// Accuracy rating, which modifiers can read (`output.Accuracy`).
pub(super) fn accuracy_rating(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let base = db.sum(ModType::Base, &["Accuracy"], cfg);
    let inc = db.sum(ModType::Inc, &["Accuracy"], cfg);
    (base * (1.0 + inc / 100.0) * db.more(&["Accuracy"], cfg))
        .floor()
        .max(0.0)
}

/// Evasion of the enemy.
pub(in crate::calc) fn enemy_evasion(env: &Env) -> f64 {
    let enemy_cfg = EvalConfig::default();
    match env.enemy_db.override_val(&["Evasion"], &enemy_cfg) {
        Some(ModValue::Number(n)) => n,
        _ => env
            .enemy_db
            .combine(&["Evasion"], &enemy_cfg)
            .round()
            .max(0.0),
    }
    .max(0.0)
}

/// Multiplier of accuracy at `distance` in tenths of a metre (`accuracyPenalty`).
pub(in crate::calc) fn distance_penalty(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    distance: f64,
) -> f64 {
    let start = env.misc.accuracy_falloff_start;
    let end = env.misc.accuracy_falloff_end;
    let max_pen = (env.misc.max_accuracy_range_penalty
        * ((1.0 + db.sum(ModType::Inc, &["AccuracyPenalty"], cfg) / 100.0)
            * db.more(&["AccuracyPenalty"], cfg)))
    .floor();
    let denom = (end - start).max(1.0);
    1.0 - ((distance.clamp(start, end) - start) / denom) * max_pen / 100.0
}

/// Attack accuracy hit chance, uncapped excess hit chance, and post-block hit chance.
/// `always_hits` is the `cannotBeEvaded` data of the skill.
pub(super) fn attack_hit_chance(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    always_hits: bool,
) -> HitChanceResult {
    let base_vs = db.sum(ModType::Base, &["Accuracy", "AccuracyVsEnemy"], cfg);
    let inc_vs = db.sum(ModType::Inc, &["Accuracy", "AccuracyVsEnemy"], cfg);
    let more_vs = db.more(&["Accuracy", "AccuracyVsEnemy"], cfg);
    let acc_base = (base_vs * (1.0 + inc_vs / 100.0) * more_vs)
        .floor()
        .max(0.0);
    let acc_vs = if db.flag(&["NoAccuracyDistancePenalty"], cfg) {
        acc_base
    } else {
        let dist = env
            .db
            .get_multiplier("enemyDistance", &EvalConfig::default());
        (acc_base * distance_penalty(env, db, cfg, dist)).floor()
    };
    let enemy_cfg = EvalConfig::default();
    let enemy_evasion = enemy_evasion(env);
    let cannot_be_evaded = always_hits
        || db.flag(&["CannotBeEvaded"], cfg)
        || env.mode.effective() && env.enemy_db.flag(&["CannotEvade"], &enemy_cfg);
    let hit_mod =
        (1.0 + db.sum(ModType::Inc, &["HitChance"], cfg) / 100.0) * db.more(&["HitChance"], cfg);
    let acc_hit = if cannot_be_evaded {
        100.0
    } else {
        (raw_hit_chance(acc_vs, enemy_evasion, true) * hit_mod).min(100.0)
    };
    let uncapped_acc_hit = db
        .flag(&["Condition:HitChanceCanExceed100"], cfg)
        .then(|| (raw_hit_chance(acc_vs, enemy_evasion, false) * hit_mod).max(acc_hit));
    let enemy_block = enemy_block_chance(env, db, cfg, true);
    HitChanceResult {
        acc_hit,
        hit_chance: acc_hit * (1.0 - enemy_block / 100.0),
        uncapped_acc_hit,
        accuracy: (!cannot_be_evaded).then_some(AttackAccuracy {
            rating: acc_vs,
            enemy_evasion,
            hit_mod,
        }),
        enemy_block,
    }
}
