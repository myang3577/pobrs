//! The skills that a gem grants besides its own: they are active skills of the socket group and
//! count in Full DPS.

use super::{gem, spell};
use crate::calculate_build;
use crate::common::builders::{num, tree_and_constants, weapon_base};
use crate::common::{eval_build_with_gems, map_entry, skill_def};
use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe2::calc::{
    CalcOutput, Poe2GameData, gem_states, group_active_skill_entries, with_granted_groups,
};
use serde_json::{Value, json};

/// A spell whose damage is 10 at level 1 and 30 at level 2.
fn leveled_spell(id: &str, types: &[&str]) -> Value {
    let mut skill = spell(id, types, &[]);
    let level = |level: u32| {
        json!({ "level": level, "level_requirement": 0, "stat_interpolation": [], "cost": {},
                "reservation": {} })
    };
    skill["levels"] = json!([level(1), level(2)]);
    let set = &mut skill["stat_sets"][0];
    set["constant_stats"] = json!([]);
    set["stat_keys"] = json!(["min_fire", "max_fire"]);
    set["levels"] = json!([
        { "level": 1, "actor_level": 1.0, "stat_interpolation": [1, 1], "values": [10.0, 10.0] },
        { "level": 2, "actor_level": 1.0, "stat_interpolation": [1, 1], "values": [30.0, 30.0] }
    ]);
    skill
}

