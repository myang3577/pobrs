//! The breakdowns of the non-damaging ailments of a pass: their chances, source damage, effects
//! by ailment threshold, and durations (`CalcOffence.lua:5382-5564`).

use pob_core::breakdown::ailment::{AilmentDuration, Application, EffectTable};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::ailments::HitState;
use super::super::skill::MainSkill;
use super::super::timing;
use super::misc::average_source_damage;
use crate::calc::breakdown::calcs::offense::ailments::{self as breakdown, non_damaging};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// The ailment threshold of the enemy, and the kind of the enemy (`enemyIsBoss`).
fn enemy_threshold<'e>(env: &'e Env<'_>) -> (f64, &'e str) {
    let level = env.enemy_level;
    let kind = env.config.text("enemyIsBoss").unwrap_or("Pinnacle");
    let boss = kind != "None";
    let map = &env.constants.map_level_multipliers;
    let (life, ailment) = match (level >= 66, boss) {
        (true, true) => (
            map.boss_life.at_level(level),
            map.boss_ailment.at_level(level),
        ),
        (true, false) => (map.life.at_level(level), 1.0),
        _ => (1.0, 1.0),
    };
    // The boss configurations add `AilmentThreshold` more modifiers (`ConfigOptions.lua:2152`).
    let tier = match kind {
        "Boss" => 1.0 + 488.0 / 100.0,
        "Pinnacle" | "Uber" => 1.0 + 404.0 / 100.0,
        _ => 1.0,
    };
    let global = EvalConfig::default();
    let threshold = env
        .constants
        .monster_tables
        .ailment_threshold
        .at_level(level)
        * if boss { 7.68 } else { 1.0 }
        * life
        * env.enemy_db.more(&["Life"], &global)
        * ailment
        * env.enemy_db.more(&["AilmentThreshold"], &global)
        * tier;
    (threshold, kind)
}

/// Whether the effect of an ailment adds to the effect on the enemy.
#[derive(Clone, Copy)]
enum Ramping {
    Always,
    Never,
    /// With Bonechill.
    Bonechill,
}

/// The rules of the effect of a non-damaging ailment (`data.nonDamagingAilment` and the
/// `ailments` table of `CalcOffence.lua:5395`).
struct EffectRule {
    name: &'static str,
    associated: &'static str,
    /// Minimum, maximum, decimal places, and base duration.
    limits: (f64, f64, i32, f64),
    effects: &'static [f64],
    /// Effect for a hit that deals as much damage as the ailment threshold.
    scale: f64,
    ramping: Ramping,
}

const EFFECT_RULES: [EffectRule; 5] = [
    EffectRule {
        name: "Chill",
        associated: "Cold",
        limits: (5.0, 30.0, 0, 2.0),
        effects: &[10.0, 20.0],
        scale: 50.0,
        ramping: Ramping::Bonechill,
    },
    EffectRule {
        name: "Shock",
        associated: "Lightning",
        limits: (5.0, 50.0, 0, 2.0),
        effects: &[10.0, 20.0, 40.0],
        scale: 50.0,
        ramping: Ramping::Always,
    },
    EffectRule {
        name: "Scorch",
        associated: "Fire",
        limits: (0.0, 30.0, 0, 4.0),
        effects: &[5.0, 10.0, 20.0],
        scale: 50.0,
        ramping: Ramping::Always,
    },
    EffectRule {
        name: "Brittle",
        associated: "Cold",
        limits: (0.0, 6.0, 2, 4.0),
        effects: &[2.0, 4.0],
        scale: 10.0,
        ramping: Ramping::Always,
    },
    EffectRule {
        name: "Sap",
        associated: "Lightning",
        limits: (0.0, 20.0, 0, 4.0),
        effects: &[5.0, 10.0],
        scale: 100.0 / 3.0,
        ramping: Ramping::Never,
    },
];

/// The ailments on the enemy before the skill: the maximum and the current effect of each
/// non-damaging ailment of [`EFFECT_RULES`], and whether chill has Bonechill.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc::offense) struct EnemyAilments {
    limits: [(Option<f64>, f64); 5],
    bonechill: bool,
}

impl EnemyAilments {
    /// Reads the ailments from the outputs of the player.
    pub(in crate::calc::offense) fn read(out: &Poe1CalcOutput) -> Self {
        let limits = EFFECT_RULES.map(|rule| {
            let maximum = out.stats.get(&format!("Maximum{}", rule.name)).copied();
            (maximum, out.stat(&format!("Current{}", rule.name)))
        });
        let bonechill = out.flags.get("HasBonechill").copied().unwrap_or(false);
        Self { limits, bonechill }
    }
}

