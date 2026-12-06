//! Non-damaging ailments on the enemy (`CalcPerform.lua:3597-3735`): `Maximum<Ailment>`,
//! `Current<Ailment>`, and the enemy debuffs that offence and defence read.

use std::collections::BTreeMap;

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

/// Facts about the active skills that the enemy ailments read.
#[derive(Default)]
pub(in crate::calc) struct SkillAilments {
    /// `hasGuaranteedBonechill`: a skill chills the enemy and has the Bonechill support.
    pub(in crate::calc) has_guaranteed_bonechill: bool,
    /// Skill-local `<Ailment>Max` base sums of each active skill (`baseSkillModList`). The sum of
    /// the player modifiers is added when the maximum applies, after the buffs.
    pub(in crate::calc) max_sums: Vec<BTreeMap<String, f64>>,
}

/// Skill-local `<Ailment>Max` base sums of one active skill: the sum of `skill_db` without the
/// sum of its parent `player_db`.
pub(super) fn skill_max_sums(
    skill_db: &dyn ModStore,
    player_db: &dyn ModStore,
) -> BTreeMap<String, f64> {
    AILMENTS
        .iter()
        .map(|ailment| {
            let name = format!("{}Max", ailment.name);
            let sum = skill_db.sum(ModType::Base, &[&name], &cfg())
                - player_db.sum(ModType::Base, &[&name], &cfg());
            (name, sum)
        })
        .collect()
}

/// Maximum effect of the ailment (`CalcPerform.lua:3705-3712`): the `<Ailment>Max` override, else
/// the highest base plus skill modifiers of the active skills. Without active skills, upstream
/// adds a default Melee skill (`CalcSetup.lua:2023`) that has only the global modifiers.
fn maximum(env: &Env<'_>, ailment: &Ailment) -> f64 {
    let name = format!("{}Max", ailment.name);
    if let Some(over) = env
        .db
        .override_val(&[&name], &cfg())
        .and_then(|v| v.as_number())
    {
        return over;
    }
    let base = ailment.max + env.db.sum(ModType::Base, &[&name], &cfg());
    env.skill_ailments
        .max_sums
        .iter()
        .map(|sums| base + sums.get(&name).copied().unwrap_or(0.0))
        .reduce(f64::max)
        .unwrap_or(base)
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
    let has_bonechill = out.flags.get("HasBonechill").copied().unwrap_or(false);
    let bonechill = has_bonechill
        && (env.skill_ailments.has_guaranteed_bonechill
            || env.enemy_db.sum(ModType::Base, &["ChillVal"], &cfg()) > 0.0);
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
    if is_blocked(env, ailment) {
        return;
    }
    let max = maximum(env, ailment);
    out.set(&format!("Maximum{name}"), max);
    let strongest = strongest_effect(env, ailment);
    let enemy_val = env
        .enemy_db
        .sum(ModType::Base, &[&format!("{name}Val")], &cfg());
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
    apply_freeze(env);
}

