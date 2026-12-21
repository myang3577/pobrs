use std::fmt::Write;

use pob_core::build_xml::{BuildDocument, GemSpec, SkillCount};
use pob_core::mod_db::ModValue;
use pob_data_gen::game_data::SkillOrigin;

use super::{add_corruption_mods, support_candidates, without_granted_corruption};
use crate::calc::skill::SkillSetup;
use crate::calc::skill::instance_stats;

fn gem(corrupted: bool, corrupt_level: i32) -> GemSpec {
    GemSpec {
        name_spec: "Spark".to_owned(),
        level: Some(1),
        corrupt_level,
        corrupted,
        enabled: true,
        count: SkillCount::ONE,
        enable_global1: true,
        enable_global2: true,
        ..GemSpec::default()
    }
}

#[test]
fn corrupted_gem_adds_corruption_level_and_condition() {
    let mut setup = SkillSetup::default();
    add_corruption_mods(&gem(true, -1), &mut setup);
    assert!(setup.gem_corrupted);
    assert_eq!(setup.mods.len(), 1);
    let entry = &setup.mods[0];
    assert_eq!(entry.name, "GemCorruptionLevel");
    assert_eq!(entry.value, ModValue::Number(-1.0));
    assert_eq!(entry.source.as_deref(), Some("Corruption"));
}

#[test]
fn uncorrupted_gem_adds_nothing() {
    let mut setup = SkillSetup::default();
    add_corruption_mods(&gem(false, 1), &mut setup);
    assert!(!setup.gem_corrupted);
    assert_eq!(setup.mods, [] as [pob_core::mod_db::Mod; 0]);
}

#[test]
fn item_and_tree_gems_skip_the_corruption_mods() -> Result<(), String> {
    let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Ranger\"/>\
        <Skills>\
        <Skill enabled=\"true\" source=\"Item:3:Test Ring\"><Gem nameSpec=\"A\" skillId=\"A\" corrupted=\"true\"/></Skill>\
        <Skill enabled=\"true\" source=\"Tree:123\"><Gem nameSpec=\"B\" skillId=\"B\" corrupted=\"true\"/>\
          <Gem nameSpec=\"E\" skillId=\"E\" corrupted=\"true\" corruptLevel=\"1\"/></Skill>\
        <Skill enabled=\"true\"><Gem nameSpec=\"C\" skillId=\"C\" corrupted=\"true\"/></Skill>\
        <Skill enabled=\"true\" source=\"Default Attack\"><Gem nameSpec=\"D\" skillId=\"D\" corrupted=\"true\" corruptLevel=\"1\"/></Skill>\
        </Skills></PathOfBuilding2>";
    let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    let fixed = without_granted_corruption(&doc).ok_or("expected a copy")?;
    let groups = &fixed.skill_sets[0].groups;
    let corrupted: Vec<bool> = groups.iter().map(|g| g.gems[0].corrupted).collect();
    assert_eq!(corrupted, [false, false, true, false]);
    // The corruption level of a granted gem no longer raises its level (`gem_level`).
    let levels: Vec<i32> = groups.iter().map(|g| g.gems[0].corrupt_level).collect();
    assert_eq!(levels, [0, 0, 0, 0]);
    // A gem that the user sockets after the granted gem stays corrupted (`CalcSetup.lua:2005`).
    let socketed = &groups[1].gems[1];
    assert_eq!((socketed.corrupted, socketed.corrupt_level), (true, 1));
    Ok(())
}