/// The application of the source damage of a non-damaging ailment of a pass.
fn application(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    (ailment, associated): (&str, &str),
    out: &Poe1CalcOutput,
) -> Application {
    Application {
        chances: (
            out.stat(&format!("{ailment}ChanceOnHit")),
            out.stat(&format!("{ailment}ChanceOnCrit")),
        ),
        crit_chance: out.stat("CritChance"),
        damage: average_source_damage(db, cfg, (ailment, associated), out),
        source_mult: db.more(&[&format!("{ailment}AsThoughDealing")], cfg),
    }
}

/// Writes the breakdowns of the non-damaging ailments of a pass.
pub(in crate::calc::offense) fn record(
    env: &Env<'_>,
    (skill, db, cfg): (&MainSkill<'_>, &dyn ModStore, &EvalConfig),
    (state, enemy): (&HitState<'_>, EnemyAilments),
    out: &mut Poe1CalcOutput,
) {
    if skill.has_type("ChillingArea") || skill.has_type("NonHitChill") {
        dot_chill(db, cfg, out);
    }
    freeze(db, cfg, state, out);
    let crits_only = state.pass.crits_only && !db.flag(&["AilmentsAreNeverFromCrit"], cfg);
    let mut ailment_cfg = cfg.clone();
    ailment_cfg
        .conditions
        .insert("CriticalStrike".to_owned(), crits_only);
    let threshold = enemy_threshold(env);
    for (rule, limits) in EFFECT_RULES.iter().zip(enemy.limits) {
        let chance = |stat: &str| out.stat(&format!("{}{stat}", rule.name));
        if chance("ChanceOnHit") + chance("ChanceOnCrit") <= 0.0 {
            continue;
        }
        if let Some(b) = out.skill_breakdown() {
            breakdown::mode(b, &format!("{}EffectMod", rule.name), state.pass);
        }
        let app = application(db, &ailment_cfg, (rule.name, rule.associated), out);
        if let Some(b) = out.breakdown() {
            breakdown::application(b, state.pass, rule.name, &app);
        }
        let damage = app.base() * app.source_mult;
        if damage > 0.0 {
            let ramping = match rule.ramping {
                Ramping::Always => true,
                Ramping::Never => false,
                Ramping::Bonechill => enemy.bonechill,
            };
            let effects = (limits, ramping, threshold);
            effect_breakdowns(env, (db, cfg), (rule, effects), (state, damage), out);
        }
    }
}

/// The maximum and the current effect on the enemy, whether the effect ramps, and the ailment
/// threshold and the kind of the enemy.
type EffectState<'k> = ((Option<f64>, f64), bool, (f64, &'k str));

