//! The config options that a build uses.

use std::collections::BTreeSet;

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, MultiplierTag};
use pob_data_gen::game_data::{ConfigSection, ConfigSkill, ConfigVisibility};
use serde_json::json;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Options that each have one visibility rule, with the id `<kind>:<value>`.
fn sections(rules: &[(&str, &str)]) -> Result<Vec<ConfigSection>, serde_json::Error> {
    let options: Vec<_> = rules
        .iter()
        .map(|(kind, value)| {
            let name = format!("{kind}:{value}");
            json!({"id": name, "name": name, "label": name, "kind": "check", "choices": [],
                "default": null, "placeholder": null, "tooltip": null, "implies": [],
                "visibility": [{"kind": kind, "values": [value]}], "hide_if_invalid": false,
                "show_all": "everywhere", "zero_applies": false, "has_apply": true, "effects": []})
        })
        .collect();
    serde_json::from_value(json!([{"name": "Section", "headings": [], "options": options}]))
}

fn shown(
    visibility: &ConfigVisibility<'_>,
    rules: &[(&str, &str)],
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let doc = BuildDocument::parse("<PathOfBuilding><Build/></PathOfBuilding>")?;
    Ok(visibility.visible_options(&doc, &sections(rules)?))
}

const NONE: [&str; 0] = [];

const AILMENTS: [(&str, &str); 4] = [
    ("ifEnemyCond", "Ignited"),
    ("ifEnemyCond", "Burning"),
    ("ifEnemyCond", "Frozen"),
    ("ifEnemyCond", "Shocked"),
];

/// The ailment options that show when the player has the modifier `name`.
fn ailments_of(name: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut player = ModDB::new();
    player.add_mod(Mod::number(name, ModType::Inc, 10.0));
    let (enemy, cfg) = (ModDB::new(), EvalConfig::default());
    let visibility = ConfigVisibility::new(Game::Poe1, &player, &enemy, &cfg, false);
    shown(&visibility, &AILMENTS)
}

#[test]
fn the_name_of_a_modifier_shows_the_ailment_options_of_its_damage_type() -> TestResult {
    let fire = ["ifEnemyCond:Ignited", "ifEnemyCond:Burning"];
    assert_eq!(ailments_of("FireDamage")?, fire);
    assert_eq!(ailments_of("EnemyIgniteChance")?, fire);
    assert_eq!(ailments_of("ColdResist")?, ["ifEnemyCond:Frozen"]);
    assert_eq!(ailments_of("EnemyFreezeDuration")?, ["ifEnemyCond:Frozen"]);
    assert_eq!(ailments_of("LightningDamage")?, NONE);
    Ok(())
}

#[test]
fn a_modifier_of_the_base_character_shows_no_option() -> TestResult {
    let mut player = ModDB::new();
    player.add_mod(Mod::number("FireDamage", ModType::Inc, 10.0).with_source("Base"));
    let (enemy, cfg) = (ModDB::new(), EvalConfig::default());
    let visibility = ConfigVisibility::new(Game::Poe1, &player, &enemy, &cfg, false);
    assert_eq!(shown(&visibility, &AILMENTS)?, NONE);
    Ok(())
}

#[test]
fn an_active_skill_shows_the_options_of_its_modifiers_types_and_data() -> TestResult {
    let rules = [
        ("ifCond", "CritRecently"),
        ("ifEnemyCond", "Frozen"),
        ("ifSkillType", "Triggered"),
        ("ifSkillFlag", "brand"),
        ("ifSkillData", "explodeCorpse"),
        ("ifSkill", "Cruelty"),
        ("ifFlag", "brand"),
    ];
    let modifier =
        Mod::number("ColdMin", ModType::Base, 1.0).with_tag(ModTag::condition("CritRecently"));
    let types = BTreeSet::from(["Triggered".to_owned()]);
    let flags = BTreeSet::from(["brand".to_owned()]);
    let skill = ConfigSkill {
        types: &types,
        flags: &flags,
        supports: vec!["Cruelty"],
        mods: vec![&modifier],
        data_keys: vec!["explodeCorpse"],
    };
    let (player, enemy, cfg) = (ModDB::new(), ModDB::new(), EvalConfig::default());
    let mut visibility = ConfigVisibility::new(Game::Poe2, &player, &enemy, &cfg, false);
    visibility.record_skill(&skill);
    // Only the main skill shows the options of a flag.
    assert_eq!(shown(&visibility, &rules)?.len(), rules.len() - 1);
    visibility.record_main_skill(&skill);
    assert_eq!(shown(&visibility, &rules)?.len(), rules.len());
    Ok(())
}

#[test]
fn a_modifier_of_the_enemy_reads_the_enemy() -> TestResult {
    let tag = |actor: Option<&str>| {
        ModTag::Multiplier(MultiplierTag {
            var: "Stacks".to_owned(),
            actor: actor.map(str::to_owned),
            ..MultiplierTag::default()
        })
    };
    let rules = [
        ("ifCond", "Chilled"),
        ("ifEnemyCond", "Chilled"),
        ("ifMult", "Stacks"),
        ("ifEnemyMult", "Stacks"),
    ];
    let shown_by = |game, tag| {
        let mut enemy = ModDB::new();
        enemy.add_mod(Mod::number("DamageTaken", ModType::Inc, 10.0).with_tag(tag));
        let (player, cfg) = (ModDB::new(), EvalConfig::default());
        shown(
            &ConfigVisibility::new(game, &player, &enemy, &cfg, false),
            &rules,
        )
    };
    let own = shown_by(Game::Poe1, ModTag::condition("Chilled"))?;
    assert_eq!(own, ["ifEnemyCond:Chilled"]);
    assert_eq!(shown_by(Game::Poe1, tag(None))?, ["ifEnemyMult:Stacks"]);
    // Only PoE 2 reads the multiplier of another actor.
    assert_eq!(
        shown_by(Game::Poe2, tag(Some("player")))?,
        ["ifMult:Stacks"]
    );
    assert_eq!(shown_by(Game::Poe1, tag(Some("player")))?, NONE);
    Ok(())
}

#[test]
fn a_heading_shows_by_its_own_rules() -> TestResult {
    let heading = |id: &str, option: &str| {
        json!({"id": id, "label": id, "before": 0, "show_all": "nowhere",
            "visibility": [{"kind": "ifOption", "values": [option]}]})
    };
    let sections: Vec<ConfigSection> = serde_json::from_value(json!([{"name": "Section",
        "headings": [heading("Shown:", "enabled"), heading("Hidden:", "absent")],
        "options": []}]))?;
    let doc = BuildDocument::parse(
        r#"<PathOfBuilding><Build/><Config><ConfigSet id="1">
        <Input name="enabled" boolean="true"/></ConfigSet></Config></PathOfBuilding>"#,
    )?;
    let (player, enemy, cfg) = (ModDB::new(), ModDB::new(), EvalConfig::default());
    let visibility = ConfigVisibility::new(Game::Poe1, &player, &enemy, &cfg, false);
    assert_eq!(visibility.visible_options(&doc, &sections), ["Shown:"]);
    Ok(())
}