#[test]
fn alt_quality_stats_join_the_quality_stats_of_the_skill() -> Result<(), String> {
    let data: pob_data_gen::game_data::GameDataBundle =
        serde_json::from_value(pob_fixtures::complete_game_data(serde_json::json!({
            "game": "poe2", "upstream_commit": "t",
            "skills": [{"id": "ClusterGrenade", "name": "Cluster Grenade", "is_support": false,
                "levels": [], "skill_types": [], "require_skill_types": [],
                "add_skill_types": [], "exclude_skill_types": [],
                "quality_stats": [{"stat": "base_stat", "per_quality": 0.5,
                                   "stat_set_indexes": []}],
                "alt_quality_stats": [{"stat": "skill_detonation_time_+%", "per_quality": -2,
                                       "stat_set_indexes": []}],
                "stat_sets": [{"base_flags": [], "stat_map": {}, "label": null,
                    "base_effectiveness": null, "incremental_effectiveness": null,
                    "stat_keys": [], "constant_stats": [], "levels": []}]}],
        })))
        .map_err(|e| e.to_string())?;
    let skill = &data.skills[0];
    let stats = |include_alt_quality: bool| {
        instance_stats(
            skill,
            &skill.stat_sets[0],
            1,
            20,
            include_alt_quality,
            1.0,
            None,
        )
    };
    let plain = stats(false);
    assert_eq!(plain.get("skill_detonation_time_+%"), None);
    assert_eq!(plain.get("base_stat"), Some(&10.0));
    let gemling = stats(true);
    assert_eq!(gemling.get("skill_detonation_time_+%"), Some(&-40.0));
    assert_eq!(gemling.get("base_stat"), Some(&10.0));
    Ok(())
}

/// Test data: active skills, a minion with an attack, and supports. Each entry is
/// `(id, is_support, skill types, require, add, exclude)`.
fn compatibility_data() -> Result<pob_data_gen::game_data::GameDataBundle, String> {
    type Row = (
        &'static str,
        bool,
        &'static [&'static str],
        &'static [&'static str],
        &'static [&'static str],
        &'static [&'static str],
    );
    let rows: [Row; 11] = [
        ("Strike", false, &["Attack", "Melee"], &[], &[], &[]),
        ("Spark", false, &["Spell"], &[], &[], &[]),
        (
            "SkeletonArmy",
            false,
            &["Minion", "CreatesMinion"],
            &[],
            &[],
            &[],
        ),
        ("SkeletonHit", false, &["Attack", "Melee"], &[], &[], &[]),
        ("BruteSupport", true, &[], &["Attack"], &[], &["Minion"]),
        ("ArcSupport", true, &[], &["Spell"], &[], &["UsedByTotem"]),
        (
            "BallistaSupport",
            true,
            &[],
            &["Spell"],
            &["UsedByTotem", "Projectile"],
            &[],
        ),
        ("TotemPowerSupport", true, &[], &["UsedByTotem"], &[], &[]),
        (
            "ProjectilePowerSupport",
            true,
            &[],
            &["Projectile"],
            &[],
            &[],
        ),
        ("BoneSupport", true, &[], &["Melee"], &[], &[]),
        ("ClumsySupport", true, &[], &["Melee"], &[], &["Attack"]),
    ];
    let mut skills = Vec::new();
    let mut gems = Vec::new();
    for (id, is_support, types, require, add, exclude) in rows {
        let mut skill = serde_json::json!({
            "quality_stats": [], "alt_quality_stats": [],
            "levels": [], "skill_types": types, "require_skill_types": require,
            "add_skill_types": add, "exclude_skill_types": exclude,
            "stat_sets": [{"base_flags": [], "stat_map": {}, "label": null, "base_effectiveness": null,
                           "incremental_effectiveness": null, "stat_keys": [],
                           "constant_stats": [], "levels": []}],
        });
        skill["id"] = id.into();
        skill["name"] = id.into();
        skill["is_support"] = is_support.into();
        if id == "SkeletonArmy" {
            skill["minion_list"] = serde_json::json!(["Skeleton"]);
            skill["minion_skill_types"] = serde_json::json!(["Attack", "Melee"]);
        }
        if id == "ClumsySupport" {
            skill["ignore_minion_types"] = serde_json::json!(true);
        }
        if id != "SkeletonHit" {
            gems.push(serde_json::json!({
                "additional_granted_effect_ids": [],
                "id": format!("Metadata/{id}"), "name": id, "granted_effect_id": id,
                "secondary_granted_effect_id": null, "tags": [], "req_str": 0, "req_dex": 0,
                "req_int": 0, "natural_max_level": 20, "is_support": is_support,
            }));
        }
        skills.push(skill);
    }
    serde_json::from_value(pob_fixtures::complete_game_data(serde_json::json!({
        "game": "poe2", "upstream_commit": "t", "bases": [], "gems": gems, "skills": skills,
        "minions": {"Skeleton": {"fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "damage_spread": 0, "base_damage_ignores_attack_speed": false, "hostile": false, "name": "Skeleton", "life": 1.0, "damage": 1.0,
                                 "attack_time": 1.0, "skill_list": ["SkeletonHit"]}},
    })))
    .map_err(|e| e.to_string())
}