/// The effect table and the duration of one non-damaging ailment.
fn effect_breakdowns(
    env: &Env<'_>,
    (db, cfg): (&dyn ModStore, &EvalConfig),
    (rule, (limits, ramping, threshold)): (&EffectRule, EffectState<'_>),
    (state, damage): (&HitState<'_>, f64),
    out: &mut Poe1CalcOutput,
) {
    let name = rule.name;
    let (min, max, precision, base) = rule.limits;
    let maximum = limits.0.unwrap_or(max);
    let current = limits.1.min(maximum).max(0.0);
    let global = EvalConfig::default();
    let desired = env
        .enemy_db
        .sum(ModType::Base, &[&format!("Desired{name}Val")], &global)
        .min(maximum)
        .max(0.0);
    let effect_mod = out.stat(&format!("{name}EffectMod"));
    let scale = rule.scale;
    let thresh = |value: f64| damage * (scale * effect_mod / value).powf(2.5);
    let table = EffectTable {
        ailment: name,
        effects: rule.effects,
        limits: [min, maximum, current, desired],
        precision,
        ramping,
        threshold,
        enemy_effect: scale * (damage / threshold.0).powf(0.4) * effect_mod,
        thresh: &thresh,
        footer: None,
    };
    let total = out.stat(&format!("{name}Duration"));
    let player = [
        format!("Enemy{name}Duration"),
        "EnemyElementalAilmentDuration".to_owned(),
        "EnemyAilmentDuration".to_owned(),
    ];
    let enemy = [
        format!("Self{name}Duration"),
        "SelfElementalAilmentDuration".to_owned(),
        "SelfAilmentDuration".to_owned(),
    ];
    let player: Vec<&str> = player.iter().map(String::as_str).collect();
    let enemy: Vec<&str> = enemy.iter().map(String::as_str).collect();
    let duration = AilmentDuration {
        label: state.pass.label,
        base,
        inc: db.sum(ModType::Inc, &player, cfg) + env.enemy_db.sum(ModType::Inc, &enemy, &global),
        more: db.more(&player, cfg) * env.enemy_db.more(&enemy, &global),
        debuff: timing::debuff_duration_mult(env, cfg),
        total,
    };
    let Some(b) = out.breakdown() else {
        return;
    };
    non_damaging::effect_table(b, table);
    if pob_core::breakdown::lua_format::ne(total, base) {
        non_damaging::duration(b, name, &duration);
    }
}

/// `breakdown.FreezeDurationMod` of the skill, and `FreezeChance` and `FreezeDPS` of a pass.
fn freeze(db: &dyn ModStore, cfg: &EvalConfig, state: &HitState<'_>, out: &mut Poe1CalcOutput) {
    if out.stat("FreezeChanceOnHit") + out.stat("FreezeChanceOnCrit") <= 0.0 {
        return;
    }
    if let Some(b) = out.skill_breakdown() {
        breakdown::mode(b, "FreezeDurationMod", state.pass);
    }
    let app = application(db, cfg, ("Freeze", "Cold"), out);
    let base = app.base() * app.source_mult;
    let duration_mod = out.stat("FreezeDurationMod");
    let Some(b) = out.breakdown() else {
        return;
    };
    breakdown::application(b, state.pass, "Freeze", &app);
    if base > 0.0 {
        non_damaging::freeze(b, base * 20.0 * duration_mod);
    }
}

/// `breakdown.DotChill`: the effect of the chill of a chilling area.
fn dot_chill(db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    let Some(effect) = out.stats.get("ChillSourceEffect").copied() else {
        return;
    };
    let global = EvalConfig::default();
    let cap = db
        .override_val(&["ChillMax"], &global)
        .and_then(|value| value.as_number())
        .unwrap_or_else(|| 30.0 + db.sum(ModType::Base, &["ChillMax"], &global));
    let inc = db.sum(ModType::Inc, &["EnemyChillEffect"], cfg);
    let more = db.more(&["EnemyChillEffect"], cfg);
    if let Some(b) = out.breakdown() {
        non_damaging::dot_chill(b, cap, (inc, more), effect);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::enemy_threshold;
    use crate::calc::setup::test_env::empty_inputs;

    #[test]
    fn enemy_threshold_uses_the_export_at_the_enemy_level() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut inputs = empty_inputs()?;
        inputs.constants = pob_fixtures::poe1_constants_with(json!({
            "monster_tables": {"monsterAilmentThresholdTable": [125, 250]}
        }))?;
        let mut env = inputs.env()?;
        env.enemy_level = 2;
        let (threshold, _) = enemy_threshold(&env);
        assert!(threshold > 0.0);
        env.enemy_level = 1;
        let (lower, _) = enemy_threshold(&env);
        assert!((lower * 2.0 - threshold).abs() < 1e-9);
        Ok(())
    }

    /// The threshold of a boss of enemy level 70 with the boss multipliers `(life, ailment)` of
    /// that map level.
    fn boss_threshold(life: f64, ailment: f64) -> Result<f64, Box<dyn std::error::Error>> {
        let mut inputs = empty_inputs()?;
        inputs.constants = pob_fixtures::poe1_constants_with(json!({
            "map_level_multipliers": {
                "mapLevelBossLifeMult": {"70": life},
                "mapLevelBossAilmentMult": {"70": ailment},
            }
        }))?;
        let mut env = inputs.env()?;
        env.enemy_level = 70;
        let (threshold, kind) = enemy_threshold(&env);
        assert_eq!(kind, "Pinnacle");
        Ok(threshold)
    }

    #[test]
    fn a_boss_threshold_uses_the_exported_map_level_multipliers()
    -> Result<(), Box<dyn std::error::Error>> {
        let base = boss_threshold(2.0, 0.5)?;
        assert!(base > 0.0);
        assert!((boss_threshold(6.0, 0.5)? - base * 3.0).abs() < 1e-6);
        assert!((boss_threshold(2.0, 0.25)? - base / 2.0).abs() < 1e-6);
        Ok(())
    }
}
