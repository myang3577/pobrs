//! Small outputs of `CalcPerform.lua` and `CalcDefence.lua` that only read modifiers: warcry
//! power, loot, flask and tincture effects, reservation efficiency, passive tree increases,
//! current ailment effects, and the enemy skill time.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::gear;
use super::super::output::Poe1CalcOutput;
use super::super::setup::Env;
use super::cfg;

/// Default enemy attack or cast time in milliseconds (`enemySpeed`).
const DEFAULT_ENEMY_SPEED: f64 = 700.0;
/// Ailments with the number of decimals of their current effect (`ailmentData`).
const AILMENTS: [(&str, i32); 5] = [
    ("Chill", 0),
    ("Shock", 0),
    ("Scorch", 0),
    ("Brittle", 2),
    ("Sap", 0),
];

fn player_cfg() -> EvalConfig {
    EvalConfig {
        actor: Some("player".to_owned()),
        ..EvalConfig::default()
    }
}

fn sum(env: &Env<'_>, kind: ModType, names: &[&str], cfg: &EvalConfig) -> f64 {
    env.db.sum(kind, names, cfg)
}

/// Sets the outputs that need no earlier stage.
pub(super) fn calculate(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let base = |name: &str| sum(env, ModType::Base, &[name], &cfg);
    let warcry = env
        .db
        .override_val(&["WarcryPower"], &cfg)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| base("WarcryPower"));
    out.set("WarcryPower", warcry);
    loot(env, out);
    flasks(env, out);
    out.set(
        "TinctureEffect",
        sum(env, ModType::Inc, &["TinctureEffect"], &player_cfg()),
    );
    out.set_flag(
        "GuardSkillActive",
        env.db.state.conditions.get("AffectedByGuardSkill") == Some(&true),
    );
    for pool in ["Life", "Mana"] {
        let name = format!("{pool}ReservationEfficiency");
        out.set(
            &name,
            sum(env, ModType::Inc, &[&name, "ReservationEfficiency"], &cfg),
        );
    }
    let tree = EvalConfig {
        source: Some("Tree".to_owned()),
        ..EvalConfig::default()
    };
    for (name, mods) in [
        ("Life", &["Life"][..]),
        ("Mana", &["Mana"]),
        ("Armour", &["Armour", "ArmourAndEvasion"]),
        ("Evasion", &["Evasion", "ArmourAndEvasion"]),
        ("EnergyShield", &["EnergyShield"]),
    ] {
        out.set(
            &format!("Spec:{name}Inc"),
            sum(env, ModType::Inc, mods, &tree),
        );
    }
    current_ailments(env, out);
}

/// Loot modifiers that only apply when the specific bonus is present (`CalcPerform.lua:1549`).
fn loot(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    for (name, specific, general) in [
        (
            "LootQuantityNormalEnemies",
            "LootQuantityNormalEnemies",
            "LootQuantity",
        ),
        (
            "LootRarityMagicEnemies",
            "LootRarityMagicEnemies",
            "LootRarity",
        ),
    ] {
        let specific = sum(env, ModType::Inc, &[specific], &cfg);
        let value = if specific > 0.0 {
            specific + sum(env, ModType::Inc, &[general], &cfg)
        } else {
            0.0
        };
        out.set(name, value);
    }
}

/// Flask effect and charge generation (`CalcPerform.lua:1642`).
fn flasks(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let base = |name: &str| sum(env, ModType::Base, &[name], &cfg);
    let used = gear::flasks(env.doc)
        .into_iter()
        .filter(|(_, active)| *active)
        .count();
    let empty = 5_usize.saturating_sub(used);
    let per_empty =
        base("FlaskChargesGeneratedPerEmptyFlask") * f64::from(u32::try_from(empty).unwrap_or(5));
    let total = base("FlaskChargesGenerated") + per_empty;
    out.set(
        "FlaskEffect",
        sum(env, ModType::Inc, &["FlaskEffect"], &player_cfg()),
    );
    out.set("FlaskChargeGen", total);
    out.set(
        "LifeFlaskChargeGen",
        total + base("LifeFlaskChargesGenerated"),
    );
    out.set(
        "ManaFlaskChargeGen",
        total + base("ManaFlaskChargesGenerated"),
    );
    out.set(
        "UtilityFlaskChargeGen",
        total + base("UtilityFlaskChargesGenerated"),
    );
    out.set(
        "FlaskChargeOnCritChance",
        base("FlaskChargeOnCritChance").min(100.0),
    );
}

/// `Current<Ailment>`: the effect of the ailment on the player (`CalcPerform.lua:3718`).
fn current_ailments(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    for (name, precision) in AILMENTS {
        let value = env
            .enemy_db
            .sum(ModType::Base, &[&format!("{name}Val")], &cfg())
            .max(0.0)
            .min(out.stat(&format!("Maximum{name}")));
        let scale = 10_f64.powi(precision);
        out.set(&format!("Current{name}"), (value * scale).floor() / scale);
    }
}

/// `enemySkillTime` and `EHPSurvivalTime` (`CalcDefence.lua:2993`). Needs `TotalNumberOfHits`.
pub(super) fn survival_time(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let speed = env
        .config
        .number("enemySpeed")
        .unwrap_or(DEFAULT_ENEMY_SPEED);
    let speed_inc = env.enemy_db.sum(ModType::Inc, &["Speed"], &cfg);
    let action_speed = action_speed_mod(env);
    let time = speed / (1.0 + speed_inc / 100.0) / 1000.0 / action_speed;
    out.set("enemySkillTime", time);
    out.set("EHPSurvivalTime", out.stat("TotalNumberOfHits") * time);
}

/// `calcs.actionSpeedMod` of the enemy.
fn action_speed_mod(env: &Env<'_>) -> f64 {
    let cfg = cfg();
    let db = &env.enemy_db;
    let minimum = db.max_val(&["MinimumActionSpeed"], &cfg).unwrap_or(0.0);
    let temporal = db
        .sum(ModType::Inc, &["TemporalChainsActionSpeed"], &cfg)
        .max(-TEMPORAL_CHAINS_CAP);
    let mut speed = (1.0 + (temporal + db.sum(ModType::Inc, &["ActionSpeed"], &cfg)) / 100.0)
        .max(minimum / 100.0);
    if let Some(reduction) = db.max_val(&["MaximumActionSpeedReduction"], &cfg) {
        speed = speed.min((100.0 - reduction) / 100.0);
    }
    speed
}

/// `data.misc.TemporalChainsEffectCap`.
const TEMPORAL_CHAINS_CAP: f64 = 75.0;
