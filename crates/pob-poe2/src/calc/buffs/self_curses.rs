//! Extra curses that modifiers apply to the player (`CalcPerform.lua`).

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use crate::calc::config::curses::scale_curse_mod;
use crate::calc::setup::Env;
use crate::calc::skill::{self, BuildOptions};

pub(in crate::calc) fn apply_self_curses(
    env: &mut Env,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) {
    let curses: Vec<_> = env
        .db
        .list(&["ExtraCurse"], &EvalConfig::default())
        .iter()
        .filter_map(|value| {
            let ModValue::ListEntry(fields) = value else {
                return None;
            };
            if fields.get("applyToPlayer") != Some(&ModValue::Bool(true)) {
                return None;
            }
            let skill = match (fields.get("skillId"), fields.get("skillName")) {
                (Some(ModValue::Text(id)), _) => data.skill_by_id(id)?,
                (_, Some(ModValue::Text(name))) => data
                    .gems
                    .iter()
                    .filter(|gem| gem.name.eq_ignore_ascii_case(name))
                    .filter_map(|gem| data.skill_for_gem(gem))
                    .find(|skill| skill.skill_types.iter().any(|kind| kind == "AppliesCurse"))?,
                _ => return None,
            };
            let (level, use_default_curse_stats) = match fields.get("level") {
                Some(value) => (value.as_number()?, false),
                None => (1.0, true),
            };
            Some((skill, level, use_default_curse_stats))
        })
        .collect();
    for (skill, level, use_default_curse_stats) in curses {
        apply_curse(env, data, constants, skill, level, use_default_curse_stats);
    }
}

