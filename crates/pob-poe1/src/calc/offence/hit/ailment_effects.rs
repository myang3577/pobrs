//! The breakdowns of the non-damaging ailments of a pass: their chances, source damage, effects
//! by ailment threshold, and durations (`CalcOffence.lua:5382-5564`).

use pob_core::breakdown::ailment::{AilmentDuration, Application, EffectTable};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::ailments::HitState;
use super::super::skill::MainSkill;
use super::super::skill_misc::corpse::map_life;
use super::super::timing;
use super::misc::average_source_damage;
use crate::calc::breakdown::calcs::offence::ailments::{self as breakdown, non_damaging};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Ailment threshold of a monster by level (`data.monsterAilmentThresholdTable`).
const MONSTER_THRESHOLD: [f64; 100] = [
    22.0, 26.0, 31.0, 36.0, 42.0, 48.0, 55.0, 62.0, 70.0, 78.0, 87.0, 97.0, 107.0, 119.0, 131.0,
    144.0, 158.0, 173.0, 190.0, 207.0, 226.0, 246.0, 267.0, 290.0, 315.0, 341.0, 370.0, 400.0,
    432.0, 467.0, 504.0, 543.0, 585.0, 630.0, 678.0, 730.0, 785.0, 843.0, 905.0, 972.0, 1042.0,
    1118.0, 1198.0, 1284.0, 1375.0, 1472.0, 1575.0, 1685.0, 1802.0, 1927.0, 2059.0, 2200.0, 2350.0,
    2509.0, 2678.0, 2858.0, 3050.0, 3253.0, 3469.0, 3698.0, 3942.0, 4201.0, 4476.0, 4768.0, 5078.0,
    5407.0, 5756.0, 6127.0, 6520.0, 6937.0, 7380.0, 7850.0, 8348.0, 8876.0, 9436.0, 10030.0,
    10660.0, 11328.0, 12036.0, 12787.0, 13582.0, 14425.0, 15319.0, 16265.0, 17268.0, 18331.0,
    19457.0, 20649.0, 21913.0, 23250.0, 24667.0, 26168.0, 27756.0, 29438.0, 31220.0, 33105.0,
    35101.0, 37214.0, 39450.0, 41817.0,
];

/// Life multiplier of bosses by map level (`data.mapLevelBossLifeMult`).
const BOSS_LIFE: [f64; 90] = [
    1.5, 1.52, 1.54, 1.56, 1.58, 1.6, 1.62, 1.64, 1.66, 1.68, 1.7, 1.72, 1.74, 1.76, 1.78, 1.8,
    1.82, 1.84, 1.86, 1.88, 1.9, 1.92, 1.94, 1.96, 1.98, 2.0, 2.02, 2.04, 2.06, 2.08, 2.1, 2.12,
    2.14, 2.16, 2.18, 2.2, 2.22, 2.24, 2.26, 2.28, 2.3, 2.32, 2.34, 2.36, 2.38, 2.4, 2.42, 2.44,
    2.46, 2.48, 2.5, 2.52, 2.54, 2.56, 2.58, 2.6, 2.62, 2.64, 2.66, 2.68, 2.7, 2.72, 2.74, 2.76,
    2.78, 2.8, 2.8, 2.8, 3.03, 3.16, 3.32, 3.48, 5.63, 5.97, 6.32, 6.66, 6.99, 10.46, 11.32, 13.01,
    15.43, 17.2, 19.64, 21.46, 21.46, 21.46, 21.46, 21.46, 21.46, 21.46,
];

/// Ailment threshold multiplier of bosses by map level (`data.mapLevelBossAilmentMult`).
const BOSS_AILMENT: [f64; 90] = [
    0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81,
    0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81,
    0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81, 0.81,
    0.81, 0.81, 0.8, 0.79, 0.78, 0.77, 0.76, 0.75, 0.74, 0.73, 0.72, 0.71, 0.7, 0.69, 0.68, 0.67,
    0.66, 0.65, 0.64, 0.63, 0.59, 0.58, 0.57, 0.56, 0.55, 0.53, 0.52, 0.51, 0.5, 0.49, 0.48, 0.48,
    0.47, 0.47, 0.47, 0.47, 0.47, 0.47, 0.47, 0.47, 0.47, 0.47,
];

/// The value of a table by level from 1, or `default` for a level out of the table.
fn at_level(table: &[f64], level: u32, default: f64) -> f64 {
    let index = level.checked_sub(1).and_then(|i| usize::try_from(i).ok());
    index.and_then(|i| table.get(i)).copied().unwrap_or(default)
}

/// The ailment threshold of the enemy, and the kind of the enemy (`enemyIsBoss`).
fn enemy_threshold<'e>(env: &'e Env<'_>) -> (f64, &'e str) {
    let level = env.enemy_level;
    let kind = env.config.text("enemyIsBoss").unwrap_or("Pinnacle");
    let boss = kind != "None";
    let (life, ailment) = match (level >= 66, boss) {
        (true, true) => (
            at_level(&BOSS_LIFE, level, 1.0),
            at_level(&BOSS_AILMENT, level, 1.0),
        ),
        (true, false) => (map_life(level), 1.0),
        _ => (1.0, 1.0),
    };
    // The boss configurations add `AilmentThreshold` more modifiers (`ConfigOptions.lua:2152`).
    let tier = match kind {
        "Boss" => 1.0 + 488.0 / 100.0,
        "Pinnacle" | "Uber" => 1.0 + 404.0 / 100.0,
        _ => 1.0,
    };
    let global = EvalConfig::default();
    let threshold = at_level(&MONSTER_THRESHOLD, level, 0.0)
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
pub(in crate::calc::offence) struct EnemyAilments {
    limits: [(Option<f64>, f64); 5],
    bonechill: bool,
}

impl EnemyAilments {
    /// Reads the ailments from the outputs of the player.
    pub(in crate::calc::offence) fn read(out: &Poe1CalcOutput) -> Self {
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
pub(in crate::calc::offence) fn record(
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