/// A frozen enemy has reduced action speed (`doActorMisc`, `CalcPerform.lua:918-921, 3705`).
fn apply_freeze(env: &mut Env<'_>) {
    if !env.enemy_db.flag(&["Freeze"], &cfg()) {
        return;
    }
    let effect = (70.0 * modifier(&env.enemy_db, &cfg(), &["SelfChillEffect"]))
        .floor()
        .max(0.0);
    env.enemy_db
        .add_mod(Mod::number("ActionSpeed", ModType::Inc, -effect).with_source("Freeze"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::setup::test_env;

    /// Applies the ailments to an empty environment that `prepare` changes first.
    fn run(
        bonechill: bool,
        prepare: impl FnOnce(&mut Env<'_>),
    ) -> Result<(f64, Poe1CalcOutput), Box<dyn std::error::Error>> {
        let (doc, tree, data) = test_env::empty_inputs()?;
        let mut env = test_env::empty_env(&doc, &tree, &data)?;
        env.db
            .add_mod(Mod::number("ChillOverride", ModType::Base, 10.0));
        env.enemy_db.add_mod(Mod::flag("Condition:Chilled"));
        env.skill_ailments.max_sums = vec![BTreeMap::new()];
        prepare(&mut env);
        let mut out = Poe1CalcOutput::default();
        out.set_flag("HasBonechill", bonechill);
        apply(&mut env, &mut out);
        let taken = env.enemy_db.sum(ModType::Inc, &["ColdDamageTaken"], &cfg());
        Ok((taken, out))
    }

    #[test]
    fn frozen_enemy_has_reduced_action_speed() -> Result<(), Box<dyn std::error::Error>> {
        let action_speed = |prepare: fn(&mut Env<'_>)| -> Result<f64, Box<dyn std::error::Error>> {
            let (doc, tree, data) = test_env::empty_inputs()?;
            let mut env = test_env::empty_env(&doc, &tree, &data)?;
            env.skill_ailments.max_sums = vec![BTreeMap::new()];
            prepare(&mut env);
            apply(&mut env, &mut Poe1CalcOutput::default());
            Ok(env.enemy_db.sum(ModType::Inc, &["ActionSpeed"], &cfg()))
        };
        assert_eq!(action_speed(|_| {})?, 0.0);
        assert_eq!(
            action_speed(|env| env.enemy_db.add_mod(Mod::flag("Freeze")))?,
            -70.0
        );
        // 70 * 1.25 = 87.5 rounds down.
        assert_eq!(
            action_speed(|env| {
                env.enemy_db.add_mod(Mod::flag("Freeze"));
                env.enemy_db
                    .add_mod(Mod::number("SelfChillEffect", ModType::Inc, 25.0));
            })?,
            -87.0
        );
        Ok(())
    }

    #[test]
    fn bonechill_needs_a_guaranteed_source_or_chill_value() -> Result<(), Box<dyn std::error::Error>>
    {
        assert_eq!(run(true, |_| {})?.0, 0.0);
        assert_eq!(
            run(true, |env| env.skill_ailments.has_guaranteed_bonechill =
                true)?
            .0,
            10.0
        );
        let chill_val = |env: &mut Env<'_>| {
            env.enemy_db
                .add_mod(Mod::number("ChillVal", ModType::Base, 5.0));
        };
        assert_eq!(run(true, chill_val)?.0, 10.0);
        assert_eq!(
            run(false, |env| env.skill_ailments.has_guaranteed_bonechill =
                true)?
            .0,
            0.0
        );
        Ok(())
    }

    #[test]
    fn maximum_is_the_highest_value_of_the_active_skills() -> Result<(), Box<dyn std::error::Error>>
    {
        let skill = |max: f64| BTreeMap::from([("ShockMax".to_owned(), max)]);
        // The default skill of a build without skills has the global modifiers only.
        let (_, none) = run(false, |env| {
            env.skill_ailments.max_sums.clear();
            env.db.add_mod(Mod::number("ShockMax", ModType::Base, 5.0));
        })?;
        assert_eq!(none.stat("MaximumShock"), 55.0);
        let (_, out) = run(false, |env| {
            env.skill_ailments.max_sums = vec![skill(0.0), skill(20.0)];
        })?;
        assert_eq!(out.stat("MaximumShock"), 70.0);
        assert_eq!(out.stat("MaximumChill"), 30.0);
        Ok(())
    }

    #[test]
    fn maximum_includes_player_modifiers_added_after_the_skill_pass()
    -> Result<(), Box<dyn std::error::Error>> {
        let (_, out) = run(false, |env| {
            env.skill_ailments.max_sums = vec![BTreeMap::from([("ShockMax".to_owned(), 20.0)])];
            // A buff that grants `ShockMax` is in the player database at apply time.
            env.db.add_mod(Mod::number("ShockMax", ModType::Base, 7.0));
        })?;
        assert_eq!(out.stat("MaximumShock"), 77.0);
        Ok(())
    }

    #[test]
    fn maximum_override_applies_without_active_skills() -> Result<(), Box<dyn std::error::Error>> {
        let (_, out) = run(false, |env| {
            env.db
                .add_mod(Mod::number("ShockMax", ModType::Override, 40.0));
        })?;
        assert_eq!(out.stat("MaximumShock"), 40.0);
        Ok(())
    }

    #[test]
    fn blocked_ailments_have_no_maximum() -> Result<(), Box<dyn std::error::Error>> {
        let (_, out) = run(false, |env| {
            env.enemy_db.add_mod(Mod::flag("ShockImmune"));
        })?;
        assert!(!out.stats.contains_key("MaximumShock"));
        assert_eq!(out.stat("MaximumChill"), 30.0);
        Ok(())
    }
}
