//! Named global buffs applied after skills and flasks (`Onslaught`, `Arcane Surge`, and
//! `Consecrated Ground`).

mod convergence;
mod self_debuffs;

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModTag, ModType, MultiplierTag};

use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

fn has_condition(env: &Env<'_>, name: &str) -> bool {
    env.db.state.conditions.get(name) == Some(&true)
        || env
            .db
            .flag(&[&format!("Condition:{name}")], &EvalConfig::default())
}

/// The Elusive buff: the average effect while it decays, and its avoid and movement bonuses
/// (`CalcPerform.lua:829-852`). The config box adds the `Elusive` flag at setup.
fn elusive(env: &mut Env<'_>, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    if !env.db.flag(&["Elusive"], cfg) {
        return;
    }
    let names = ["ElusiveEffect", "BuffEffectOnSelf"];
    let skill_cfg = EvalConfig {
        source: Some("Skill".to_owned()),
        ..cfg.clone()
    };
    let max_skill_inc = env
        .db
        .max_val(&["ElusiveEffect"], &skill_cfg)
        .unwrap_or(0.0);
    let mut inc = env.db.sum(ModType::Inc, &names, cfg);
    if super::super::offence::main_skill_supported_by(env, "SupportNightblade") {
        inc += env
            .db
            .sum(ModType::Inc, &["NightbladeSupportedElusiveEffect"], cfg);
    }
    inc += max_skill_inc;
    let base = (1.0 + inc / 100.0) * env.db.more(&names, cfg) * 100.0;
    let min_threshold = env
        .db
        .override_val(&["ElusiveEffectMinThreshold"], cfg)
        .and_then(|v| v.as_number())
        .unwrap_or(0.0);
    let rise = env
        .db
        .sum(ModType::Base, &["ElusiveEffectIncreaseDuration"], cfg);
    let mut peak = base;
    let mut average = f64::midpoint(base, min_threshold);
    if rise > 0.0 {
        let loss_slower = env.db.sum(ModType::Inc, &["ElusiveEffectLossSlower"], cfg);
        let rate = 20.0 / (1.0 + loss_slower / 100.0);
        peak = base + rate * rise;
        let fall = (peak - min_threshold) / rate;
        average = (f64::midpoint(base, peak) * rise + f64::midpoint(peak, min_threshold) * fall)
            / (rise + fall);
    }
    if let Some(value) = env
        .db
        .override_val(&["ElusiveEffect"], cfg)
        .and_then(|v| v.as_number())
    {
        average = value.min(peak);
    }
    out.set("ElusiveEffectMod", average);
    let effect = average / 100.0;
    env.db.state.set_condition("Elusive", true);
    env.db.add_mod(
        Mod::number(
            "AvoidAllDamageFromHitsChance",
            ModType::Base,
            (15.0 * effect).floor(),
        )
        .with_source("Elusive"),
    );
    env.db.add_mod(
        Mod::number("MovementSpeed", ModType::Inc, (30.0 * effect).floor()).with_source("Elusive"),
    );
}

/// Tailwind grants increased action speed (`CalcPerform.lua:783-789`).
fn tailwind(env: &mut Env<'_>, cfg: &EvalConfig) {
    if env.db.flag(&["Tailwind"], cfg) || has_condition(env, "Tailwind") {
        let inc = env.db.sum(
            ModType::Inc,
            &["TailwindEffectOnSelf", "BuffEffectOnSelf"],
            cfg,
        );
        let effect = (8.0 * (1.0 + inc / 100.0)).floor();
        env.db
            .add_mod(Mod::number("ActionSpeed", ModType::Inc, effect).with_source("Tailwind"));
    }
    if has_condition(env, "TotemTailwind") {
        env.db
            .add_mod(Mod::number("TotemActionSpeed", ModType::Inc, 8.0).with_source("Tailwind"));
    }
}

/// Soul Eater stacks grant attack and cast speed (`CalcPerform.lua:984-988`).
fn soul_eater(env: &mut Env<'_>, cfg: &EvalConfig) {
    // Base maximum of eaten souls (`soul_eater_maximum_stacks`).
    const BASE_MAX_SOULS: f64 = 45.0;
    let max = env.db.override_val(&["SoulEaterMax"], cfg).map_or_else(
        || BASE_MAX_SOULS + env.db.sum(ModType::Base, &["SoulEaterMax"], cfg),
        |v| v.as_number().unwrap_or(BASE_MAX_SOULS),
    );
    for flags in [ModFlags::ATTACK, ModFlags::CAST] {
        env.db.add_mod(
            Mod::number("Speed", ModType::Inc, 5.0)
                .with_flags(flags)
                .with_tag(ModTag::Multiplier(MultiplierTag {
                    var: "SoulEaterStack".to_owned(),
                    limit: Some(max),
                    ..MultiplierTag::default()
                }))
                .with_source("Base"),
        );
    }
}

