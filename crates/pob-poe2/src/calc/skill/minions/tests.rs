use std::collections::BTreeMap;

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{
    EvalConfig, Mod, ModStore, ModTag, ModType, ModValue, MultiplierTag, PerStatTag,
};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;
use serde_json::{Value, json};

use super::{Minion, minion_modifiers};
use crate::calc::defense;
use crate::calc::setup::Env;
use crate::calc::skill::{MainSkill, SkillSetup};

fn constants() -> Result<Poe2Constants, String> {
    pob_fixtures::poe2_constants_with(json!({
        "monster_tables": {
            "monsterAllyDamageTable": [10.0],
            "monsterAllyLifeTable": [500.0],
            "minionLevelTable": [5.0]
        }
    }))
    .map_err(|e| e.to_string())
}

fn skill(id: &str, types: &[&str]) -> Value {
    json!({
        "quality_stats": [], "alt_quality_stats": [], "id": id, "name": id, "is_support": false,
        "skill_types": types, "require_skill_types": [], "add_skill_types": [],
        "exclude_skill_types": [], "levels": [],
        "stat_sets": [{"base_flags": [], "stat_map": {}, "stat_keys": [], "constant_stats": [],
                       "levels": []}]
    })
}

/// A skill that summons a minion with the modifiers `mods`.
fn minion_data(mods: &Value) -> Result<GameDataBundle, String> {
    let mut summon = skill("SummonTest", &[]);
    summon["minion_list"] = json!(["MinionTest"]);
    serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "t", "gems": [], "bases": [],
        "skills": [summon, skill("MinionHit", &["Attack"])],
        "minions": {
            "MinionTest": {
                "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0,
                "damage_spread": 0, "base_damage_ignores_attack_speed": false, "hostile": false,
                "name": "MinionTest", "life": 1.0, "damage": 1.0, "attack_time": 1.0,
                "skill_list": ["MinionHit"], "mod_list": mods
            }
        }
    })))
    .map_err(|e| e.to_string())
}

/// The minion of the first skill of `data`, with the buffs of the player.
fn minion<'a>(
    env: &'a Env<'a>,
    data: &'a GameDataBundle,
    constants: &Poe2Constants,
) -> Result<Minion<'a>, String> {
    let summon = MainSkill {
        skill: &data.skills[0],
        gem: None,
        default_level: 1,
        group_gems: &[],
        minion: None,
        granted_by_support: false,
        from_item: false,
        use_default_curse_stats: false,
    };
    let doc = BuildDocument::parse("<PathOfBuilding2><Build/></PathOfBuilding2>")
        .map_err(|e| e.to_string())?;
    let mut minion = Minion::new((env, env), &summon, None, None, &doc, data, constants)
        .ok_or_else(|| "expected a minion".to_owned())?;
    minion.apply_buffs(env);
    Ok(minion)
}

fn list_mod(name: &str, inner: &Mod) -> Result<Mod, String> {
    let json = serde_json::to_string(inner).map_err(|e| e.to_string())?;
    let entry = BTreeMap::from([("mod".to_owned(), ModValue::Text(json))]);
    Ok(Mod::new(name, ModType::List, ModValue::ListEntry(entry)))
}

fn increased_damage(minion: &Minion<'_>) -> f64 {
    minion
        .env
        .db
        .sum(ModType::Inc, &["Damage"], &EvalConfig::default())
}

fn per_int(actor: &str) -> ModTag {
    ModTag::PerStat(PerStatTag {
        stat: "Int".to_owned(),
        actor: Some(actor.to_owned()),
        div: Some(100.0),
        ..PerStatTag::default()
    })
}

#[test]
fn minion_life_applies_innate_mod_list() -> Result<(), String> {
    let constants = constants()?;
    let parser = crate::mod_parser::ModParser::empty();
    let env = Env::new(&constants, &parser);
    let data = minion_data(&json!([
        {"name": "Life", "mod_type": "OVERRIDE", "value": 1.0, "flags": 0, "keyword_flags": 0, "tags": []}
    ]))?;
    assert_eq!(
        defense::life(&mut minion(&env, &data, &constants)?.env),
        1.0
    );
    let data = minion_data(&json!([]))?;
    assert_eq!(
        defense::life(&mut minion(&env, &data, &constants)?.env),
        500.0
    );
    Ok(())
}