/// Calculates a group with `gems`, which are pairs of an id and other attributes.
fn eval_group(
    skills: &[Value],
    gem_defs: &[Value],
    gems: &[(&str, &str)],
    main_active_skill: u32,
) -> Result<CalcOutput, String> {
    // Only a gem of the game data has a game ID. Upstream reads no skill of an unknown one.
    let gems: Vec<String> = gems
        .iter()
        .map(|(id, attributes)| {
            let gem_id = format!("G/{id}");
            let gem_id = if gem_defs.iter().any(|def| def["id"] == gem_id) {
                format!(r#"gemId="{gem_id}""#)
            } else {
                String::new()
            };
            format!(r#"<Gem nameSpec="{id}" skillId="{id}" {gem_id} enabled="true" {attributes}/>"#)
        })
        .collect();
    let gems = gems.concat();
    eval_build_with_gems(
        &json!(skills),
        &json!(gem_defs),
        &json!([]),
        "",
        &format!(
            r#"<Skill mainActiveSkill="{main_active_skill}" enabled="true" includeInFullDPS="true">{gems}</Skill>"#
        ),
        "",
    )
}

/// Hit DPS of the skills in Full DPS, as a factor of the DPS of the main skill.
fn hit_dps_factors(out: &CalcOutput) -> Result<Vec<f64>, String> {
    let main = num(out, "TotalDPS")?;
    let rows = &out.full_dps_skills;
    Ok(rows
        .iter()
        .map(|row| (row.hit_dps / main * 1e9).round() / 1e9)
        .collect())
}

const LEVEL_1: &str = r#"level="1""#;

#[test]
fn second_skill_of_a_gem_counts_in_full_dps_and_can_be_the_main_skill() -> Result<(), String> {
    let skills = [spell("First", &[], &[]), leveled_spell("Second", &[])];
    let defs = [gem(&["First", "Second"], false)];
    let first = eval_group(&skills, &defs, &[("First", r#"level="2""#)], 1)?;
    let second = eval_group(&skills, &defs, &[("First", r#"level="2""#)], 2)?;
    // The second skill has the level of the gem.
    assert_eq!(hit_dps_factors(&first)?, [1.0, 3.0]);
    let ratio = num(&second, "TotalDPS")? / num(&first, "TotalDPS")?;
    assert!((ratio - 3.0).abs() < 1e-9, "{ratio}");
    Ok(())
}

#[test]
fn global_effect_of_the_second_skill_needs_the_second_toggle() -> Result<(), String> {
    let mut buffed = leveled_spell("Second", &[]);
    let mut entry = map_entry("Damage", "INC", None, 0);
    entry["mods"][0]["tags"] = json!([{ "type": "GlobalEffect", "effectType": "Buff" }]);
    buffed["stat_sets"][0]["stat_map"] = json!({ "buff": entry });
    let skills = [spell("First", &[], &[]), buffed];
    let defs = [gem(&["First", "Second"], false)];
    let on = r#"level="1" enableGlobal2="true""#;
    let off = r#"level="1" enableGlobal2="false""#;
    let enabled = eval_group(&skills, &defs, &[("First", on)], 1)?;
    let disabled = eval_group(&skills, &defs, &[("First", off)], 1)?;
    assert_eq!(hit_dps_factors(&disabled)?, [1.0]);
    assert_eq!(hit_dps_factors(&enabled)?, [1.0, 1.0]);
    Ok(())
}

fn support(id: &str, required_type: &str) -> Value {
    let mut support = skill_def(id, None, &[], &[], &json!([]));
    support["is_support"] = json!(true);
    support["require_skill_types"] = json!([required_type]);
    support
}

#[test]
fn skill_of_a_support_inherits_the_level_of_the_supported_skill() -> Result<(), String> {
    let granted = leveled_spell("Granted", &["SkillGrantedBySupport"]);
    let defs = [gem(&["Support", "Granted"], true)];
    let group = [("First", r#"level="2""#), ("Support", LEVEL_1)];
    let factors = |required_type: &str| -> Result<Vec<f64>, String> {
        let skills = [
            leveled_spell("First", &[]),
            support("Support", required_type),
            granted.clone(),
        ];
        hit_dps_factors(&eval_group(&skills, &defs, &group, 1)?)
    };
    assert_eq!(factors("Spell")?, [1.0, 1.0]);
    // A support that supports no skill still grants its skill, at the level of its gem.
    assert_eq!(factors("Attack")?, [1.0, 0.333_333_333]);
    Ok(())
}

#[test]
fn skill_of_a_support_inherits_a_level_above_the_limit_of_the_supported_skill() -> Result<(), String>
{
    let mut first = leveled_spell("First", &[]);
    first["levels"] = json!([first["levels"][0]]);
    let skills = [
        first,
        support("Support", "Spell"),
        leveled_spell("Granted", &["SkillGrantedBySupport"]),
    ];
    let defs = [gem(&["Support", "Granted"], true)];
    let group = [("First", r#"level="2""#), ("Support", LEVEL_1)];
    let out = eval_group(&skills, &defs, &group, 1)?;
    // The supported skill has only level 1, where it deals 10 damage.
    assert_eq!(hit_dps_factors(&out)?, [1.0, 3.0]);
    Ok(())
}

#[test]
fn support_that_grants_a_skill_grants_it_once_for_a_group() -> Result<(), String> {
    let skills = [
        spell("First", &[], &[]),
        spell("Other", &[], &[]),
        support("Support", "Spell"),
        spell("Granted", &["SkillGrantedBySupport"], &[]),
    ];
    let defs = [gem(&["Support", "Granted"], true)];
    let group = [("First", LEVEL_1), ("Other", LEVEL_1), ("Support", LEVEL_1)];
    let out = eval_group(&skills, &defs, &group, 1)?;
    assert_eq!(hit_dps_factors(&out)?, [1.0, 1.0, 1.0]);
    Ok(())
}

#[test]
fn hidden_effect_of_a_gem_is_not_an_active_skill() -> Result<(), String> {
    let mut hidden = spell("Hidden", &[], &[]);
    hidden["side_bar"] = json!("hide");
    let skills = [
        leveled_spell("First", &[]),
        support("Support", "Spell"),
        hidden,
        spell("Granted", &["SkillGrantedBySupport"], &[]),
    ];
    let defs = [gem(&["Support", "Hidden", "Granted"], true)];
    let group = [("First", r#"level="2""#), ("Support", LEVEL_1)];
    let first = eval_group(&skills, &defs, &group, 1)?;
    assert_eq!(hit_dps_factors(&first)?, [1.0, 0.333_333_333]);
    // The third effect of the gem is the second active skill of the group.
    let second = eval_group(&skills, &defs, &group, 2)?;
    let ratio = num(&second, "TotalDPS")? / num(&first, "TotalDPS")?;
    assert!((ratio - 1.0 / 3.0).abs() < 1e-9, "{ratio}");
    Ok(())
}

#[test]
fn support_of_one_skill_of_a_gem_raises_the_level_of_every_skill_of_the_gem() -> Result<(), String>
{
    // Upstream: Fire Mastery supports Meteor, not Apocalypse, and still raises the level of
    // Apocalypse, a skill of the same gem, from 28 to 29.
    let property = json!({ "keyword": "grants_active_skill", "key": "level" });
    let level =
        crate::common::builders::mod_json("SupportedGemProperty", "LIST", &property, &json!([]));
    let mut mastery = crate::common::skill_with_stat_map(
        "Mastery",
        None,
        &[],
        &[],
        &json!([{ "key": "level", "value": 1.0 }]),
        &json!({ "level": { "mods": [level], "groups": [], "div": null, "mult": null,
                            "value": null, "base": null, "skill_flag": null } }),
    );
    mastery["is_support"] = json!(true);
    mastery["require_skill_types"] = json!(["Fire"]);
    let skills = [
        leveled_spell("First", &[]),
        leveled_spell("Meteor", &["Fire"]),
        mastery,
    ];
    let defs = [gem(&["First", "Meteor"], false)];
    let group = [("First", LEVEL_1), ("Mastery", LEVEL_1)];
    let first = eval_group(&skills, &defs, &group, 1)?;
    assert_eq!(num(&first, "GemLevel")?, 2.0);
    let meteor = eval_group(&skills, &defs, &group, 2)?;
    assert_eq!(num(&meteor, "GemLevel")?, 2.0);
    Ok(())
}

fn leveled_skill_25(id: &str, name: &str, types: &[&str], flags: &[&str]) -> Value {
    let levels: Vec<Value> = (1..=25)
        .map(|level| {
            json!({
                "level": level, "level_requirement": 1, "stat_interpolation": [],
                "cost": {}, "reservation": {}
            })
        })
        .collect();
    let stat_levels: Vec<Value> = (1..=25)
        .map(|level| {
            let dmg = f64::from(level) * 10.0;
            json!({
                "level": level, "actor_level": 1.0, "stat_interpolation": [1, 1],
                "values": [dmg, dmg]
            })
        })
        .collect();
    let mut skill = skill_def(id, Some(1.0), types, flags, &json!([]));
    skill["name"] = json!(name);
    skill["levels"] = json!(levels);
    skill["stat_sets"][0]["stat_keys"] = json!(["min_fire", "max_fire"]);
    skill["stat_sets"][0]["levels"] = json!(stat_levels);
    skill
}

#[test]
fn support_granted_skill_excludes_corruption_level_of_supported_gem() -> Result<(), String> {
    let (tree, constants) = tree_and_constants(&[])?;
    let despair = leveled_skill_25(
        "DespairPlayer",
        "Despair",
        &["Spell", "AppliesCurse", "Chaos"],
        &["spell", "curse"],
    );
    let mut impending = skill_def("ImpendingDoomSupport", None, &[], &[], &json!([]));
    impending["is_support"] = json!(true);
    impending["name"] = json!("Impending Doom");
    impending["require_skill_types"] = json!(["AppliesCurse"]);
    let doom_blast = leveled_skill_25(
        "DoomBlastPlayer",
        "Doom Blast",
        &["Spell", "Damage", "Area"],
        &["spell", "hit", "area"],
    );
    let gems = json!([
        {
            "id": "G/Despair", "name": "Despair", "granted_effect_id": "DespairPlayer",
            "secondary_granted_effect_id": null, "additional_granted_effect_ids": [],
            "tags": ["spell", "curse"], "gem_family": null, "req_str": 0, "req_dex": 0, "req_int": 0,
            "natural_max_level": 20, "is_support": false
        },
        {
            "id": "G/ImpendingDoom", "name": "Impending Doom",
            "granted_effect_id": "ImpendingDoomSupport",
            "secondary_granted_effect_id": null,
            "additional_granted_effect_ids": ["DoomBlastPlayer"],
            "tags": ["support"], "gem_family": null, "req_str": 0, "req_dex": 0, "req_int": 0,
            "natural_max_level": 1, "is_support": true
        }
    ]);
    let skills = json!([despair, impending, doom_blast]);
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "t", "gems": gems, "bases": [], "skills": skills
    })))
    .map_err(|e| e.to_string())?;
    let parser = pob_poe2::mod_parser::ModParser::from_tree(&data, &tree, &constants);
    let game = Poe2GameData::new(&tree, &data, &constants, &parser);
    let run = |corrupt_level: i32, custom_mods: &str| -> Result<(u32, u32, f64), String> {
        let corrupted = if corrupt_level != 0 { "true" } else { "false" };
        let xml = format!(
            r#"<PathOfBuilding2><Build level="1" className="Sorceress" mainSocketGroup="1"/>
            <Tree activeSpec="1"><Spec classId="7" nodes=""/></Tree>
            <Skills activeSkillSet="1"><SkillSet id="1">
              <Skill mainActiveSkill="2" enabled="true">
                <Gem nameSpec="Despair" gemId="G/Despair" skillId="DespairPlayer" level="20" corrupted="{corrupted}" corruptLevel="{corrupt_level}" enabled="true"/>
                <Gem nameSpec="Impending Doom" gemId="G/ImpendingDoom" skillId="ImpendingDoomSupport" level="1" enabled="true"/>
              </Skill>
            </SkillSet></Skills>
            <Config activeConfigSet="1"><ConfigSet id="1">
              <Input name="customMods" string="{custom_mods}"/>
            </ConfigSet></Config></PathOfBuilding2>"#
        );
        let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
        let states = gem_states(&doc, game, 0).map_err(|e| e.to_string())?;
        let out = calculate_build(&doc, &tree, &data, &constants)
            .map_err(|e| e.to_string())?
            .output;
        Ok((
            states.gems[0].level,
            states.gems[1].level,
            num(&out, "FireMinBase")?,
        ))
    };

    let (despair_0, blast_0, dmg_0) = run(0, "")?;
    let (despair_plus, blast_plus, dmg_plus) = run(1, "")?;
    let (despair_minus, blast_minus, dmg_minus) = run(-1, "")?;
    assert_eq!((despair_0, blast_0), (20, 20));
    assert_eq!((despair_plus, blast_plus), (21, 20));
    assert_eq!((despair_minus, blast_minus), (19, 20));
    assert_eq!(dmg_plus, dmg_0);
    assert_eq!(dmg_minus, dmg_0);

    let (despair_mod, blast_mod, _) = run(1, "+2 to Level of all Spell Skills")?;
    assert_eq!((despair_mod, blast_mod), (23, 22));
    Ok(())
}

#[test]
fn skill_without_stat_sets_is_excluded_from_active_skills() -> Result<(), String> {
    let (tree, constants) = tree_and_constants(&[])?;
    let mut command = skill_def(
        "CommandSquireShieldWallPlayer",
        Some(1.0),
        &[
            "CommandsMinions",
            "UsableWhileMoving",
            "UsableWhileShapeshifted",
        ],
        &[],
        &json!([]),
    );
    command["stat_sets"] = json!([]);
    let fireball = leveled_spell("Fireball", &["Spell", "Damage"]);
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2",
        "upstream_commit": "t",
        "bases": [],
        "gems": [],
        "skills": [command, fireball],
    })))
    .map_err(|e| e.to_string())?;
    let xml = r#"<PathOfBuilding2><Build level="1" className="Sorceress" mainSocketGroup="1"/>
        <Tree activeSpec="1"><Spec classId="7" nodes=""/></Tree>
        <Skills activeSkillSet="1"><SkillSet id="1">
          <Skill mainActiveSkill="1" enabled="true">
            <Gem nameSpec="Command: Shield Wall" skillId="CommandSquireShieldWallPlayer" level="1" enabled="true"/>
            <Gem nameSpec="Fireball" skillId="Fireball" level="1" enabled="true"/>
          </Skill>
        </SkillSet></Skills></PathOfBuilding2>"#;
    let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    let group = &doc.skill_sets[0].groups[0];
    let entries: Vec<(usize, &str)> = group_active_skill_entries(&data, group)
        .into_iter()
        .map(|(gem_index, skill)| (gem_index, skill.id.as_str()))
        .collect();
    assert_eq!(entries, vec![(1, "Fireball")]);

    let out = calculate_build(&doc, &tree, &data, &constants)
        .map_err(|e| e.to_string())?
        .output;
    assert_eq!(num(&out, "FireMinBase")?, 10.0);
    assert!(num(&out, "TotalDPS")? > 0.0);
    Ok(())
}

fn default_attack_skill_ids(
    game: &Poe2GameData<'_>,
    weapon1: Option<&str>,
    weapon2: Option<&str>,
) -> Result<Vec<String>, String> {
    let item = |id: u32, base: Option<&str>| {
        base.map_or_else(String::new, |base| {
            format!("<Item id=\"{id}\">\nRarity: NORMAL\n{base}\n</Item>")
        })
    };
    let slot = |id: u32, name: &str, base: Option<&str>| {
        base.map_or_else(String::new, |_| {
            format!("<Slot name=\"{name}\" itemId=\"{id}\"/>")
        })
    };
    let items = format!("{}{}", item(1, weapon1), item(2, weapon2));
    let slots = format!(
        "{}{}",
        slot(1, "Weapon 1", weapon1),
        slot(2, "Weapon 2", weapon2)
    );
    let xml = format!(
        "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>\
         <Items activeItemSet=\"1\">{items}<ItemSet id=\"1\">{slots}</ItemSet></Items>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"/></Skills></PathOfBuilding2>"
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    let synced = with_granted_groups(&doc, game)
        .map_err(|e| e.to_string())?
        .unwrap_or(doc);
    Ok(synced.skill_sets[0]
        .groups
        .iter()
        .filter(|g| g.source.as_deref() == Some("Default Attack"))
        .flat_map(|g| g.gems.iter().filter_map(|gem| gem.skill_id.clone()))
        .collect())
}

#[test]
fn equipped_weapons_grant_default_attacks_from_game_data() -> Result<(), String> {
    let (tree, constants) = tree_and_constants(&[])?;
    let attack = |id: &str| skill_def(id, Some(1.0), &["Attack"], &["attack"], &json!([]));
    let buckler_base = json!({
        "name": "Leather Buckler", "item_type": "Buckler", "sub_type": "Evasion",
        "tags": ["shield", "buckler"], "implicit_mod_types": [],
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
        "granted_skills_have_no_reservation": false,
        "armour": {"armour_min": 0, "armour_max": 0, "evasion_min": 10, "evasion_max": 10,
            "energy_shield_min": 0, "energy_shield_max": 0, "ward_min": 0, "ward_max": 0,
            "block_chance": 20, "movement_penalty": 0}
    });
    let bases = json!([
        weapon_base("Glass Shank", "Dagger", 10.0, 5.0, 1.5, None),
        weapon_base("Longsword", "Two Hand Sword", 20.0, 5.0, 1.2, None),
        weapon_base("Short Bow", "Bow", 15.0, 5.0, 1.3, None),
        weapon_base("Broadsword", "One Hand Sword", 12.0, 5.0, 1.4, None),
        buckler_base,
    ]);
    let skills = json!([
        attack("MeleeDaggerPlayer"),
        attack("Melee2HSwordPlayer"),
        attack("MeleeBowPlayer"),
        attack("MeleeSwordShieldPlayer"),
        attack("Melee1HSwordPlayer"),
        attack("ParryPlayer"),
    ]);
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2",
        "upstream_commit": "t",
        "bases": bases,
        "gems": [],
        "skills": skills,
    })))
    .map_err(|e| e.to_string())?;
    let parser = pob_poe2::mod_parser::ModParser::from_tree(&data, &tree, &constants);
    let game = Poe2GameData::new(&tree, &data, &constants, &parser);

    assert_eq!(
        default_attack_skill_ids(&game, Some("Glass Shank"), None)?,
        ["MeleeDaggerPlayer"]
    );
    assert_eq!(
        default_attack_skill_ids(&game, Some("Longsword"), None)?,
        ["Melee2HSwordPlayer"]
    );
    assert_eq!(
        default_attack_skill_ids(&game, Some("Short Bow"), None)?,
        ["MeleeBowPlayer"]
    );
    assert_eq!(
        default_attack_skill_ids(&game, Some("Broadsword"), Some("Leather Buckler"))?,
        ["MeleeSwordShieldPlayer"]
    );
    assert_eq!(
        default_attack_skill_ids(&game, Some("Broadsword"), None)?,
        ["Melee1HSwordPlayer"]
    );
    // Main-hand `"Any"` is never used as a fallback for an unarmed off-hand buckler.
    assert_eq!(
        default_attack_skill_ids(&game, None, Some("Leather Buckler"))?,
        [] as [&str; 0]
    );
    Ok(())
}

#[test]
fn item_granted_skill_without_gem_gains_matching_skill_levels() -> Result<(), String> {
    use crate::common::real_data::shipped;

    let shipped = shipped()?;
    let game = Poe2GameData::new(
        &shipped.tree,
        &shipped.data,
        &shipped.constants,
        &shipped.parser,
    );
    let xml = "<PathOfBuilding2><Build level=\"90\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"\"/></Tree>\
         <Items activeItemSet=\"1\">\
           <Item id=\"1\">Rarity: RARE\nNew Item\nRazor Quarterstaff\n\
             Grants Skill: Level 19 Elemental Discharge\n\
             +3 to Level of all Spell Skills\n\
             +1 to Level of all Cold Skills</Item>\
           <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/></ItemSet>\
         </Items>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\"/></Skills></PathOfBuilding2>";
    let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    let synced = with_granted_groups(&doc, &game)
        .map_err(|e| e.to_string())?
        .unwrap_or(doc);
    let idx = synced.skill_sets[0]
        .groups
        .iter()
        .position(|g| {
            g.gems.iter().any(|gem| {
                gem.skill_id.as_deref() == Some("TriggeredElementalDischargeOnConsumeIgnitePlayer")
            })
        })
        .ok_or("missing Elemental Discharge granted group")?;
    let states = gem_states(&synced, game, idx).map_err(|e| e.to_string())?;
    assert_eq!(states.gems[0].level, 22);
    Ok(())
}