/// Leech effects that persist at a full pool count as leeching (`CalcPerform.lua:922-929`).
fn leeching_at_full_pool(env: &mut Env<'_>, cfg: &EvalConfig) {
    if env.db.flag(&["CanLeechLifeOnFullLife"], cfg) && !env.db.flag(&["GhostReaver"], cfg) {
        env.db.state.set_condition("Leeching", true);
        env.db.state.set_condition("LeechingLife", true);
    }
    if env
        .db
        .flag(&["CanLeechEnergyShieldOnFullEnergyShield"], cfg)
    {
        env.db.state.set_condition("Leeching", true);
        env.db.state.set_condition("LeechingEnergyShield", true);
    }
}

fn adrenaline(env: &mut Env<'_>, cfg: &EvalConfig) {
    if !env.db.flag(&["Adrenaline"], cfg) && !has_condition(env, "Adrenaline") {
        return;
    }
    let effect = 1.0 + env.db.sum(ModType::Inc, &["BuffEffectOnSelf"], cfg) / 100.0;
    for (name, kind, amount, flags) in [
        ("Damage", ModType::Inc, 100.0, ModFlags::NONE),
        ("Speed", ModType::Inc, 25.0, ModFlags::ATTACK),
        ("Speed", ModType::Inc, 25.0, ModFlags::CAST),
        ("MovementSpeed", ModType::Inc, 25.0, ModFlags::NONE),
        (
            "PhysicalDamageReduction",
            ModType::Base,
            10.0,
            ModFlags::NONE,
        ),
    ] {
        env.db.add_mod(
            Mod::number(name, kind, (amount * effect).floor())
                .with_flags(flags)
                .with_source("Adrenaline"),
        );
    }
}

/// Unholy Might converts physical damage to chaos damage, and Chaotic Might adds it as extra chaos
/// damage (`CalcPerform.lua:765-780`).
fn mights(env: &mut Env<'_>, cfg: &EvalConfig) {
    let effect = 1.0 + env.db.sum(ModType::Inc, &["BuffEffectOnSelf"], cfg) / 100.0;
    if env.db.flag(&["UnholyMight"], cfg) || has_condition(env, "UnholyMight") {
        let source = "Unholy Might";
        let penetration = env
            .db
            .sum(ModType::Base, &["UnholyMightAlsoChaosPenetration"], cfg);
        for m in [
            Mod::number(
                "PhysicalDamageConvertToChaos",
                ModType::Base,
                (100.0 * effect).floor(),
            ),
            Mod::number("ChaosPenetration", ModType::Base, penetration * effect),
            Mod::flag("Condition:CanWither"),
        ] {
            env.db.add_mod(m.with_source(source));
        }
    }
    if env.db.flag(&["ChaoticMight"], cfg) || has_condition(env, "ChaoticMight") {
        let gain = (30.0 * effect).floor();
        env.db.add_mod(
            Mod::number("PhysicalDamageGainAsChaos", ModType::Base, gain)
                .with_source("Chaotic Might"),
        );
    }
}

