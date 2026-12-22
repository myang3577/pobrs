//! Effects of Adrenaline, Chaotic Might, Soul Eater, and the presences (`CalcPerform.lua`).

use pob_core::mod_db::{
    EvalConfig, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, ModValue, MultiplierTag,
};

use super::has_condition;
use crate::calc::setup::Env;

pub(super) fn apply(env: &mut Env) {
    let cfg = EvalConfig::default();
    let effect = 1.0 + env.db.sum(ModType::Inc, &["BuffEffectOnSelf"], &cfg) / 100.0;
    if env.db.flag(&["ChaoticMight"], &cfg) || has_condition(env, "ChaoticMight", &cfg) {
        env.db.add_mod(
            Mod::number(
                "PhysicalDamageGainAsChaos",
                ModType::Base,
                (30.0 * effect).floor(),
            )
            .with_source("Chaotic Might"),
        );
    }
    if env.db.flag(&["Adrenaline"], &cfg) || has_condition(env, "Adrenaline", &cfg) {
        let source = "Adrenaline";
        let speed = (25.0 * effect).floor();
        env.db.add_list(&[
            Mod::number("Damage", ModType::Inc, (100.0 * effect).floor()).with_source(source),
            Mod::number("MovementSpeed", ModType::Inc, speed).with_source(source),
            Mod::number(
                "PhysicalDamageReduction",
                ModType::Base,
                (10.0 * effect).floor(),
            )
            .with_source(source),
        ]);
        for flags in [ModFlags::ATTACK, ModFlags::CAST] {
            env.db.add_mod(
                Mod::number("Speed", ModType::Inc, speed)
                    .with_flags(flags)
                    .with_source(source),
            );
        }
    }
    apply_presence(&mut env.db);
    apply_mysticism(
        &mut env.db,
        env.game_constants.mysticism_buff_more_spell_damage,
    );
    apply_presence(&mut env.enemy_db);
    apply_soul_eater(&mut env.db);
    apply_unraveling(&mut env.db);
    apply_incision(env);
}

fn apply_mysticism(db: &mut ModDB<'_>, base_more: f64) {
    let cfg = EvalConfig::default();
    if db.flag(&["Mysticism"], &cfg) {
        let inc = db.sum(ModType::Inc, &["BuffEffectOnSelf", "MysticismEffect"], &cfg);
        let more = (base_more * (1.0 + inc / 100.0)).floor();
        db.add_list(&[
            Mod::number("Damage", ModType::More, more)
                .with_flags(ModFlags::SPELL)
                .with_source("Mysticism"),
            Mod::flag("SpellCostESInsteadOfMana").with_source("Mysticism"),
        ]);
    }
}

/// Adds the effects of Malediction and Maddening Presence on an actor.
fn apply_presence(db: &mut ModDB<'_>) {
    let cfg = EvalConfig::default();
    for (flag, source, stats) in [
        (
            "HasMalediction",
            "Malediction",
            [("DamageTaken", 10.0), ("Damage", -10.0)],
        ),
        (
            "HasMaddeningPresence",
            "Maddening Presence",
            [("ActionSpeed", -10.0), ("Damage", -10.0)],
        ),
    ] {
        if db.flag(&[flag], &cfg) {
            db.add_list(
                &stats.map(|(stat, value)| {
                    Mod::number(stat, ModType::Inc, value).with_source(source)
                }),
            );
        }
    }
}

fn apply_soul_eater(db: &mut ModDB<'_>) {
    let cfg = EvalConfig::default();
    if !db.get_condition("CanHaveSoulEater", &cfg) {
        return;
    }
    let limit = match db.override_val(&["SoulEaterMax"], &cfg) {
        Some(ModValue::Number(limit)) => limit,
        _ => db.sum(ModType::Base, &["SoulEaterMax"], &cfg),
    };
    db.add_mod(
        Mod::number("Multiplier:SoulEater", ModType::Base, 1.0)
            .with_source("Base")
            .with_tag(ModTag::Multiplier(MultiplierTag {
                var: "SoulEaterStack".to_owned(),
                limit: Some(limit),
                ..MultiplierTag::default()
            })),
    );
}

