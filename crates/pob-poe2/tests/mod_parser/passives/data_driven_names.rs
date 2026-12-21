//! Data-driven skill, keystone, gem tag, and class names in the `PoE` 2 modifier parser.

use std::collections::BTreeSet;

use pob_core::mod_db::{ModTag, ModType, ModValue};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::TreeNames;
use pob_poe2::mod_parser::ModParser;
use serde_json::json;

use crate::{parse_mod, parse_ok};

#[test]
fn shipped_data_populates_new_skills_keystones_gem_tags_and_poe2_classes() {
    // Active skills added in game data that were missing from the old static list.
    for line in [
        "+2 to Level of all Viper Strike Skills",
        "20% increased Viper Strike Damage",
    ] {
        let mods = parse_ok(line);
        assert!(!mods.is_empty(), "line: {line}");
    }

    // Historical and timeless legion keystones from committed trees and legion data.
    for keystone in ["Acrobatics", "Dance with Death", "Divine Flesh"] {
        let mods = parse_ok(keystone);
        assert_eq!(mods.len(), 2, "keystone: {keystone}");
        assert_eq!(mods[0].name, "Keystone");
        assert_eq!(mods[0].value, ModValue::Text(keystone.to_owned()));
        assert!(mods[1].name.starts_with("Condition:Have"));
    }

    // Gem tags derived from game data (including newly exported tags like `bone`).
    let bone = parse_ok("+2 to Level of all Bone Skills");
    assert_eq!(bone.len(), 1);
    assert_eq!(bone[0].name, "GemLevel");
    assert_eq!(bone[0].mod_type, ModType::Base);
    assert!(bone[0].tags.contains(&ModTag::SkillType {
        skill_type: crate::skill_type_id("GemTag:bone"),
        neg: false,
    }));

    // `PoE` 2 class prefixes come from tree classes (and `PoE` 1-only `Scion` is absent).
    for (prefix, cond) in [
        ("Warrior: +10 to Strength", "ConnectedToWarriorStart"),
        ("Druid: +10 to Strength", "ConnectedToDruidStart"),
    ] {
        let mods = parse_ok(prefix);
        assert_eq!(mods.len(), 1, "prefix: {prefix}");
        assert!(mods[0].tags.contains(&ModTag::condition(cond)), "{mods:?}");
    }
    assert!(!parse_mod("Scion: +10 to Strength").is_complete());
}

#[test]
fn parser_derives_names_only_from_its_own_loaded_data() -> Result<(), Box<dyn std::error::Error>> {
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2",
        "upstream_commit": "test",
        "gems": [{
            "id": "G/SynthBolt",
            "name": "Synthetic Bolt",
            "granted_effect_id": "SynthBolt",
            "secondary_granted_effect_id": null,
            "additional_granted_effect_ids": [],
            "tags": ["spell", "synthetic_tag"],
            "req_str": 0, "req_dex": 0, "req_int": 0,
            "natural_max_level": 20, "is_support": false
        }],
        "skills": [{
            "id": "SynthBolt", "name": "Synthetic Bolt", "is_support": false,
            "cast_time": 1.0, "base_effectiveness": null, "incremental_effectiveness": null,
            "damage_effectiveness": null, "skill_types": ["Spell"],
            "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
            "quality_stats": [], "alt_quality_stats": [], "levels": [],
            "stat_sets": [{
                "label": null, "base_flags": [], "stat_keys": [], "constant_stats": [],
                "stat_map": {}, "levels": []
            }]
        }]
    })))?;
    let trees = TreeNames {
        keystones: BTreeSet::from(["Synthetic Keystone".to_owned()]),
        cluster_keystones: BTreeSet::new(),
        classes: BTreeSet::from(["Tactician".to_owned()]),
    };
    let parser = ModParser::new(&data, &trees);
    let empty = ModParser::empty();

    assert!(
        parser
            .parse_mod("25% increased Synthetic Bolt Damage")
            .is_complete()
    );
    assert!(
        !empty
            .parse_mod("25% increased Synthetic Bolt Damage")
            .is_complete()
    );

    assert!(parser.parse_mod("Synthetic Keystone").is_complete());
    assert!(!empty.parse_mod("Synthetic Keystone").is_complete());

    let tag_res = parser.parse_mod("+2 to Level of all Synthetic_Tag Skills");
    assert!(tag_res.is_complete());
    assert!(tag_res.mods[0].tags.contains(&ModTag::SkillType {
        skill_type: crate::skill_type_id("GemTag:synthetic_tag"),
        neg: false,
    }));
    let empty_tag_res = empty.parse_mod("+2 to Level of all Synthetic_Tag Skills");
    assert!(!empty_tag_res.mods[0].tags.contains(&ModTag::SkillType {
        skill_type: crate::skill_type_id("GemTag:synthetic_tag"),
        neg: false,
    }));

    let class_res = parser.parse_mod("Tactician: +10 to Strength");
    assert!(class_res.is_complete(), "{class_res:?}");
    assert!(
        class_res.mods[0]
            .tags
            .contains(&ModTag::condition("ConnectedToTacticianStart"))
    );
    assert!(!empty.parse_mod("Tactician: +10 to Strength").is_complete());
    Ok(())
}
