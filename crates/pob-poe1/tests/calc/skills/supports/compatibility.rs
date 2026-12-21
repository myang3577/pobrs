//! Support gems that can be added to a socket group (`compatible_support_skill_ids`).

use std::fmt::Write;

use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::compatible_support_skill_ids;
use serde_json::{Value, json};

use crate::TestResult;

/// Granted effect with skill type lists: `[types, require, add, exclude]`.
fn effect(id: &str, is_support: bool, lists: [&[&str]; 4]) -> Value {
    let [types, require, add, exclude] = lists;
    json!({"quality_stats": [], "alt_quality_stats": [], "id": id, "name": id, "is_support": is_support, "cast_time": null,
           "base_effectiveness": null, "incremental_effectiveness": null,
           "damage_effectiveness": null, "skill_types": types, "require_skill_types": require,
           "add_skill_types": add, "exclude_skill_types": exclude, "levels": [],
           "stat_sets": [{"base_flags": [], "stat_map": {}, "label": null, "base_effectiveness": null,
                          "incremental_effectiveness": null, "stat_keys": [],
                          "constant_stats": [], "levels": []}]})
}

/// Gem that grants a skill.
fn gem_of(skill: &Value) -> Value {
    json!({"additional_granted_effect_ids": [], "id": format!("Gem{}", skill["id"].as_str().unwrap_or_default()),
           "name": skill["id"], "granted_effect_id": skill["id"],
           "secondary_granted_effect_id": null, "tags": [], "req_str": 0,
           "req_dex": 0, "req_int": 0, "natural_max_level": 20, "tag_string": "", "is_lineage": false,
           "is_support": skill["is_support"]})
}

/// A support gem of the test data: `(id, require, add, exclude)`.
type Support = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
    &'static [&'static str],
);

const SUPPORTS: [Support; 7] = [
    ("MeleeSupport", &["Attack"], &[], &[]),
    ("SpellEchoSupport", &["Spell"], &[], &["Totem"]),
    (
        "SpellTotemSupport",
        &["Spell"],
        &["Totem", "SummonsTotem"],
        &[],
    ),
    ("TotemOnlySupport", &["SummonsTotem"], &[], &[]),
    ("FireSupport", &["Spell", "Attack", "OR"], &[], &[]),
    ("AwakenedFireSupport", &["Spell", "Attack", "OR"], &[], &[]),
    ("MinionSupport", &["Minion"], &[], &[]),
];

fn data() -> Result<GameDataBundle, serde_json::Error> {
    let actives: [(&str, &[&str]); 4] = [
        ("Slam", &["Attack", "Melee"]),
        ("Fireball", &["Spell", "Projectile"]),
        ("RaiseZombie", &["Minion", "Spell"]),
        ("ZombieSlam", &["Attack", "Melee"]),
    ];
    let mut skills: Vec<Value> = actives
        .iter()
        .map(|(id, types)| effect(id, false, [types, &[], &[], &[]]))
        .collect();
    skills.extend(
        SUPPORTS
            .iter()
            .map(|(id, require, add, exclude)| effect(id, true, [&[], require, add, exclude])),
    );
    for skill in &mut skills {
        match skill["id"].as_str() {
            Some("RaiseZombie") => {
                skill["minion_list"] = json!(["Zombie"]);
                skill["minion_skill_types"] = json!(["Attack", "Melee"]);
            }
            Some("AwakenedFireSupport") => skill["plus_version_of"] = json!("FireSupport"),
            _ => {}
        }
    }
    let gems: Vec<Value> = skills
        .iter()
        .filter(|skill| skill["id"] != "ZombieSlam")
        .map(gem_of)
        .collect();
    serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test", "bases": [], "gems": gems, "skills": skills,
        "minions": {"Zombie": {"fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "damage_spread": 0, "base_damage_ignores_attack_speed": false, "hostile": false, "monster_tags": [], "name": "Zombie", "life": 1.0, "damage": 1.0, "attack_time": 1.0,
                               "skill_list": ["ZombieSlam"]}}
    })))
}

