//! Tests of the gem level and quality bonuses.

use pob_core::Game;
use pob_core::mod_db::ModDB;
use serde_json::json;

use super::properties::gem_level;
use super::*;
use crate::mod_parser::ModParser;

fn parser() -> ModParser {
    let (data, trees) = pob_fixtures::shipped_parser_inputs(Game::Poe1);
    ModParser::new(data, trees)
}

fn in_slot(slot: &str) -> EvalConfig {
    EvalConfig {
        slot_name: Some(slot.to_owned()),
        ..EvalConfig::default()
    }
}

fn skill(base_mods: &serde_json::Value) -> SkillDef {
    serde_json::from_value(pob_fixtures::complete_skill(json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": "Test", "name": "Test", "is_support": false, "cast_time": null,
        "base_effectiveness": null, "incremental_effectiveness": null,
        "damage_effectiveness": null, "skill_types": [], "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [], "levels": [], "stat_sets": [],
        "base_mods": base_mods,
    })))
    .unwrap_or_else(|e| unreachable!("{e}"))
}

fn base_mod(tag_type: &str) -> serde_json::Value {
    json!({"name": "Speed", "mod_type": "MORE", "value": 10, "flags": 0,
        "keyword_flags": 0, "tags": [{"type": tag_type}]})
}

#[test]
fn global_effect_tag_in_base_mods_counts() {
    assert!(has_global_effect(&skill(&json!([base_mod(
        "GlobalEffect"
    )]))));
    assert!(!has_global_effect(&skill(&json!([base_mod("Condition")]))));
    assert!(!has_global_effect(&skill(&json!([]))));
}

fn named(id: &str, name: &str, is_support: bool, types: &[&str]) -> SkillDef {
    let mut def = skill(&json!([]));
    def.id = id.into();
    def.name = name.into();
    def.is_support = is_support;
    def.skill_types = types.iter().map(|t| (*t).to_owned()).collect();
    def
}

fn level_bonus_of(line: &str, def: &SkillDef) -> u32 {
    level_bonus_with_tags(line, def, &[])
}

/// Level bonus of `line` for a gem with the tags `tags`.
fn level_bonus_with_tags(line: &str, def: &SkillDef, tags: &[&str]) -> u32 {
    let mut db = ModDB::new();
    db.add_list(&parser().parse_mod(line).mods);
    let tags: Vec<String> = tags.iter().map(|t| (*t).to_owned()).collect();
    gem_level(&db, def, &tags, &EvalConfig::default(), 1) - 1
}

#[test]
fn socketed_support_level_penalty_respects_the_slot_and_minimum_level() {
    let support = named("SupportCruelty", "Cruelty", true, &[]);
    let active = named("Fireball", "Fireball", false, &[]);
    let mut db = ModDB::new();
    for mut m in parser()
        .parse_mod("-2 to Level of Socketed Support Gems")
        .mods
    {
        m.tags = vec![pob_core::mod_db::ModTag::SocketedIn(
            pob_core::mod_db::SocketedInTag {
                slot_name: Some("Helmet".to_owned()),
                ..pob_core::mod_db::SocketedInTag::default()
            },
        )];
        db.add_mod(m);
    }
    let support_tags = ["support".to_owned()];
    let active_tags = ["grants_active_skill".to_owned()];
    assert_eq!(
        gem_level(&db, &support, &support_tags, &in_slot("Helmet"), 20),
        18
    );
    assert_eq!(
        gem_level(&db, &support, &support_tags, &in_slot("Helmet"), 1),
        1
    );
    assert_eq!(
        gem_level(&db, &support, &support_tags, &in_slot("Gloves"), 20),
        20
    );
    assert_eq!(
        gem_level(&db, &active, &active_tags, &in_slot("Helmet"), 20),
        20
    );
}

#[test]
fn gem_level_keywords_exclude_supports_and_name_prefixes() {
    let fire_support = named("SupportFirePen", "Fire Penetration", true, &["Fire"]);
    let echo = named("SupportSpellEcho", "Spell Echo", true, &[]);
    let fireball = named("Fireball", "Fireball", false, &["Fire", "Spell"]);
    for line in [
        "+1 to Level of all Fire Skill Gems",
        "+1 to Level of all Skill Gems",
    ] {
        let fire_support_tags = ["fire", "support"];
        let echo_tags = ["spell", "support"];
        let fireball_tags = ["fire", "grants_active_skill", "spell"];
        assert_eq!(
            level_bonus_with_tags(line, &fire_support, &fire_support_tags),
            0,
            "{line}"
        );
        assert_eq!(level_bonus_with_tags(line, &echo, &echo_tags), 0, "{line}");
        assert_eq!(
            level_bonus_with_tags(line, &fireball, &fireball_tags),
            1,
            "{line}"
        );
    }
}

