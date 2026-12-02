//! Non-damaging ailments on the enemy (`CalcPerform.lua:3597-3735`): `Maximum<Ailment>`,
//! `Current<Ailment>`, and the enemy debuffs that offence and defence read.

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModTag, ModType, ModValue, MultiplierTag};

use crate::calc::modlib::modifier;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// `data.nonDamagingAilment` entries that `CalcPerform` applies.
struct Ailment {
    name: &'static str,
    /// Enemy condition that enables the debuff.
    condition: &'static str,
    /// Config input of the effect, such as `conditionShockEffect`.
    effect_input: &'static str,
    max: f64,
    precision: i32,
}

const AILMENTS: [Ailment; 5] = [
    Ailment {
        name: "Chill",
        condition: "Chilled",
        effect_input: "conditionEnemyChilledEffect",
        max: 30.0,
        precision: 0,
    },
    Ailment {
        name: "Shock",
        condition: "Shocked",
        effect_input: "conditionShockEffect",
        max: 50.0,
        precision: 0,
    },
    Ailment {
        name: "Scorch",
        condition: "Scorched",
        effect_input: "conditionScorchedEffect",
        max: 30.0,
        precision: 0,
    },
    Ailment {
        name: "Brittle",
        condition: "Brittle",
        effect_input: "conditionBrittleEffect",
        max: 6.0,
        precision: 2,
    },
    Ailment {
        name: "Sap",
        condition: "Sapped",
        effect_input: "conditionSapEffect",
        max: 20.0,
        precision: 0,
    },
];

fn cfg() -> EvalConfig {
    EvalConfig::default()
}

/// Maximum effect of the ailment: the `<Ailment>Max` override, else the base plus modifiers.
fn maximum(env: &Env<'_>, ailment: &Ailment) -> f64 {
    let name = format!("{}Max", ailment.name);
    env.db
        .override_val(&[&name], &cfg())
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| ailment.max + env.db.sum(ModType::Base, &[&name], &cfg()))
}

/// Enemy-side config of the ailment (`ConfigOptions.lua`): the `<Condition>Config` condition and
/// the effect value that applies only while that condition holds.
fn apply_config(env: &mut Env<'_>, ailment: &Ailment) {
    let config_condition = format!("{}Config", ailment.condition);
    if !env
        .config
        .flag(&format!("conditionEnemy{}", ailment.condition))
    {
        return;
    }
    env.enemy_db.state.set_condition(&config_condition, true);
    if let Some(value) = env.config.number(ailment.effect_input) {
        env.enemy_db.add_mod(
            Mod::number(&format!("{}Val", ailment.name), ModType::Base, value)
                .with_source("Config")
                .with_tag(ModTag::condition(&config_condition)),
        );
    }
}

/// True when the enemy cannot receive the ailment (`Already<Condition>`, immunity, avoidance).
fn is_blocked(env: &Env<'_>, ailment: &Ailment) -> bool {
    let db = &env.enemy_db;
    let name = ailment.name;
    db.flag(
        &[&format!("Condition:Already{}", ailment.condition)],
        &cfg(),
    ) || db.flag(
        &[&format!("{name}Immune"), "ElementalAilmentImmune"],
        &cfg(),
    ) || db.sum(
        ModType::Base,
        &[
            &format!("Avoid{name}"),
            "AvoidAilments",
            "AvoidElementalAilments",
        ],
        &cfg(),
    ) >= 100.0
}

/// Strongest effect of the ailment from the player's `<Ailment>Base/Override/Minimum` mods,
/// scaled by the effect modifiers of the source and of the enemy.
fn strongest_effect(env: &mut Env<'_>, ailment: &Ailment) -> f64 {
    let name = ailment.name;
    let (base, over, min) = (
        format!("{name}Base"),
        format!("{name}Override"),
        format!("{name}Minimum"),
    );
    let entries = env
        .db
        .tabulate(Some(ModType::Base), &[&base, &over, &min], &cfg());
    let enemy_scale = modifier(&env.enemy_db, &cfg(), &[&format!("Self{name}Effect")]);
    let source_scale = modifier(&env.db, &cfg(), &[&format!("Enemy{name}Effect")]);
    let (mut strongest, mut minimum) = (0.0_f64, 0.0_f64);
    for entry in entries {
        let source_mod = entry.source_mod;
        let scales = source_mod.name == base || source_mod.name == min;
        let mut effect = entry.value.as_number().unwrap_or(0.0);
        if source_mod.name == over {
            env.enemy_db.add_mod(
                Mod::flag(&format!("Condition:{}", ailment.condition))
                    .with_source(source_mod.source.as_deref().unwrap_or_default()),
            );
        }
        if scales {
            effect *= source_scale;
        }
        effect *= enemy_scale;
        if scales {
            let mut guaranteed = source_mod.clone();
            guaranteed.name.clone_from(&over);
            guaranteed.value = ModValue::Number(effect);
            env.db.add_mod(guaranteed);
            if source_mod.name == min {
                minimum += effect;
            }
        }
        strongest = strongest.max(effect).max(minimum);
    }
    strongest
}

/// `<Ailment>StacksMax`: the override, else the sum of base modifiers.
fn stack_limit(env: &Env<'_>, max_name: &str) -> f64 {
    env.db
        .override_val(&[max_name], &cfg())
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| env.db.sum(ModType::Base, &[max_name], &cfg()))
}