/// Socket groups of skill set 1, then a second skill set with one Fireball group.
fn build(groups: &[&str]) -> Result<BuildDocument, Box<dyn std::error::Error>> {
    let gem = |name: &str| {
        let (name, enabled) = name
            .strip_prefix('-')
            .map_or((name, true), |rest| (rest, false));
        format!("<Gem nameSpec=\"{name}\" skillId=\"{name}\" level=\"20\" enabled=\"{enabled}\"/>")
    };
    let mut sockets = String::new();
    for group in groups {
        let (attrs, gems) = group.split_once('|').unwrap_or(("", group));
        let gems: String = gems.split(',').map(gem).collect();
        write!(sockets, "<Skill enabled=\"true\" {attrs}>{gems}</Skill>")?;
    }
    let xml = format!(
        "<PathOfBuilding><Build level=\"90\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\">{sockets}</SkillSet>\
         <SkillSet id=\"2\"><Skill enabled=\"true\">{}</Skill></SkillSet></Skills>\
         </PathOfBuilding>",
        gem("Fireball")
    );
    Ok(BuildDocument::parse(&xml)?)
}

fn compatible(groups: &[&str], group: usize) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    Ok(compatible_support_skill_ids(
        &build(groups)?,
        group,
        &data()?,
        crate::parser(),
    ))
}

#[test]
fn attack_and_spell_groups_take_matching_supports() -> TestResult {
    assert_eq!(
        compatible(&["Slam"], 0)?,
        ["AwakenedFireSupport", "FireSupport", "MeleeSupport"]
    );
    assert_eq!(
        compatible(&["Fireball"], 0)?,
        [
            "AwakenedFireSupport",
            "FireSupport",
            "SpellEchoSupport",
            "SpellTotemSupport"
        ]
    );
    Ok(())
}

#[test]
fn socketed_supports_add_their_skill_types() -> TestResult {
    // Spell Totem adds `SummonsTotem`, which the totem support needs, and `Totem`, which Spell
    // Echo excludes.
    assert_eq!(
        compatible(&["Fireball,SpellTotemSupport"], 0)?,
        ["AwakenedFireSupport", "FireSupport", "TotemOnlySupport"]
    );
    // A disabled support adds no types and stays a candidate.
    assert_eq!(
        compatible(&["Fireball,-SpellTotemSupport"], 0)?,
        compatible(&["Fireball"], 0)?
    );
    Ok(())
}

#[test]
fn minion_skills_take_supports_of_their_skill_types() -> TestResult {
    assert_eq!(
        compatible(&["RaiseZombie"], 0)?,
        [
            "AwakenedFireSupport",
            "FireSupport",
            "MeleeSupport",
            "MinionSupport",
            "SpellEchoSupport",
            "SpellTotemSupport"
        ]
    );
    Ok(())
}

#[test]
fn socketed_supports_and_their_awakened_counterparts_are_excluded() -> TestResult {
    let without_fire = ["MeleeSupport"];
    assert_eq!(compatible(&["Slam,FireSupport"], 0)?, without_fire);
    assert_eq!(compatible(&["Slam,AwakenedFireSupport"], 0)?, without_fire);
    assert_eq!(
        compatible(&["Slam,MeleeSupport"], 0)?,
        ["AwakenedFireSupport", "FireSupport"]
    );
    Ok(())
}

#[test]
fn groups_without_active_skills_or_supports_take_none() -> TestResult {
    let none: [&str; 0] = [];
    assert_eq!(compatible(&["MeleeSupport"], 0)?, none);
    assert_eq!(compatible(&["-Slam"], 0)?, none);
    assert_eq!(compatible(&["source=\"Explode\"|Slam"], 0)?, none);
    assert_eq!(compatible(&["Slam"], 1)?, none);
    Ok(())
}

#[test]
fn the_active_skill_set_selects_the_group() -> TestResult {
    let mut doc = build(&["Slam"])?;
    doc.active_skill_set = 2;
    assert!(
        compatible_support_skill_ids(&doc, 0, &data()?, crate::parser())
            .contains(&"SpellEchoSupport".to_owned())
    );
    Ok(())
}