#[test]
fn minion_modifiers_filters_entries_by_minion_type() -> Result<(), String> {
    let constants = constants()?;
    let parser = crate::mod_parser::ModParser::empty();
    let mut env = Env::new(&constants, &parser);
    let mut life = list_mod("MinionModifier", &Mod::number("Life", ModType::Inc, 20.0))?;
    if let ModValue::ListEntry(entry) = &mut life.value {
        entry.insert("type".to_owned(), ModValue::Text("RaisedSkeleton".into()));
    }
    env.db.add_mod(life);
    env.db.add_mod(list_mod(
        "MinionModifier",
        &Mod::number("Damage", ModType::Inc, 15.0),
    )?);
    let names = |id: &str| -> Vec<String> {
        minion_modifiers(&env, id, &SkillSetup::default(), &EvalConfig::default())
            .into_iter()
            .map(|m| m.name)
            .collect()
    };
    assert_eq!(names("RaisedSkeleton"), ["Life", "Damage"]);
    assert_eq!(names("TestWolf"), ["Damage"]);
    Ok(())
}

#[test]
fn minion_and_parent_scaling_tags_keep_their_order() -> Result<(), String> {
    let constants = constants()?;
    let data = minion_data(&json!([]))?;
    let parser = crate::mod_parser::ModParser::empty();
    let mut env = env_with_int(&constants, &parser, 300.0);
    // The minion has level 5.
    let damage = Mod::number("Damage", ModType::Inc, 10.0)
        .with_tag(ModTag::Multiplier(MultiplierTag {
            var: "Level".to_owned(),
            base: 5.0,
            ..MultiplierTag::default()
        }))
        .with_tag(per_int("parent"));
    env.db.add_mod(list_mod("MinionModifier", &damage)?);
    // (10 x 5 + 5) x 3
    assert_eq!(increased_damage(&minion(&env, &data, &constants)?), 165.0);
    Ok(())
}

#[test]
fn minion_has_innate_mods_and_visible_minions_have_ally_auras() -> Result<(), String> {
    let constants = constants()?;
    let cfg = EvalConfig::default();
    let parser = crate::mod_parser::ModParser::empty();
    let mut env = Env::new(&constants, &parser);
    env.db.add_list(
        &parser
            .parse_mod("Allies in your Presence deal 50% increased Damage")
            .mods,
    );

    // Innate `Speed MORE 40` and the ally aura both apply by default.
    let data = minion_data(&json!([
        {"name": "Speed", "mod_type": "MORE", "value": 40.0, "flags": 0, "keyword_flags": 0, "tags": []}
    ]))?;
    let visible = minion(&env, &data, &constants)?;
    assert!((visible.env.db.more(&["Speed"], &cfg) - 1.4).abs() < 1e-9);
    assert_eq!(increased_damage(&visible), 50.0);

    // The `HiddenMonster` innate flag blocks ally auras.
    let hidden_data = minion_data(&json!([
        {"name": "HiddenMonster", "mod_type": "FLAG", "value": 1.0, "flags": 0, "keyword_flags": 0, "tags": []}
    ]))?;
    assert_eq!(
        increased_damage(&minion(&env, &hidden_data, &constants)?),
        0.0
    );

    // `SelfAurasCannotAffectAllies` of the player blocks ally auras.
    env.db.add_mod(Mod::flag("SelfAurasCannotAffectAllies"));
    assert_eq!(increased_damage(&minion(&env, &data, &constants)?), 0.0);
    Ok(())
}

fn env_with_int<'a>(
    constants: &'a Poe2Constants,
    parser: &'a crate::mod_parser::ModParser,
    int: f64,
) -> Env<'a> {
    let mut env = Env::new(constants, parser);
    env.db.state.set_stat("Int", int);
    env
}

#[test]
fn extra_aura_evaluates_enemy_conditions_and_player_actor_alias() -> Result<(), String> {
    let constants = constants()?;
    let data = minion_data(&json!([]))?;
    let parser = crate::mod_parser::ModParser::empty();
    let mut env = env_with_int(&constants, &parser, 200.0);
    let damage = Mod::number("Damage", ModType::Inc, 30.0);
    let aura = list_mod("ExtraAura", &damage)?.with_tag(ModTag::ActorCondition {
        actor: Some("enemy".to_owned()),
        var: Some("Shocked".to_owned()),
        neg: false,
    });
    env.db.add_mod(aura);
    let scaled = Mod::number("Damage", ModType::Inc, 10.0).with_tag(per_int("player"));
    env.db.add_mod(list_mod("MinionModifier", &scaled)?);

    assert_eq!(increased_damage(&minion(&env, &data, &constants)?), 20.0);
    env.enemy_db.state.set_condition("Shocked", true);
    assert_eq!(increased_damage(&minion(&env, &data, &constants)?), 50.0);
    Ok(())
}