fn apply_curse(
    env: &mut Env,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    curse: &SkillDef,
    level: f64,
    use_default_curse_stats: bool,
) {
    let cfg = EvalConfig::default();
    if env.db.sum(ModType::Base, &["AvoidCurse"], &cfg) >= 100.0 {
        return;
    }
    let setup = skill::build_skill_with_curse_defaults(
        curse,
        None,
        &[],
        data,
        constants,
        level - 1.0,
        BuildOptions {
            collect_globals: true,
            include_alt_quality: false,
            minion: None,
            granted_by_support: false,
            level_db: &env.db,
        },
        use_default_curse_stats,
    );
    let mut curse_db = ModDB::new();
    curse_db.add_list(&setup.mods);

    let state = &mut env.db.state;
    let count = state.multipliers.get("CurseOnSelf").copied().unwrap_or(0.0);
    state.set_condition("Cursed", true);
    state.set_condition(&format!("AffectedBy{}", curse.name.replace(' ', "")), true);
    state.set_multiplier("CurseOnSelf", count + 1.0);

    let curse_cfg = EvalConfig {
        skill_name: Some(curse.name.clone()),
        ..EvalConfig::default()
    };
    let inc = env.db.sum(ModType::Inc, &["CurseEffectOnSelf"], &curse_cfg)
        + curse_db.sum(ModType::Inc, &["CurseEffectAgainstPlayer"], &cfg);
    let more = env.db.more(&["CurseEffectOnSelf"], &curse_cfg)
        * curse_db.more(&["CurseEffectAgainstPlayer"], &cfg);
    let scale = ((1.0 + inc / 100.0) * more).max(0.0);
    for global in setup.global_mods {
        if global.effect_type == "Curse" {
            env.db.add_mod(scale_curse_mod(env, global.modifier, scale));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pob_core::build_xml::BuildDocument;
    use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType, ModValue};
    use serde_json::json;

    use super::apply_self_curses;
    use crate::calc::calculate_build;
    use crate::calc::setup::Env;
    use crate::calc::tests::{constants, game_data, ranger_tree};

    fn elemental_weakness_data() -> Result<pob_data_gen::game_data::GameDataBundle, String> {
        let skill = json!({
            "id": "ElementalWeaknessPlayer",
            "name": "Elemental Weakness",
            "is_support": false,
            "cast_time": 0.5,
            "base_effectiveness": null,
            "incremental_effectiveness": null,
            "damage_effectiveness": null,
            "quality_stats": [],
            "alt_quality_stats": [],
            "skill_types": ["Spell", "AppliesCurse"],
            "require_skill_types": [],
            "add_skill_types": [],
            "exclude_skill_types": [],
            "levels": [{ "level": 1, "level_requirement": 1, "stat_interpolation": [], "cost": {}, "reservation": {} }],
            "stat_sets": [{
                "label": null,
                "base_flags": ["spell", "curse", "duration"],
                "stat_keys": [
                    "base_skill_buff_all_elements_resistance_%_to_apply",
                    "base_skill_effect_duration"
                ],
                "constant_stats": [],
                "stat_map": {
                    "base_skill_buff_all_elements_resistance_%_to_apply": {
                        "base": null, "div": null, "groups": [], "mult": null, "skill_flag": null, "value": null,
                        "mods": [{
                            "name": "ElementalResist", "mod_type": "BASE", "value": null,
                            "flags": 0, "keyword_flags": 0,
                            "tags": [{ "type": "GlobalEffect", "effectType": "Curse" }]
                        }]
                    },
                    "base_skill_effect_duration": {
                        "base": null, "div": 1000.0, "groups": [], "mult": null, "skill_flag": null, "value": null,
                        "mods": [{
                            "name": "SkillData", "mod_type": "LIST", "value": { "key": "duration" },
                            "flags": 0, "keyword_flags": 0, "tags": []
                        }]
                    }
                },
                "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [1, 1], "values": [-15.0, 8000.0] }]
            }]
        });
        let gem = json!({
            "id": "G/ElementalWeakness",
            "name": "Elemental Weakness",
            "granted_effect_id": "ElementalWeaknessPlayer",
            "is_support": false,
            "natural_max_level": 20,
            "req_str": 0,
            "req_dex": 0,
            "req_int": 0,
            "additional_granted_effect_ids": [],
            "secondary_granted_effect_id": null,
            "tags": ["spell", "curse"]
        });
        let ring = json!({
            "name": "Iron Ring",
            "item_type": "Ring",
            "sub_type": null,
            "tags": ["ring"],
            "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
            "implicit": null, "implicit_mod_types": [],
            "weapon": null, "armour": null, "flask": null, "charm": null, "tincture": null,
            "spirit": null, "charm_limit": null, "socket_limit": null, "jewel_socket_limit": null,
            "granted_skills_have_no_reservation": false, "hidden": false
        });
        game_data(
            &json!({
                "game": "poe2",
                "upstream_commit": "t",
                "bases": [ring],
                "gems": [gem],
                "skills": [skill]
            })
            .to_string(),
        )
    }

    #[test]
    fn unlevelled_extra_curse_on_player_uses_default_curse_stats() -> Result<(), String> {
        let data = elemental_weakness_data()?;
        let constants = constants()?;
        let parser = crate::mod_parser::ModParser::empty();
        let eval = |level: Option<f64>| {
            let mut env = Env::new(&constants, &parser);
            let mut fields = BTreeMap::from([
                (
                    "skillName".to_owned(),
                    ModValue::Text("Elemental Weakness".to_owned()),
                ),
                ("applyToPlayer".to_owned(), ModValue::Bool(true)),
            ]);
            if let Some(level) = level {
                fields.insert("level".to_owned(), ModValue::Number(level));
            }
            env.db.add_mod(Mod::new(
                "ExtraCurse",
                ModType::List,
                ModValue::ListEntry(fields),
            ));
            apply_self_curses(&mut env, &data, &constants);
            env.db
                .sum(ModType::Base, &["ElementalResist"], &EvalConfig::default())
        };
        assert_eq!(eval(None), -30.0);
        assert_eq!(eval(Some(1.0)), -15.0);
        Ok(())
    }

    #[test]
    fn unlevelled_item_curse_on_hit_uses_default_curse_stats_on_enemy() -> Result<(), String> {
        let tree = ranger_tree(&[])?;
        let data = elemental_weakness_data()?;
        let constants = constants()?;
        let parser = crate::mod_parser::ModParser::from_tree(&data, &tree, &constants);
        let item_xml = r#"<PathOfBuilding2><Build level="1" className="Ranger" mainSocketGroup="1"/>
            <Tree activeSpec="1"><Spec classId="2" nodes=""/></Tree>
            <Items activeItemSet="1">
                <Item id="1">Rarity: RARE
Test Ring
Iron Ring
Implicits: 0
Curse Enemies with Elemental Weakness on Hit</Item>
                <ItemSet id="1"><Slot name="Ring 1" itemId="1"/></ItemSet>
            </Items>
            <Skills activeSkillSet="1"><SkillSet id="1"/></Skills>
            <Config activeConfigSet="1"><ConfigSet id="1">
                <Input name="enemyIsBoss" string="None"/>
                <Input name="enemyFireResist" number="50"/>
            </ConfigSet></Config></PathOfBuilding2>"#;
        let doc = BuildDocument::parse(item_xml).map_err(|e| e.to_string())?;
        let out = calculate_build(&doc, &tree, &data, &constants, &parser)
            .map_err(|e| e.to_string())?
            .output;
        let tick = constants.misc.server_tick_rate;
        assert_eq!(out.number("Duration"), Some((20.0 * tick).ceil() / tick));
        // Verify the curse applies -30% Elemental Resistance on the enemy (not level 1's -15%).
        let mut env = crate::calc::tests::test_env(&doc, &tree, &data)?;
        let resolved = crate::calc::skill::with_granted_groups_of(
            &doc,
            &env,
            &crate::calc::Poe2GameData::new(&tree, &data, &constants, &parser),
        )
        .unwrap_or(doc);
        crate::calc::buffs::apply_buffs(&mut env, &resolved, &data, &constants);
        assert_eq!(
            env.enemy_db
                .sum(ModType::Base, &["ElementalResist"], &EvalConfig::default()),
            -30.0
        );
        Ok(())
    }
}