/// Game data with dual-effect support gems (`secondary_granted_effect_id`) such as Cast on
/// Critical Strike and Guardian's Blessing.
fn dual_support_data() -> Result<GameDataBundle, serde_json::Error> {
    let mut skills = vec![
        effect("Slam", false, [&["Attack", "Melee"], &[], &[], &[]]),
        effect(
            "Fireball",
            false,
            [&["Spell", "Triggerable"], &[], &[], &[]],
        ),
        effect(
            "RaiseZombie",
            false,
            [&["Minion", "CreatesMinion"], &[], &[], &[]],
        ),
        effect("Aura", false, [&["CanHaveBlessing"], &[], &[], &[]]),
        effect("CastOnCrit", true, [&[], &["Attack"], &[], &[]]),
        effect(
            "CastOnCritTriggered",
            true,
            [&[], &["Spell", "Triggerable", "AND"], &[], &[]],
        ),
        effect("AwakenedCastOnCrit", true, [&[], &["Attack"], &[], &[]]),
        effect(
            "AwakenedCastOnCritTriggered",
            true,
            [&[], &["Spell", "Triggerable", "AND"], &[], &[]],
        ),
        effect(
            "GuardiansBlessing",
            true,
            [&[], &["CanHaveBlessing"], &[], &[]],
        ),
        effect(
            "GuardiansBlessingMinion",
            true,
            [&[], &["CreatesMinion"], &[], &[]],
        ),
    ];
    // Mark `plus_version_of` only on the secondary effect to ensure collision checks inspect it.
    if let Some(skill) = skills
        .iter_mut()
        .find(|s| s["id"] == "AwakenedCastOnCritTriggered")
    {
        skill["plus_version_of"] = json!("CastOnCritTriggered");
    }
    let gem = |id: &str, secondary: Option<&str>, is_support: bool| {
        json!({"additional_granted_effect_ids": [], "id": format!("Gem{id}"), "name": id, "granted_effect_id": id,
               "secondary_granted_effect_id": secondary, "tags": [], "req_str": 0,
               "req_dex": 0, "req_int": 0, "natural_max_level": 20, "tag_string": "", "is_lineage": false, "is_support": is_support})
    };
    let gems = vec![
        gem("Slam", None, false),
        gem("Fireball", None, false),
        gem("RaiseZombie", None, false),
        gem("Aura", None, false),
        gem("CastOnCrit", Some("CastOnCritTriggered"), true),
        gem(
            "AwakenedCastOnCrit",
            Some("AwakenedCastOnCritTriggered"),
            true,
        ),
        gem("GuardiansBlessing", Some("GuardiansBlessingMinion"), true),
    ];
    serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test", "bases": [], "gems": gems, "skills": skills,
    })))
}

fn dual_compatible(
    bundle: &GameDataBundle,
    group: &str,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    Ok(compatible_support_skill_ids(
        &build(&[group])?,
        0,
        bundle,
        crate::parser(),
    ))
}

#[test]
fn dual_effect_supports_match_on_secondary_granted_effect() -> TestResult {
    let bundle = dual_support_data()?;
    assert_eq!(
        dual_compatible(&bundle, "Fireball")?,
        ["AwakenedCastOnCrit", "CastOnCrit"]
    );
    assert_eq!(
        dual_compatible(&bundle, "RaiseZombie")?,
        ["GuardiansBlessing"]
    );
    assert_eq!(
        dual_compatible(&bundle, "Slam")?,
        ["AwakenedCastOnCrit", "CastOnCrit"]
    );
    assert_eq!(dual_compatible(&bundle, "Aura")?, ["GuardiansBlessing"]);
    Ok(())
}

#[test]
fn dual_effect_supports_exclude_secondary_and_awakened_collisions() -> TestResult {
    let bundle = dual_support_data()?;
    let none: [&str; 0] = [];
    assert_eq!(dual_compatible(&bundle, "Fireball,CastOnCrit")?, none);
    assert_eq!(
        dual_compatible(&bundle, "Fireball,AwakenedCastOnCrit")?,
        none
    );
    assert_eq!(dual_compatible(&bundle, "Slam,CastOnCrit")?, none);
    assert_eq!(
        dual_compatible(&bundle, "RaiseZombie,GuardiansBlessing")?,
        none
    );
    Ok(())
}

#[test]
fn a_support_for_a_weapon_type_needs_a_skill_that_uses_the_weapon() -> TestResult {
    let supports = |weapon_types: &[&str]| {
        let mut shot = effect("Shot", false, [&["Attack"], &[], &[], &[]]);
        shot["weapon_types"] = json!(weapon_types);
        let mut wisps = effect("Wisps", true, [&[], &["Attack"], &[], &[]]);
        wisps["weapon_types"] = json!(["Wand"]);
        let gems = [gem_of(&shot), gem_of(&wisps)];
        let data: GameDataBundle =
            serde_json::from_value(pob_fixtures::complete_game_data(json!({
                "game": "poe1", "upstream_commit": "test", "gems": gems, "skills": [shot, wisps]
            })))?;
        let doc = build(&["Shot"])?;
        Ok::<_, Box<dyn std::error::Error>>(compatible_support_skill_ids(
            &doc,
            0,
            &data,
            crate::parser(),
        ))
    };
    assert_eq!(supports(&["Bow", "Wand"])?, ["Wisps"]);
    assert_eq!(supports(&["Bow"])?, [] as [&str; 0]);
    assert_eq!(supports(&[])?, [] as [&str; 0]);
    Ok(())
}
