//! Named buffs of the player that depend on its main skill, and states of the enemy
//! (`doActorMisc` in `CalcPerform.lua`).

use pob_core::mod_db::{
    EvalConfig, KeywordFlags, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, MultiplierTag,
};

use super::has_condition;
use crate::calc::buffs::skill_types;
use crate::calc::setup::Env;
use crate::mod_parser::wrap_aura_mod;

/// Increased effect of buffs on the actor, as a factor.
fn buff_effect(env: &Env<'_>) -> f64 {
    let names = ["BuffEffectOnSelf"];
    1.0 + env.db.sum(ModType::Inc, &names, &EvalConfig::default()) / 100.0
}

fn add(env: &mut Env<'_>, source: &str, mods: impl IntoIterator<Item = Mod>) {
    for m in mods {
        env.db.add_mod(m.with_source(source));
    }
}

pub(super) fn apply(env: &mut Env<'_>) {
    let cfg = EvalConfig::default();
    if has_condition(env, "Fanaticism") && crate::calc::offence::main_skill_is_self_cast(env) {
        fanaticism(env);
    }
    if has_condition(env, "CanGainSpiritInfusion") {
        spirit_infusion(env);
    }
    if has_condition(env, "WildSavagery") && env.db.flag(&["WildSavagery"], &cfg) {
        let mods = [
            Mod::number("PhysicalDamage", ModType::Inc, 100.0),
            Mod::number("ActionSpeed", ModType::Inc, 10.0),
            Mod::flag("IgnoreEnemyPhysicalDamageReduction"),
            Mod::flag("StunImmune"),
        ];
        add(env, "Wild Savagery", mods);
    }
    if env.db.flag(&["HerEmbrace"], &cfg) {
        her_embrace(env);
    }
}

fn fanaticism(env: &mut Env<'_>) {
    let effect = (75.0 * buff_effect(env)).floor();
    let mods = [
        Mod::number("Speed", ModType::More, effect),
        Mod::number("Cost", ModType::More, -effect),
        Mod::number("AreaOfEffect", ModType::Inc, effect),
    ];
    let mods = mods.map(|m| m.with_flags(ModFlags::CAST));
    add(env, "Fanaticism", mods);
}

fn spirit_infusion(env: &mut Env<'_>) {
    let per_infusion = || ModTag::multiplier("SpiritInfusion");
    let channelling = |name: &str, value: f64| {
        Mod::number(name, ModType::More, value)
            .with_keyword_flags(KeywordFlags::SPELL)
            .with_tag(ModTag::SkillType {
                skill_type: skill_types::skill_type_id("Channel").unwrap_or_default(),
                neg: false,
            })
    };
    let mods = [
        Mod::number("EnergyShieldRechargeFaster", ModType::Inc, 15.0),
        channelling("Damage", 5.0),
        channelling("Cost", 10.0),
    ];
    let mods = mods.map(|m| m.with_tag(per_infusion()));
    add(env, "Spirit Infusion", mods);
}

fn her_embrace(env: &mut Env<'_>) {
    env.db.state.set_condition("HerEmbrace", true);
    let base = |name: &str, value: f64| Mod::number(name, ModType::Base, value);
    let inc = |name: &str| Mod::number(name, ModType::Inc, 20.0);
    let mods = [
        base("AvoidStun", 100.0),
        base("PhysicalDamageGainAsFire", 123.0).with_flags(ModFlags::SWORD),
        base("AvoidFreeze", 100.0),
        base("AvoidChill", 100.0),
        base("AvoidIgnite", 100.0),
        inc("Speed").with_flags(ModFlags::ATTACK),
        inc("Speed").with_flags(ModFlags::CAST),
        inc("MovementSpeed"),
    ];
    add(env, "Her Embrace", mods);
}

/// Makes the attacks of the player and its allies against an enemy with Hallowing Flame gain
/// physical damage as fire damage (`CalcPerform.lua:3510`).
pub(in crate::calc::buffs) fn share_hallowing_flame(env: &mut Env<'_>) {
    const PERCENT: f64 = 25.0;
    let inflicts = "Condition:CanInflictHallowingFlame";
    // The query of the main skill is slow, and most builds do not need it.
    let mut can_inflict = false;
    env.db.visit_mods(inflicts, &mut |_| can_inflict = true);
    let cfg = || crate::calc::offence::main_skill_config(env);
    if !can_inflict || !env.db.flag(&[inflicts], &cfg()) {
        return;
    }
    let name = ["HallowingFlameMagnitude"];
    let global = EvalConfig::default();
    let magnitude = env
        .db
        .override_val(&name, &global)
        .and_then(|value| value.as_number())
        .unwrap_or_else(|| env.db.sum(ModType::Inc, &name, &global));
    let value = (PERCENT * (1.0 + magnitude / 100.0)).floor();
    let gain = Mod::number("PhysicalDamageGainAsFire", ModType::Base, value)
        .with_source("Hallowing Flame")
        .with_tag(ModTag::Unscalable)
        .with_tag(ModTag::ActorCondition {
            actor: Some("enemy".to_owned()),
            var: Some("HallowingFlame".to_owned()),
            neg: false,
        })
        .with_tag(ModTag::Multiplier(MultiplierTag {
            var: "HallowingFlame".to_owned(),
            actor: Some("enemy".to_owned()),
            ..MultiplierTag::default()
        }));
    env.db
        .add_mod(wrap_aura_mod(gain, "ExtraAura", false, Vec::new()));
}

/// States of the enemy that lower its damage or that make it take more damage.
pub(in crate::calc::buffs) fn apply_enemy_states(enemy_db: &mut ModDB<'_>) {
    super::self_debuffs::blind(enemy_db);
    let inc = |name: &str, value: f64| Mod::number(name, ModType::Inc, value);
    let states = [
        (
            "HasMalediction",
            "Malediction",
            vec![inc("DamageTaken", 10.0), inc("Damage", -10.0)],
        ),
        (
            "HasMaddeningPresence",
            "Maddening Presence",
            vec![inc("ActionSpeed", -10.0), inc("Damage", -10.0)],
        ),
        (
            "HasShapersPresence",
            "Shapers Presence",
            vec![Mod::number("BuffExpireFaster", ModType::More, -20.0)],
        ),
        (
            "Condition:Excommunicated",
            "Excommunicated",
            vec![Mod::number("ChaosDamage", ModType::More, -100.0)],
        ),
    ];
    for (flag, source, mods) in states {
        if enemy_db.flag(&[flag], &EvalConfig::default()) {
            for m in mods {
                enemy_db.add_mod(m.with_source(source));
            }
        }
    }
}
