//! Effects of Adrenaline, Chaotic Might, Satiated, Soul Eater, and the presences
//! (`CalcPerform.lua`).

use pob_core::mod_db::{
    EvalConfig, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, ModValue, MultiplierTag,
};

use pob_data_gen::constants::Poe2GameConstants;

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
    apply_bloodwell(env, effect);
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
    apply_satiated(&mut env.db, &env.game_constants);
    apply_soul_eater(&mut env.db);
    apply_unraveling(&mut env.db);
    apply_incision(env);
}

fn apply_bloodwell(env: &mut Env, effect: f64) {
    let cfg = EvalConfig::default();
    if !env.db.flag(&["Bloodwell"], &cfg) {
        return;
    }
    let max_charges = env
        .db
        .state
        .multipliers
        .get("ManaFlask2MaxCharges")
        .copied()
        .unwrap_or(0.0);
    let charges = match env.db.override_val(&["BloodwellChargesConsumed"], &cfg) {
        Some(ModValue::Number(value)) => value.min(max_charges),
        _ => max_charges,
    };
    let per_charge = env
        .game_constants
        .bloodwell_magnitude_per_charges_multiplier;
    let gain = (charges * per_charge * effect).floor();
    env.db
        .add_mod(Mod::number("DamageGainAsPhysical", ModType::Base, gain).with_source("Bloodwell"));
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

/// Adds the effects of the Satiated stacks.
fn apply_satiated(db: &mut ModDB<'_>, game: &Poe2GameConstants) {
    let cfg = EvalConfig::default();
    if !db.get_condition("CanGainSatiated", &cfg) {
        return;
    }
    let names = ["MaximumSatiated"];
    let max_stacks = db.sum(ModType::Base, &names, &cfg)
        * (1.0 + db.sum(ModType::Inc, &names, &cfg) / 100.0)
        * db.more(&names, &cfg);
    let per_stack = |name, mod_type, value| {
        Mod::number(name, mod_type, value)
            .with_source("Satiated")
            .with_tag(ModTag::Multiplier(MultiplierTag {
                var: "SatiatedStack".to_owned(),
                limit: Some(max_stacks),
                ..MultiplierTag::default()
            }))
    };
    db.add_list(&[
        per_stack(
            "Life",
            ModType::Inc,
            game.satiation_base_maximum_life_plus_percent_per_stack,
        ),
        per_stack(
            "DamageGainAsPhysical",
            ModType::Base,
            game.satiation_base_percent_damage_gained_as_phys_per_stack,
        ),
    ]);
    if db.sum(ModType::Base, &["Multiplier:SatiatedStack"], &cfg) >= max_stacks {
        db.add_mod(Mod::flag("Condition:HaveMaximumSatiated"));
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

    #[test]
    fn bloodwell_scales_with_consumed_mana_flask_charges_and_buff_effect() -> Result<(), String> {
        let constants = pob_fixtures::poe2_constants().map_err(|e| e.to_string())?;
        let parser = crate::mod_parser::ModParser::empty();
        let eval = |consumed: Option<f64>, buff_effect: f64| {
            let mut env = Env::new(&constants, &parser);
            env.db.add_mod(Mod::flag("Bloodwell"));
            env.db.state.set_multiplier("ManaFlask2MaxCharges", 250.0);
            if let Some(charges) = consumed {
                env.db.add_mod(Mod::number(
                    "BloodwellChargesConsumed",
                    ModType::Override,
                    charges,
                ));
            }
            if buff_effect != 0.0 {
                env.db
                    .add_mod(Mod::number("BuffEffectOnSelf", ModType::Inc, buff_effect));
            }
            apply(&mut env);
            env.db.sum(
                ModType::Base,
                &["DamageGainAsPhysical"],
                &EvalConfig::default(),
            )
        };
        assert_eq!(eval(None, 0.0), 25.0);
        assert_eq!(eval(Some(123.0), 0.0), 12.0);
        assert_eq!(eval(Some(400.0), 0.0), 25.0);
        assert_eq!(eval(Some(123.0), 50.0), 18.0);
        Ok(())
    }

    #[test]
    fn zero_recovery_mana_flask_sets_used_recently_without_active_effect() -> Result<(), String> {
        use crate::calc::config::flasks::apply_active_flasks_buffs;
        use crate::calc::items::{ActiveConsumable, ConsumableKind, ConsumableRarity};

        let constants = pob_fixtures::poe2_constants().map_err(|e| e.to_string())?;
        let parser = crate::mod_parser::ModParser::empty();
        let run = |recovery_more: f64| {
            let mut env = Env::new(&constants, &parser);
            env.gear.active_flasks.push(ActiveConsumable {
                item_id: 1,
                slot: "Flask 2".to_owned(),
                base_name: "Anemic Flask".to_owned(),
                title: "Cradle of Blood".to_owned(),
                kind: ConsumableKind::Mana,
                rarity: ConsumableRarity::UniqueOrRelic,
                quality: 0.0,
                duration: 3.0,
                base_recovery: 333.0,
                local_effect_inc: 0.0,
                recovery_inc: 0.0,
                recovery_more,
                rate_inc: 0.0,
                instant_perc: 0.0,
                duration_inc: 0.0,
                duration_more: 1.0,
                life_effect_not_removed: false,
                mana_effect_not_removed: false,
                buff_mods: Vec::new(),
                item_mods: Vec::new(),
            });
            apply_active_flasks_buffs(&mut env);
            let cfg = EvalConfig::default();
            (
                env.db.get_condition("UsingFlask", &cfg),
                env.db.get_condition("UsingAnemicFlask", &cfg),
                env.db.get_condition("UsingManaFlask", &cfg),
                env.db.get_condition("UsedManaFlaskInPast8Sec", &cfg),
            )
        };
        assert_eq!(run(0.0), (false, false, false, true));
        assert_eq!(run(1.0), (true, true, true, false));
        Ok(())
    }
}
