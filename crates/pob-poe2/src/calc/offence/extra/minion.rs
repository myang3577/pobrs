//! Minion actors of support-granted skills (`CalcActiveSkill.lua:955-1030`, `CalcPerform.lua`
//! `initMinionModDB`, and `Calcs.lua:362-373`). The minion uses the player offence calculation
//! with its own modifiers and weapon.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::{GameDataBundle, MinionDef, SkillDef};

use crate::calc::items::{Gear, WEAPON_DAMAGE, Weapon};
use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;
use crate::calc::skill::minions::{innate_mods, list_entry_mod, minion_level, minion_modifiers};

/// Critical damage bonus that player minions have besides the monster constant
/// (`data.playerMinionIntrinsicStats`, `Misc.lua:283-288`).
const MINION_INTRINSIC_CRIT_BONUS: f64 = 70.0;

/// A minion and the first skill that it uses.
pub(in crate::calc::offence) struct MinionActor<'a> {
    pub env: Env<'a>,
    pub skill: &'a SkillDef,
}

/// Base modifiers of a minion (`initMinionModDB`).
fn base_mods(minion: &MinionDef, constants: &GameConstantsBundle) -> Vec<Mod> {
    let base = |name: &str, value: f64| Mod::number(name, ModType::Base, value).with_source("Base");
    let crit_bonus = constants
        .monster_constants
        .get("base_critical_hit_damage_bonus")
        .copied()
        .unwrap_or_default()
        + MINION_INTRINSIC_CRIT_BONUS;
    vec![
        base("CritMultiplier", crit_bonus),
        base("CritChanceCap", 100.0),
        base("FireResist", minion.fire_resist),
        base("ColdResist", minion.cold_resist),
        base("LightningResist", minion.lightning_resist),
        base("ChaosResist", minion.chaos_resist),
        base("ProjectileCount", 1.0),
        Mod::flag("CannotBeEvaded").with_source("Base"),
    ]
}

/// Weapon of a minion: its base damage at `level`, spread around the average
/// (`CalcActiveSkill.lua:984-1030`).
fn minion_weapon(minion: &MinionDef, level: u32, constants: &GameConstantsBundle) -> Weapon {
    let table = constants
        .monster_stat_at_level("monsterAllyDamageTable", level)
        .unwrap_or_default()
        .floor();
    let mut damage = table * minion.damage;
    if !minion.base_damage_ignores_attack_speed {
        damage *= minion.attack_time;
    }
    let physical = (
        (damage * (1.0 - minion.damage_spread)).floor(),
        (damage * (1.0 + minion.damage_spread)).floor(),
    );
    let mut damages = vec![(0.0, 0.0); WEAPON_DAMAGE.len()];
    damages[0] = physical;
    Weapon {
        kind: "None".to_owned(),
        damage: damages,
        crit_chance: minion.crit_chance.unwrap_or_default(),
        attack_rate: 1.0 / minion.attack_time,
        range: 0.0,
        reload_time: None,
        accuracy: 0.0,
    }
}

/// Copies the enemy modifiers and state, which the minion fights as well.
fn enemy_copy(env: &Env) -> ModDB<'static> {
    let mut db = ModDB::new();
    db.add_db(&env.enemy_db);
    db.state
        .conditions
        .clone_from(&env.enemy_db.state.conditions);
    db.state
        .multipliers
        .clone_from(&env.enemy_db.state.multipliers);
    db.state.stats.clone_from(&env.enemy_db.state.stats);
    db
}