/// The chaos damage of a character with Unravelling can inflict an elemental ailment.
fn apply_unraveling(db: &mut ModDB<'_>) {
    if !db.flag(&["Unravelling"], &EvalConfig::default()) {
        return;
    }
    for (flag, element) in [
        ("ChaosCanFreeze", "Cold"),
        ("ChaosCanIgnite", "Fire"),
        ("ChaosCanShock", "Lightning"),
    ] {
        let unravels = ModTag::condition(&format!("{element}Unravel"));
        db.add_mod(Mod::flag(flag).with_tag(unravels));
    }
}

fn apply_incision(env: &mut Env) {
    let cfg = EvalConfig::default();
    if !has_condition(env, "CanInflictIncision", &cfg) {
        return;
    }
    let effect = 1.0 + env.db.sum(ModType::Inc, &["IncisionEffect"], &cfg) / 100.0;
    env.enemy_db.add_mod(
        Mod::number("SelfBleedChance", ModType::Base, 10.0 * effect)
            .with_source("Incision")
            .with_tag(ModTag::Multiplier(MultiplierTag {
                var: "IncisionStack".to_owned(),
                limit: Some(10.0),
                ..MultiplierTag::default()
            })),
    );
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType};
    use serde_json::json;

    use super::apply;
    use crate::calc::config::{apply_unholy_might, enemy::apply_armor_break};
    use crate::calc::offense::ancestral_boost_mods;
    use crate::calc::setup::{Env, actor_base_mods};

    #[test]
    fn buff_and_threshold_magnitudes_read_exported_game_constants() -> Result<(), String> {
        let constants = pob_fixtures::poe2_constants_with(json!({
            "game_constants": {
                "UnholyMightBaseMagnitude": 42,
                "MysticismBuffMoreSpellDamage": 27,
                "SunderedArmourIncreasedPhysicalDamageTaken": 33,
                "AncestralBoostDamagePlusPercentFinal": 45,
                "AncestralBoostAreaPlusPercent": 38,
                "PlayerAilmentThresholdLifeFactor": 0.75
            }
        }))
        .map_err(|err| err.to_string())?;
        let parser = crate::mod_parser::ModParser::empty();
        let mut env = Env::new(&constants, &parser);
        env.db.add_list(&[
            Mod::flag("UnholyMight"),
            Mod::flag("Mysticism"),
            Mod::number("Life", ModType::Base, 1000.0),
        ]);
        env.enemy_db.state.set_condition("ArmourFullyBroken", true);

        apply(&mut env);
        apply_unholy_might(&mut env);
        apply_armor_break(&mut env, &EvalConfig::default());

        let spell = EvalConfig {
            flags: ModFlags::SPELL,
            ..EvalConfig::default()
        };
        let hit = EvalConfig {
            flags: ModFlags::HIT,
            ..EvalConfig::default()
        };
        assert!((env.db.more(&["Damage"], &spell) - 1.27).abs() < 1e-9);
        assert!(
            (env.db.sum(
                ModType::Base,
                &["DamageGainAsChaos"],
                &EvalConfig::default()
            ) - 42.0)
                .abs()
                < 1e-9
        );
        assert!(
            (env.enemy_db
                .sum(ModType::Inc, &["PhysicalDamageTaken"], &hit)
                - 33.0)
                .abs()
                < 1e-9
        );

        let boost = ancestral_boost_mods(&constants.game_constants);
        let boost_val = |name: &str| {
            boost
                .iter()
                .find(|m| m.name == name)
                .and_then(|m| m.value.as_number())
        };
        assert_eq!(boost_val("AncestralBoostMoreDamage"), Some(45.0));
        assert_eq!(boost_val("AncestralBoostAreaOfEffect"), Some(38.0));

        let base = actor_base_mods(&env, &constants);
        let threshold = base
            .iter()
            .find(|m| m.name == "AilmentThreshold")
            .and_then(|m| m.value.as_number());
        assert_eq!(threshold, Some(75.0));
        Ok(())
    }
}