/// Compatible supports of the first group of a build whose only group holds `gems`. A gem
/// name that starts with `!` is disabled.
fn compatible_with(gems: &[&str], group_index: usize) -> Result<Vec<String>, String> {
    let mut sockets = String::new();
    for gem in gems {
        let name = gem.trim_start_matches('!');
        let enabled = name.len() == gem.len();
        write!(
            sockets,
            "<Gem nameSpec=\"{name}\" skillId=\"{name}\" enabled=\"{enabled}\"/>"
        )
        .map_err(|e| e.to_string())?;
    }
    let xml = format!(
        "<PathOfBuilding2><Build level=\"1\" className=\"Ranger\"/><Skills>\
         <Skill enabled=\"true\">{sockets}</Skill></Skills></PathOfBuilding2>"
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    Ok(super::compatible_support_skill_ids(
        &doc,
        group_index,
        &compatibility_data()?,
    ))
}

#[test]
fn attack_and_spell_skills_take_matching_supports() -> Result<(), String> {
    assert_eq!(
        compatible_with(&["Strike"], 0)?,
        ["BoneSupport", "BruteSupport"]
    );
    assert_eq!(
        compatible_with(&["Spark"], 0)?,
        ["ArcSupport", "BallistaSupport"]
    );
    Ok(())
}

#[test]
fn linked_supports_add_skill_types_before_the_check() -> Result<(), String> {
    assert_eq!(
        compatible_with(&["Spark", "BallistaSupport"], 0)?,
        ["ProjectilePowerSupport", "TotemPowerSupport"]
    );
    assert_eq!(
        compatible_with(&["Spark", "!BallistaSupport"], 0)?,
        ["ArcSupport", "BallistaSupport"]
    );
    Ok(())
}

#[test]
fn a_type_that_a_support_adds_can_exclude_another_support() -> Result<(), String> {
    // Arc supports Spark until Ballista makes it a totem skill.
    let data = compatibility_data()?;
    let mut gems = ["Spark", "ArcSupport", "BallistaSupport"].map(|name| GemSpec {
        name_spec: name.to_owned(),
        skill_id: Some(name.to_owned()),
        ..gem(false, 0)
    });
    let linked = |gems: &[GemSpec]| -> Vec<String> {
        let mut types = ["Spell".to_owned()].into();
        let spark = &data.skills[1];
        super::link_supports(gems, &data, spark, &mut types)
            .into_iter()
            .map(|(support, _)| support.id.clone())
            .collect()
    };
    assert_eq!(linked(&gems), ["BallistaSupport"]);
    gems[2].enabled = false;
    assert_eq!(linked(&gems), ["ArcSupport"]);
    Ok(())
}

#[test]
fn one_support_of_a_family_applies_to_a_group() -> Result<(), String> {
    let mut data = compatibility_data()?;
    for skill in &mut data.skills {
        skill.gem_families = match skill.id.as_str() {
            "ArcSupport" => vec!["Arc".to_owned()],
            "BoneSupport" => vec!["Bone".to_owned()],
            "BruteSupport" => vec!["Arc".to_owned(), "Bone".to_owned()],
            _ => Vec::new(),
        };
    }
    let linked = |supports: &[(&str, u32)]| -> Vec<(String, Option<u32>)> {
        let gems: Vec<GemSpec> = supports
            .iter()
            .map(|(name, level)| GemSpec {
                skill_id: Some((*name).to_owned()),
                level: Some(*level),
                ..gem(false, 0)
            })
            .collect();
        support_candidates(&gems, &data)
            .into_iter()
            .map(|(support, gem)| (support.id.clone(), gem.level))
            .collect()
    };
    let expected = |supports: &[(&str, u32)]| -> Vec<(String, Option<u32>)> {
        let entry = |(id, level): &(&str, u32)| ((*id).to_owned(), Some(*level));
        supports.iter().map(entry).collect()
    };
    // The later support of a family replaces the earlier one, whatever its level is.
    let later = [
        ("BallistaSupport", 1),
        ("ArcSupport", 9),
        ("BruteSupport", 1),
    ];
    assert_eq!(
        linked(&later),
        expected(&[("BallistaSupport", 1), ("BruteSupport", 1)])
    );
    // A support that replaces two supports applies twice.
    let both = [("ArcSupport", 1), ("BoneSupport", 1), ("BruteSupport", 1)];
    assert_eq!(
        linked(&both),
        expected(&[("BruteSupport", 1), ("BruteSupport", 1)])
    );
    // Of equal supports, the one with the highest level applies.
    let equal = [("ArcSupport", 1), ("ArcSupport", 3), ("ArcSupport", 2)];
    assert_eq!(linked(&equal), expected(&[("ArcSupport", 3)]));
    Ok(())
}

#[test]
fn minion_skills_match_requirements_and_summon_exclusions() -> Result<(), String> {
    // The skeleton attack meets the melee requirement, which Clumsy does not match with minion
    // skill types. The summoning skill has the `Minion` type, which Brute excludes.
    assert_eq!(compatible_with(&["SkeletonArmy"], 0)?, ["BoneSupport"]);
    Ok(())
}

#[test]
fn socketed_supports_and_missing_groups_are_excluded() -> Result<(), String> {
    assert_eq!(
        compatible_with(&["Strike", "BoneSupport"], 0)?,
        ["BruteSupport"]
    );
    let none: [&str; 0] = [];
    assert_eq!(compatible_with(&["BoneSupport"], 0)?, none);
    assert_eq!(compatible_with(&["Strike"], 1)?, none);
    Ok(())
}

#[test]
fn adopted_item_group_offers_the_supports_that_it_does_not_have() -> Result<(), String> {
    let mut data = compatibility_data()?;
    let spark = data.skills.iter_mut().find(|skill| skill.id == "Spark");
    spark.ok_or("no Spark")?.origin = SkillOrigin::Item;
    let xml = r#"<PathOfBuilding2><Build level="1" className="Ranger" mainSocketGroup="3"/>
        <Skills>
        <Skill enabled="true" source="Item:1:Staff" slot="Weapon 1">
            <Gem nameSpec="Spark" skillId="Spark" level="1" enabled="true"/>
        </Skill>
        <Skill enabled="true">
            <Gem nameSpec="Strike" skillId="Strike" level="1" enabled="true"/>
        </Skill>
        <Skill enabled="true">
            <Gem nameSpec="Spark" skillId="Spark" level="1" enabled="true"/>
            <Gem nameSpec="BallistaSupport" skillId="BallistaSupport" enabled="true"/>
            <Gem nameSpec="ProjectilePowerSupport" skillId="ProjectilePowerSupport" enabled="false"/>
        </Skill>
        </Skills><Items activeItemSet="1"><Item id="1">Rarity: NORMAL
Staff
Grants Skill: Level 1 Spark</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet></Items>
        </PathOfBuilding2>"#;
    let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    // The plain Spark group adopts the group of the staff, as the build in the app has it.
    let doc = super::super::groups::with_item_groups(&doc, &data, |_| true).ok_or("no adoption")?;
    assert_eq!(doc.skill_sets[0].groups.len(), 2);
    assert_eq!(
        super::compatible_support_skill_ids(&doc, 1, &data),
        ["ProjectilePowerSupport", "TotemPowerSupport"]
    );
    assert_eq!(
        super::compatible_support_skill_ids(&doc, 0, &data),
        ["BoneSupport", "BruteSupport"]
    );
    Ok(())
}

/// Game data with the Blasphemy gem, which grants the Blasphemy support with levels 1 to `levels`.
fn blasphemy_data(levels: u32) -> Result<pob_data_gen::game_data::GameDataBundle, String> {
    let level_rows: Vec<_> = (1..=levels)
        .map(|level| serde_json::json!({"level": level, "level_requirement": 1, "cost": {}, "reservation": {}, "stat_interpolation": []}))
        .collect();
    let skill = |id: &str, is_support: bool, levels: &[serde_json::Value]| {
        serde_json::json!({
            "quality_stats": [], "alt_quality_stats": [], "id": id, "name": id,
            "is_support": is_support, "levels": levels, "skill_types": [],
            "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
            "stat_sets": [{"base_flags": [], "stat_map": {}, "label": null, "stat_keys": [],
                           "constant_stats": [], "levels": []}],
        })
    };
    serde_json::from_value(pob_fixtures::complete_game_data(serde_json::json!({
        "game": "poe2", "upstream_commit": "t", "bases": [],
        "gems": [{
            "additional_granted_effect_ids": ["SupportBlasphemyPlayer"],
            "id": "Metadata/Blasphemy", "name": "Blasphemy", "granted_effect_id": "BlasphemyPlayer",
            "secondary_granted_effect_id": null, "tags": ["aura", "meta"], "req_str": 0,
            "req_dex": 0, "req_int": 100, "natural_max_level": 20, "is_support": false,
        }],
        "skills": [
            skill("BlasphemyPlayer", false, &level_rows),
            skill("SupportBlasphemyPlayer", true, &level_rows),
        ],
    })))
    .map_err(|e| e.to_string())
}

#[test]
fn gem_level_modifiers_of_the_granting_gem_change_its_support() -> Result<(), String> {
    use pob_core::mod_db::{ModDB, ModStore};

    let data = blasphemy_data(40)?;
    let support = data
        .skill_by_id("SupportBlasphemyPlayer")
        .ok_or("no support")?;
    let blasphemy = GemSpec {
        name_spec: "Blasphemy".to_owned(),
        skill_id: Some("BlasphemyPlayer".to_owned()),
        level: Some(19),
        ..gem(false, 0)
    };
    let parser = crate::mod_parser::ModParser::shipped_for_test()?;
    let level = |lines: &[&str]| {
        let mut db = ModDB::new();
        for line in lines {
            db.add_list(&parser.parse_mod(line).mods);
        }
        super::support_level(support, &blasphemy, &data, &db as &dyn ModStore)
    };
    assert_eq!(level(&[]), 19);
    // Upstream gives the Blasphemy support level 22, so its curse effect goes from 41% less to 40%
    // less (`CalcSetup.lua:647`).
    assert_eq!(level(&["+3 to Level of all Blasphemy Skills"]), 22);
    assert_eq!(level(&["+1 to Level of all Skills"]), 20);
    // A modifier for other gems does not apply.
    assert_eq!(level(&["+3 to Level of all Malice Skills"]), 19);
    assert_eq!(level(&["+2 to Level of all Spell Skills"]), 19);
    // The support keeps its highest level.
    let data = blasphemy_data(20)?;
    let support = data
        .skill_by_id("SupportBlasphemyPlayer")
        .ok_or("no support")?;
    let mut db = ModDB::new();
    db.add_list(&parser.parse_mod("+3 to Level of all Blasphemy Skills").mods);
    assert_eq!(super::support_level(support, &blasphemy, &data, &db), 20);
    Ok(())
}