#[test]
fn gem_level_keywords_read_the_gem_not_its_support_effect() {
    // Automation is a skill gem that also grants a support effect (`calcLib.gemIsType`).
    let support_effect = named("SupportAutomation", "Automation", true, &[]);
    let tags = ["grants_active_skill", "intelligence", "spell", "trigger"];
    let line = "+2 to Level of all Intelligence Skill Gems";
    assert_eq!(level_bonus_with_tags(line, &support_effect, &tags), 2);
    let fireball = named("Fireball", "Fireball", false, &["Fire", "Spell"]);
    let line = "+1 to Level of all Fire Skill Gems";
    assert_eq!(
        level_bonus_with_tags(line, &fireball, &["grants_active_skill"]),
        0
    );
}

#[test]
fn gem_level_name_keyword_matches_exact_vaal_and_transfigured_names() {
    let line = "+1 to Level of all Arc Gems";
    assert_eq!(level_bonus_of(line, &named("Arc", "Arc", false, &[])), 1);
    assert_eq!(
        level_bonus_of(line, &named("VaalArc", "Vaal Arc", false, &[])),
        1
    );
    let alt = named("ArcAltX", "Arc of Surging", false, &[]);
    assert_eq!(level_bonus_of(line, &alt), 1);
    let other = named("Arctic", "Arctic Armour", false, &[]);
    assert_eq!(level_bonus_of(line, &other), 0);
}

#[test]
fn gem_level_name_keyword_matches_transfigured_names_that_differ_from_the_id() {
    let sweep = named("SweepAltX", "Holy Sweep of Hammerfalls", false, &[]);
    let bargain = named("DarkPactAltX", "Dark Bargain of Trarthus", false, &[]);
    assert_eq!(
        level_bonus_of("+1 to Level of all Holy Sweep Gems", &sweep),
        1
    );
    assert_eq!(
        level_bonus_of("+1 to Level of all Dark Bargain Gems", &bargain),
        1
    );
}

#[test]
fn gem_level_name_keyword_ignores_unrelated_gems_with_of_in_the_name() {
    let line = "+1 to Level of all Holy Sweep Gems";
    let other_alt = named("DarkPactAltX", "Dark Bargain of Trarthus", false, &[]);
    let herald = named("HeraldOfAsh", "Herald of Ash", false, &[]);
    let base = named("Sweep", "Holy Sweep", false, &[]);
    assert_eq!(level_bonus_of(line, &other_alt), 0);
    assert_eq!(level_bonus_of(line, &herald), 0);
    assert_eq!(level_bonus_of(line, &base), 1);
    // Only transfigured gems match "<name> of": a base gem named "Herald of Ash" does not
    // match the keyword "herald" through the name.
    assert_eq!(level_bonus_of("+1 to Level of all Herald Gems", &herald), 0);
}

#[test]
fn gem_level_keywords_match_gem_tags() {
    let line = "+3 to Level of all Critical Support Gems";
    let support = named(
        "SupportOverloadedIntensity",
        "Overloaded Intensity",
        true,
        &[],
    );
    let active = named("Fireball", "Fireball", false, &["Fire", "Spell"]);
    let tags = ["critical".to_owned(), "support".to_owned()];
    let mut db = ModDB::new();
    db.add_list(&parser().parse_mod(line).mods);
    assert_eq!(
        gem_level(&db, &support, &tags, &EvalConfig::default(), 1) - 1,
        3
    );
    assert_eq!(
        gem_level(&db, &support, &[], &EvalConfig::default(), 1) - 1,
        0
    );
    let active_tags = ["fire".to_owned(), "grants_active_skill".to_owned()];
    assert_eq!(
        gem_level(&db, &active, &active_tags, &EvalConfig::default(), 1) - 1,
        0
    );
}

#[test]
fn aoe_gem_levels_apply_to_area_support_gems() {
    let support = named("SupportIntensify", "Intensify", true, &[]);
    let area_type_only = named("AreaTypeOnly", "Area Type Only", true, &["Area"]);
    let tags = ["area".to_owned(), "support".to_owned()];
    let mut db = ModDB::new();
    let parsed = parser().parse_mod("+2 to Level of Socketed AoE Gems");
    db.add_list(&crate::calc::setup::slot_mods::fill_slot(
        "Helmet",
        parsed.mods,
    ));
    assert_eq!(gem_level(&db, &support, &tags, &in_slot("Helmet"), 21), 23);
    assert_eq!(gem_level(&db, &support, &[], &in_slot("Helmet"), 21), 21);
    assert_eq!(
        gem_level(&db, &area_type_only, &[], &in_slot("Helmet"), 21),
        21
    );
}