/// Chill: action speed, plus the damage taken effects of its modifiers.
fn chill_mods(env: &Env<'_>, num: f64, out: &Poe1CalcOutput) -> Vec<Mod> {
    let chilled = || ModTag::condition("Chilled");
    let mut mods = vec![Mod::number("ActionSpeed", ModType::Inc, -num).with_tag(chilled())];
    let flag = |name: &str| env.db.flag(&[name], &cfg());
    let damage_taken = |name: &str, source: &str| {
        Mod::number(name, ModType::Inc, num)
            .with_source(source)
            .with_tag(chilled())
    };
    let bonechill = out.flags.get("HasBonechill").copied().unwrap_or(false);
    if flag("ChillEffectIncDamageTaken") {
        mods.push(damage_taken("DamageTaken", "Ahuana's Bite"));
    } else if flag("ChillEffectIncColdDamageTaken") {
        mods.push(damage_taken("ColdDamageTaken", "Chilled by Hits"));
    } else if flag("ChillingAreaIncColdDamageTaken") {
        mods.push(damage_taken("ColdDamageTaken", "Chilling Area"));
    } else if bonechill {
        mods.push(damage_taken("ColdDamageTaken", "Bonechill"));
    }
    if flag("ChillEffectLessDamageDealt") {
        mods.push(Mod::number("Damage", ModType::More, -num / 2.0).with_tag(chilled()));
    }
    mods
}

/// Shock and Scorch: one debuff, optionally multiplied by stacks. Returns the mods and the
/// `Current<Ailment>` value of stackable ailments.
fn stacking_mods(env: &Env<'_>, ailment: &Ailment, num: f64) -> (Vec<Mod>, Option<f64>) {
    let (stat, sign) = if ailment.name == "Shock" {
        ("DamageTaken", 1.0)
    } else {
        ("ElementalResist", -1.0)
    };
    let name = ailment.name;
    let can_stack = env.db.flag(&[&format!("{name}CanStack")], &cfg());
    let condition = ModTag::condition(ailment.condition);
    let mod_type = if name == "Shock" {
        ModType::Inc
    } else {
        ModType::Base
    };
    let mut debuff = Mod::number(stat, mod_type, sign * num)
        .with_source(name)
        .with_tag(condition);
    if !can_stack {
        return (vec![debuff], None);
    }
    let stacks = format!("{name}Stacks");
    let limit = stack_limit(env, &format!("{name}StacksMax"));
    debuff = debuff.with_tag(ModTag::Multiplier(MultiplierTag {
        var: stacks.clone(),
        limit: Some(limit),
        ..MultiplierTag::default()
    }));
    let current = num
        * env
            .enemy_db
            .sum(ModType::Base, &[&format!("Multiplier:{stacks}")], &cfg())
            .min(limit);
    (vec![debuff], Some(current))
}

fn ailment_mods(
    env: &Env<'_>,
    ailment: &Ailment,
    num: f64,
    out: &Poe1CalcOutput,
) -> (Vec<Mod>, Option<f64>) {
    let condition = ModTag::condition(ailment.condition);
    match ailment.name {
        "Chill" => (chill_mods(env, num, out), None),
        "Shock" | "Scorch" => stacking_mods(env, ailment, num),
        "Brittle" => (
            vec![
                Mod::number("SelfCritChance", ModType::Base, num)
                    .with_source("Brittle")
                    .with_tag(condition),
            ],
            None,
        ),
        _ => (
            vec![
                Mod::number("Damage", ModType::More, -num)
                    .with_source("Sap")
                    .with_tag(condition),
            ],
            None,
        ),
    }
}

fn apply_ailment(env: &mut Env<'_>, ailment: &Ailment, out: &mut Poe1CalcOutput) {
    let name = ailment.name;
    out.set(&format!("Maximum{name}"), maximum(env, ailment));
    if is_blocked(env, ailment) {
        return;
    }
    let strongest = strongest_effect(env, ailment);
    let enemy_val = env
        .enemy_db
        .sum(ModType::Base, &[&format!("{name}Val")], &cfg());
    let max = maximum(env, ailment);
    let scale = 10_f64.powi(ailment.precision);
    let current = (strongest.max(enemy_val).min(max) * scale).floor() / scale;
    out.set(&format!("Current{name}"), current);
    let (mods, stacked_current) = ailment_mods(env, ailment, current, out);
    if let Some(stacked) = stacked_current {
        out.set(&format!("Current{name}"), stacked);
    }
    for m in mods {
        env.enemy_db.add_mod(m);
    }
    env.enemy_db.add_mod(
        Mod::flag(&format!("Condition:Already{}", ailment.condition))
            .with_tag(ModTag::condition(ailment.condition)),
    );
}

/// Calculates the strongest non-damaging ailments and applies them to the enemy.
pub(in crate::calc) fn apply(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    for (name, stacks_input) in [("Shock", "ShockStacks"), ("Scorch", "ScorchStacks")] {
        env.db.add_mod(
            Mod::number(&format!("{name}StacksMax"), ModType::Base, 1.0).with_source("Base"),
        );
        if let Some(stacks) = env.config.number(stacks_input) {
            env.enemy_db.add_mod(
                Mod::number(&format!("Multiplier:{name}Stacks"), ModType::Base, stacks)
                    .with_source("Config"),
            );
        }
    }
    for ailment in &AILMENTS {
        apply_config(env, ailment);
        apply_ailment(env, ailment, out);
    }
    for (ailment, name) in [("Chill", "ChillEffect"), ("Shock", "ShockEffect")] {
        let current = out.stat(&format!("Current{ailment}"));
        let key = format!("Multiplier:{name}");
        let existing = env.enemy_db.sum(ModType::Base, &[&key], &cfg());
        if out.stats.contains_key(&format!("Current{ailment}")) && existing < current {
            env.enemy_db
                .add_mod(Mod::number(&key, ModType::Base, current - existing));
        }
    }
}