/// Builds the minion that a skill with `setup` at `skill_level` summons. `None` when the skill
/// summons no known minion or the minion has no skill.
pub(in crate::calc::offence) fn minion_actor<'a>(
    env: &'a Env<'a>,
    summon: &SkillDef,
    setup: &SkillSetup,
    skill_level: u32,
    data: &'a GameDataBundle,
    constants: &GameConstantsBundle,
) -> Option<MinionActor<'a>> {
    let minion_id = summon.minion_list.first()?;
    let minion = data.minions.get(minion_id)?;
    let skill = data.skill_by_id(minion.skill_list.first()?)?;
    let level = minion_level(setup, skill_level, constants);
    let mut db = ModDB::new();
    db.state.actors.insert("parent".to_owned(), &env.db);
    db.state.actors.insert("player".to_owned(), &env.db);
    db.state.set_multiplier("Level", f64::from(level));
    db.add_list(&base_mods(minion, constants));
    db.add_list(&innate_mods(minion));
    db.add_list(&minion_modifiers(env, minion_id, setup));
    let cfg = EvalConfig::default();
    if !env.db.flag(&["SelfAurasCannotAffectAllies"], &cfg) && !db.flag(&["HiddenMonster"], &cfg) {
        let inc = db.sum(
            ModType::Inc,
            &["BuffEffectOnSelf", "AuraEffectOnSelf"],
            &cfg,
        );
        let more = db.more(&["BuffEffectOnSelf", "AuraEffectOnSelf"], &cfg);
        let aura_db = env.with_enemy();
        let auras: Vec<Mod> = aura_db
            .tabulate(Some(ModType::List), &["ExtraAura"], &cfg)
            .into_iter()
            .filter_map(|entry| list_entry_mod(&aura_db, entry.source_mod, &cfg, minion_id))
            .collect();
        db.scale_add_list(&auras, (1.0 + inc / 100.0) * more);
    }
    let gear = Gear {
        weapon: Some(minion_weapon(minion, level, constants)),
        ..Gear::default()
    };
    let actor = Env {
        db,
        enemy_db: enemy_copy(env),
        level,
        enemy_level: env.enemy_level,
        config: env.config.clone(),
        gear,
        warcries: env.warcries,
        misc: env.misc.clone(),
        game_constants: env.game_constants.clone(),
        ..Env::default()
    };
    Some(MinionActor { env: actor, skill })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pob_core::mod_db::{
        EvalConfig, Mod, ModStore, ModTag, ModType, ModValue, MultiplierTag, PerStatTag,
    };
    use pob_data_gen::constants::GameConstantsBundle;
    use pob_data_gen::game_data::{GameDataBundle, MinionDef};
    use serde_json::json;

    use super::{minion_actor, minion_weapon};
    use crate::calc::setup::Env;
    use crate::calc::skill::SkillSetup;

    fn constants_with_damage_table(table: &[f64]) -> Result<GameConstantsBundle, String> {
        serde_json::from_value(json!({
            "game": "poe2",
            "upstream_commit": "t",
            "character_constants": {},
            "monster_constants": {},
            "game_constants": {},
            "misc_constants": {},
            "monster_tables": {
                "monsterAllyDamageTable": table,
                "minionLevelTable": [1.0, 20.0]
            },
            "skill_stat_map": {}
        }))
        .map_err(|e| e.to_string())
    }

    #[test]
    fn minion_weapon_floors_spread_base_physical_damage() -> Result<(), String> {
        // Living Lightning at level 20: floor(50.39) = 50, damage = 0.35, spread = 0.8 -> (3, 31).
        let mut table = vec![10.0; 20];
        table[19] = 50.39;
        let constants = constants_with_damage_table(&table)?;
        let minion: MinionDef = serde_json::from_value(json!({
            "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "hostile": false, "skill_list": [],
            "name": "Living Lightning",
            "life": 1.0,
            "damage": 0.35,
            "damage_spread": 0.8,
            "attack_time": 1.0,
            "base_damage_ignores_attack_speed": true
        }))
        .map_err(|e| e.to_string())?;
        let weapon = minion_weapon(&minion, 20, &constants);
        assert_eq!(weapon.damage[0], (3.0, 31.0));
        Ok(())
    }

    fn minion_data(extra_mods: &serde_json::Value) -> Result<GameDataBundle, String> {
        serde_json::from_value(pob_fixtures::complete_game_data(json!({
            "game": "poe2",
            "upstream_commit": "t",
            "gems": [],
            "bases": [],
            "skills": [
                {
                    "quality_stats": [], "alt_quality_stats": [],
                    "id": "SummonTest", "name": "SummonTest", "is_support": false,
                    "skill_types": [], "require_skill_types": [], "add_skill_types": [],
                    "exclude_skill_types": [], "levels": [], "stat_sets": [{"base_flags": [], "stat_map": {}, "stat_keys": [], "constant_stats": [], "levels": []}],
                    "minion_list": ["MinionTest"]
                },
                {
                    "quality_stats": [], "alt_quality_stats": [],
                    "id": "MinionHit", "name": "MinionHit", "is_support": false,
                    "skill_types": ["Attack"], "require_skill_types": [], "add_skill_types": [],
                    "exclude_skill_types": [], "levels": [], "stat_sets": [{"base_flags": [], "stat_map": {}, "stat_keys": [], "constant_stats": [], "levels": []}]
                }
            ],
            "minions": {
                "MinionTest": {
                    "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "damage_spread": 0, "base_damage_ignores_attack_speed": false, "hostile": false,
                    "name": "MinionTest", "life": 1.0, "damage": 1.0, "attack_time": 1.0,
                    "skill_list": ["MinionHit"],
                    "mod_list": extra_mods
                }
            }
        })))
        .map_err(|e| e.to_string())
    }

    #[test]
    fn minion_and_parent_scaling_tags_keep_their_order() -> Result<(), String> {
        let data = minion_data(&json!([]))?;
        let constants = constants_with_damage_table(&[10.0])?;
        let mut env = Env::default();
        env.db.state.set_stat("Int", 300.0);
        let damage = Mod::number("Damage", ModType::Inc, 10.0)
            .with_tag(ModTag::Multiplier(MultiplierTag {
                var: "Level".to_owned(),
                base: 5.0,
                ..MultiplierTag::default()
            }))
            .with_tag(ModTag::PerStat(PerStatTag {
                stat: "Int".to_owned(),
                actor: Some("parent".to_owned()),
                div: Some(100.0),
                ..PerStatTag::default()
            }));
        let json = serde_json::to_string(&damage).map_err(|e| e.to_string())?;
        env.db.add_mod(Mod::new(
            "MinionModifier",
            ModType::List,
            ModValue::ListEntry(BTreeMap::from([("mod".to_owned(), ModValue::Text(json))])),
        ));
        let setup = SkillSetup {
            data: BTreeMap::from([("minionLevel".to_owned(), 2.0)]),
            ..SkillSetup::default()
        };
        let actor = minion_actor(&env, &data.skills[0], &setup, 1, &data, &constants)
            .ok_or("expected minion actor")?;
        let damage = actor
            .env
            .db
            .sum(ModType::Inc, &["Damage"], &EvalConfig::default());
        assert_eq!(damage, 75.0);
        Ok(())
    }

    #[test]
    fn minion_actor_applies_innate_mods_and_gates_ally_auras() -> Result<(), String> {
        let constants = constants_with_damage_table(&[10.0])?;
        let aura =
            crate::mod_parser::parse_mod("Allies in your Presence deal 50% increased Damage").mods;
        let mut env = Env::default();
        env.db.add_list(&aura);
        let setup = SkillSetup::default();
        let cfg = EvalConfig::default();

        // Innate `Speed MORE 40` and ally aura both apply by default.
        let data = minion_data(&json!([
            {"name": "Speed", "mod_type": "MORE", "value": 40.0, "flags": 0, "keyword_flags": 0, "tags": []}
        ]))?;
        let actor = minion_actor(&env, &data.skills[0], &setup, 1, &data, &constants)
            .ok_or("expected minion actor")?;
        assert!((actor.env.db.more(&["Speed"], &cfg) - 1.4).abs() < 1e-9);
        assert_eq!(actor.env.db.sum(ModType::Inc, &["Damage"], &cfg), 50.0);

        // `HiddenMonster` innate flag blocks ally auras.
        let hidden_data = minion_data(&json!([
            {"name": "HiddenMonster", "mod_type": "FLAG", "value": 1.0, "flags": 0, "keyword_flags": 0, "tags": []}
        ]))?;
        let hidden = minion_actor(
            &env,
            &hidden_data.skills[0],
            &setup,
            1,
            &hidden_data,
            &constants,
        )
        .ok_or("expected hidden minion actor")?;
        assert_eq!(hidden.env.db.sum(ModType::Inc, &["Damage"], &cfg), 0.0);

        // `SelfAurasCannotAffectAllies` on the player blocks ally auras.
        env.db.add_mod(Mod::flag("SelfAurasCannotAffectAllies"));
        let blocked = minion_actor(&env, &data.skills[0], &setup, 1, &data, &constants)
            .ok_or("expected minion actor")?;
        assert_eq!(blocked.env.db.sum(ModType::Inc, &["Damage"], &cfg), 0.0);
        Ok(())
    }

    #[test]
    fn extra_aura_evaluates_enemy_conditions_and_player_actor_alias() -> Result<(), String> {
        let data = minion_data(&json!([]))?;
        let constants = constants_with_damage_table(&[10.0])?;
        let mut env = Env::default();
        env.db.state.set_stat("Int", 200.0);

        let enemy_aura =
            Mod::number("Damage", ModType::Inc, 30.0).with_tag(ModTag::ActorCondition {
                actor: Some("enemy".to_owned()),
                var: Some("Shocked".to_owned()),
                neg: false,
            });
        let aura_json = serde_json::to_string(&Mod::number("Damage", ModType::Inc, 30.0))
            .map_err(|e| e.to_string())?;
        let mut aura_entry = Mod::new(
            "ExtraAura",
            ModType::List,
            ModValue::ListEntry(BTreeMap::from([(
                "mod".to_owned(),
                ModValue::Text(aura_json),
            )])),
        );
        aura_entry.tags = enemy_aura.tags;
        env.db.add_mod(aura_entry);

        let player_scaled =
            Mod::number("Damage", ModType::Inc, 10.0).with_tag(ModTag::PerStat(PerStatTag {
                stat: "Int".to_owned(),
                actor: Some("player".to_owned()),
                div: Some(100.0),
                ..PerStatTag::default()
            }));
        let scaled_json = serde_json::to_string(&player_scaled).map_err(|e| e.to_string())?;
        env.db.add_mod(Mod::new(
            "MinionModifier",
            ModType::List,
            ModValue::ListEntry(BTreeMap::from([(
                "mod".to_owned(),
                ModValue::Text(scaled_json),
            )])),
        ));

        let setup = SkillSetup::default();
        let cfg = EvalConfig::default();
        let unshocked = minion_actor(&env, &data.skills[0], &setup, 1, &data, &constants)
            .ok_or("expected minion actor")?;
        assert_eq!(unshocked.env.db.sum(ModType::Inc, &["Damage"], &cfg), 20.0);

        env.enemy_db.state.set_condition("Shocked", true);
        let shocked = minion_actor(&env, &data.skills[0], &setup, 1, &data, &constants)
            .ok_or("expected minion actor")?;
        assert_eq!(shocked.env.db.sum(ModType::Inc, &["Damage"], &cfg), 50.0);
        Ok(())
    }
}