#[test]
fn non_exceptional_and_non_vaal_gem_keywords_check_gem_tags() {
    let support = named("SupportCritDmg", "Increased Critical Damage", true, &[]);
    let active = named("Fireball", "Fireball", false, &["Spell"]);
    let mut db = ModDB::new();
    db.add_list(
        &parser()
            .parse_mod("+1 to Level of all non-Exceptional Support Gems")
            .mods,
    );
    db.add_list(
        &parser()
            .parse_mod("+2 to Level of all non-Vaal Skill Gems")
            .mods,
    );
    assert_eq!(
        gem_level(
            &db,
            &support,
            &["support".to_owned()],
            &EvalConfig::default(),
            20
        ),
        21
    );
    assert_eq!(
        gem_level(
            &db,
            &support,
            &["support".to_owned(), "exceptional".to_owned()],
            &EvalConfig::default(),
            4
        ),
        4
    );
    assert_eq!(
        gem_level(
            &db,
            &active,
            &["grants_active_skill".to_owned(), "spell".to_owned()],
            &EvalConfig::default(),
            20
        ),
        22
    );
    assert_eq!(
        gem_level(
            &db,
            &active,
            &[
                "grants_active_skill".to_owned(),
                "spell".to_owned(),
                "vaal".to_owned()
            ],
            &EvalConfig::default(),
            20
        ),
        20
    );
}

#[test]
fn trap_and_mine_skill_types_give_trap_and_mine_keywords() {
    let types = |name: &str| BTreeSet::from([name.to_owned()]);
    assert!(skill_keywords(&types("Trapped"), KeywordFlags::NONE).contains(KeywordFlags::TRAP));
    assert!(skill_keywords(&types("RemoteMined"), KeywordFlags::NONE).contains(KeywordFlags::MINE));
}

#[test]
fn the_level_of_a_minion_selects_the_value_between_two_skill_levels()
-> Result<(), Box<dyn std::error::Error>> {
    let level = |level: u32, requirement: u32| {
        json!({"level": level, "level_requirement": requirement, "stat_interpolation": [],
            "cost": {}, "reservation": {}, "vaal_stored_uses": null,
            "soul_prevention_duration": null, "pvp_damage_multiplier": null})
    };
    let values = |level: u32, value: f64| json!({"level": level, "stat_interpolation": [2], "values": [value]});
    let mut def = skill(&json!([]));
    def.levels = serde_json::from_value(json!([level(1, 1), level(2, 11)]))?;
    def.stat_sets = serde_json::from_value(json!([{"base_flags": [], "stat_map": {},
        "stat_keys": ["damage"], "constant_stats": [],
        "levels": [values(1, 10.0), values(2, 30.0)]}]))?;
    let constants = pob_fixtures::poe1_constants()?;
    let damage = |minion_level: u32| {
        let gem = GemEffect {
            skill: &def,
            level: def.level_for_minion(minion_level),
            quality: 0,
            enable_global: true,
            skill_part: None,
            skill_mine_count: None,
            skill_stage_count: None,
            actor_level: Some(minion_level),
            tags: &[],
            source: None,
        };
        level_stats(&gem, &constants)["damage"]
    };
    assert_eq!(damage(1), 10.0);
    assert_eq!(damage(6), 20.0);
    assert_eq!(damage(11), 30.0);
    Ok(())
}

#[test]
fn poe2_set3_slots_are_never_active_in_poe1() {
    for use_second in [false, true] {
        assert!(!slot_in_active_set(Some("Weapon 1 Set 3"), use_second));
        assert!(!slot_in_active_set(Some("Weapon 2 Set 3"), use_second));
        assert!(!slot_in_active_set(
            Some("Weapon 1 Set 3 Abyssal Socket 1"),
            use_second,
        ));
    }
    assert!(slot_in_active_set(Some("Weapon 1"), false));
    assert!(!slot_in_active_set(Some("Weapon 1"), true));
    assert!(slot_in_active_set(Some("Weapon 1 Swap"), true));
    assert!(!crate::calc::equipment_slot_available(
        "Weapon 1 Set 3",
        "3_30",
        true,
    ));
    assert!(!crate::calc::equipment_slot_available(
        "Weapon 2 Set 3",
        "3_30",
        true,
    ));
}