pub(super) fn apply_named_buffs(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = EvalConfig::default();
    // `DisableWeapons` (Manifested Dancing Dervishes) leaves the player unarmed
    // (`CalcPerform.lua:3585-3591`).
    if env.db.flag(&["DisableWeapons"], &cfg) {
        env.db.state.set_condition("Unarmed", true);
        // Upstream checks `env.player.Gloves`, which is never set (`CalcPerform.lua:3588`).
        env.db.state.set_condition("Unencumbered", true);
    }
    if !env.mode.combat() {
        return;
    }
    elusive(env, &cfg, out);
    adrenaline(env, &cfg);
    mights(env, &cfg);
    leeching_at_full_pool(env, &cfg);
    self_debuffs::apply(env);
    if env.db.flag(&["Onslaught"], &cfg) || has_condition(env, "Onslaught") {
        env.db.state.set_condition("Onslaught", true);
        let flask_inc = env
            .db
            .state
            .stats
            .get("SilverFlaskEffectInc")
            .copied()
            .unwrap_or(0.0);
        let onslaught_inc =
            env.db
                .sum(ModType::Inc, &["OnslaughtEffect", "BuffEffectOnSelf"], &cfg);
        let effect = (20.0 * (1.0 + (flask_inc + onslaught_inc) / 100.0)).floor();
        env.db.add_mod(
            Mod::number("Speed", ModType::Inc, effect)
                .with_flags(ModFlags::ATTACK)
                .with_source("Onslaught"),
        );
        env.db.add_mod(
            Mod::number("Speed", ModType::Inc, effect)
                .with_flags(ModFlags::CAST)
                .with_source("Onslaught"),
        );
        env.db
            .add_mod(Mod::number("MovementSpeed", ModType::Inc, effect).with_source("Onslaught"));
    }
    tailwind(env, &cfg);
    convergence::apply(env, &cfg);
    if has_condition(env, "CanHaveSoulEater") {
        soul_eater(env, &cfg);
    }
    if has_condition(env, "AffectedByArcaneSurge") || has_condition(env, "ArcaneSurge") {
        env.db.state.set_condition("AffectedByArcaneSurge", true);
        let inc = env.db.sum(
            ModType::Inc,
            &["ArcaneSurgeEffect", "BuffEffectOnSelf"],
            &cfg,
        );
        let player_cfg = EvalConfig {
            actor: Some("player".to_owned()),
            ..EvalConfig::default()
        };
        let flask_share = env.db.sum(ModType::Inc, &["FlaskEffect"], &player_cfg) / 100.0
            * env
                .db
                .sum(ModType::Base, &["FlaskEffectToArcaneSurgeEffect"], &cfg)
            / 100.0;
        let effect = 1.0 + inc / 100.0 + flask_share;
        let mana_regen = env
            .db
            .max_val(&["ArcaneSurgeManaRegen"], &cfg)
            .unwrap_or(30.0)
            * effect;
        let cast_speed = env
            .db
            .max_val(&["ArcaneSurgeCastSpeed"], &cfg)
            .unwrap_or(20.0)
            * effect;
        env.db.add_mod(
            Mod::number("ManaRegen", ModType::Inc, mana_regen).with_source("Arcane Surge"),
        );
        env.db.add_mod(
            Mod::number("Speed", ModType::Inc, cast_speed)
                .with_flags(ModFlags::CAST)
                .with_source("Arcane Surge"),
        );
        if env.db.flag(&["ArcaneSurgeCastSpeedToMovementSpeed"], &cfg) {
            env.db.add_mod(
                Mod::number("MovementSpeed", ModType::Inc, cast_speed).with_source("Arcane Surge"),
            );
        }
        let spell_dmg = env.db.max_val(&["ArcaneSurgeDamage"], &cfg).unwrap_or(0.0);
        if spell_dmg != 0.0 {
            env.db.add_mod(
                Mod::number("Damage", ModType::More, spell_dmg * effect)
                    .with_flags(ModFlags::SPELL)
                    .with_source("Arcane Surge"),
            );
        }
    }
    apply_consecrated_ground(env);
}

fn consecrated_ground_effect(env: &Env<'_>) -> f64 {
    let names = ["ConsecratedGroundEffect"];
    1.0 + env.db.sum(ModType::Inc, &names, &EvalConfig::default()) / 100.0
}

/// Consecrated Ground under the enemy (`CalcPerform.lua:3773`).
pub(super) fn consecrated_ground_on_enemy(env: &mut Env<'_>) {
    let cfg = EvalConfig::default();
    if !env.enemy_db.get_condition("OnConsecratedGround", &cfg) {
        return;
    }
    let taken = env
        .enemy_db
        .sum(ModType::Inc, &["DamageTakenConsecratedGround"], &cfg);
    let taken = (taken * consecrated_ground_effect(env)).floor();
    env.enemy_db
        .add_mod(Mod::number("DamageTaken", ModType::Inc, taken).with_source("Consecrated Ground"));
}

/// Consecrated Ground reduces curse effect on the actor (`CalcPerform.lua:3243-3245`).
pub(super) fn consecrated_ground_curse_effect(env: &mut Env<'_>) {
    if env
        .db
        .get_condition("OnConsecratedGround", &EvalConfig::default())
    {
        let amount = -50.0 * consecrated_ground_effect(env);
        env.db.add_mod(
            Mod::number("CurseEffectOnSelf", ModType::Inc, amount)
                .with_source("Consecrated Ground"),
        );
    }
}

/// Consecrated Ground under the actor (`CalcPerform.lua:820-823`).
fn apply_consecrated_ground(env: &mut Env<'_>) {
    if !has_condition(env, "OnConsecratedGround") {
        return;
    }
    let cfg = EvalConfig::default();
    let effect = consecrated_ground_effect(env);
    let source = "Consecrated Ground";
    let accuracy = env
        .db
        .sum(ModType::Inc, &["ConsecratedGroundAlsoAccuracy"], &cfg);
    env.db
        .add_mod(Mod::number("LifeRegenPercent", ModType::Base, 5.0 * effect).with_source(source));
    env.db.add_mod(
        Mod::number("Accuracy", ModType::Inc, (accuracy * effect).floor()).with_source(source),
    );
}
