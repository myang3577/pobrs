//! Core keystone stat lines.

use pob_core::mod_db::{EvalConfig, ModDB, ModFlags, ModStore};

use crate::support::{keystone_db, names};

fn has_flag(db: &ModDB<'_>, flag: &str) -> bool {
    db.flag(&[flag], &EvalConfig::default())
}

#[test]
fn a_keystone_name_grants_the_keystone() {
    assert_eq!(
        names("Iron Reflexes"),
        ["Keystone", "Condition:HaveIronReflexes"]
    );
    assert_eq!(names("Lone Messenger"), ["Keystone"]);
}

#[test]
fn keystone_flags_reach_the_database() {
    let cases = [
        ("Chaos Inoculation", "ChaosInoculation"),
        ("Resolute Technique", "CannotBeEvaded"),
        ("Resolute Technique", "NeverCrit"),
        ("Iron Reflexes", "IronReflexes"),
        ("Acrobatics", "ConvertSpellSuppressionToSpellDodge"),
        ("Point Blank", "PointBlank"),
        ("Elemental Overload", "AilmentsAreNeverFromCrit"),
        ("Ancestral Bond", "DealNoDamage"),
        ("Blood Magic", "BloodMagicReserved"),
        ("Zealot's Oath", "ZealotsOath"),
        ("Ghost Reaver", "GhostReaver"),
        ("Ghost Reaver", "NoEnergyShieldRecharge"),
        ("Eldritch Battery", "EnergyShieldProtectsMana"),
        ("Eternal Youth", "EnergyShieldRechargeAppliesToLife"),
        ("Vaal Pact", "CannotRecoverLifeOutsideLeech"),
        ("Unwavering Stance", "CannotEvade"),
        ("Unwavering Stance", "StunImmune"),
        ("Divine Shield", "ArmourESRecoveryCap"),
        ("Iron Will", "IronWill"),
    ];
    for (keystone, flag) in cases {
        assert!(
            has_flag(&keystone_db(keystone), flag),
            "{keystone} should set {flag}"
        );
    }
}

#[test]
fn chaos_inoculation_removes_chaos_damage_taken() {
    let db = keystone_db("Chaos Inoculation");
    assert_eq!(db.more(&["ChaosDamageTaken"], &EvalConfig::default()), 0.0);
}

#[test]
fn mind_over_matter_takes_damage_from_mana() {
    let db = keystone_db("Mind Over Matter");
    let cfg = EvalConfig::default();
    assert_eq!(
        db.sum(
            pob_core::mod_db::ModType::Base,
            &["DamageTakenFromManaBeforeLife"],
            &cfg
        ),
        40.0
    );
}

#[test]
fn eldritch_battery_halves_recharge() {
    let db = keystone_db("Eldritch Battery");
    assert_eq!(
        db.more(&["EnergyShieldRecharge"], &EvalConfig::default()),
        0.5
    );
}

#[test]
fn acrobatics_overrides_suppression_and_caps_dodge() {
    let db = keystone_db("Acrobatics");
    let cfg = EvalConfig::default();
    assert_eq!(db.max_val(&["SpellDodgeChanceMax"], &cfg), None);
    let value = db.override_val(&["SpellDodgeChanceMax"], &cfg);
    assert_eq!(value.and_then(|v| v.as_number()), Some(75.0));
    let value = db.override_val(&["SpellSuppressionChance"], &cfg);
    assert_eq!(value.and_then(|v| v.as_number()), Some(0.0));
}

#[test]
fn avatar_of_fire_converts_and_removes_other_damage() {
    let db = keystone_db("Avatar of Fire");
    let cfg = EvalConfig::default();
    for kind in ["Physical", "Cold", "Lightning"] {
        let name = format!("{kind}DamageConvertToFire");
        assert_eq!(
            db.sum(pob_core::mod_db::ModType::Base, &[name.as_str()], &cfg),
            50.0
        );
    }
    for kind in ["Physical", "Cold", "Lightning", "Chaos"] {
        assert!(has_flag(&db, &format!("DealNo{kind}")));
    }
    assert!(!has_flag(&db, "DealNoFire"));
}

#[test]
fn blood_magic_removes_mana_and_costs_life() {
    let db = keystone_db("Blood Magic");
    let cfg = EvalConfig::default();
    // -100% and 10% more maximum Life: only the Mana modifier is multiplied away.
    assert_eq!(db.more(&["Mana"], &cfg), 0.0);
    assert!((db.more(&["Life"], &cfg) - 1.1).abs() < 1e-9);
    assert!(has_flag(&db, "CostLifeInsteadOfMana"));
}

#[test]
fn vaal_pact_makes_melee_leech_instant() {
    let db = keystone_db("Vaal Pact");
    let melee = EvalConfig {
        flags: ModFlags::MELEE,
        ..EvalConfig::default()
    };
    assert_eq!(
        db.sum(
            pob_core::mod_db::ModType::Base,
            &["InstantLifeLeech"],
            &melee
        ),
        100.0
    );
    assert_eq!(
        db.sum(
            pob_core::mod_db::ModType::Base,
            &["InstantLifeLeech"],
            &EvalConfig::default()
        ),
        0.0
    );
}

#[test]
fn pain_attunement_needs_low_life() {
    let mut db = keystone_db("Pain Attunement");
    let cfg = EvalConfig {
        flags: ModFlags::SPELL,
        ..EvalConfig::default()
    };
    assert_eq!(db.more(&["Damage"], &cfg), 1.0);
    db.state.set_condition("LowLife", true);
    assert!((db.more(&["Damage"], &cfg) - 1.3).abs() < 1e-9);
}

#[test]
fn elemental_overload_needs_a_recent_crit() {
    let mut db = keystone_db("Elemental Overload");
    let cfg = EvalConfig {
        keyword_flags: pob_core::mod_db::KeywordFlags::HIT,
        ..EvalConfig::default()
    };
    assert_eq!(db.more(&["ElementalDamage"], &cfg), 1.0);
    db.state.set_condition("CritInPast8Sec", true);
    assert!((db.more(&["ElementalDamage"], &cfg) - 1.4).abs() < 1e-9);
}

#[test]
fn ancestral_bond_adds_a_totem_and_blocks_own_damage() {
    let db = keystone_db("Ancestral Bond");
    let cfg = EvalConfig::default();
    assert_eq!(
        db.sum(pob_core::mod_db::ModType::Base, &["ActiveTotemLimit"], &cfg),
        1.0
    );
    assert!(has_flag(&db, "DealNoDamage"));
    let totem = EvalConfig {
        skill_types: [26].into_iter().collect(),
        ..EvalConfig::default()
    };
    assert!(!db.flag(&["DealNoDamage"], &totem));
}

#[test]
fn crimson_dance_raises_bleed_stacks() {
    let db = keystone_db("Crimson Dance");
    let cfg = EvalConfig::default();
    let value = db.override_val(&["BleedStacksMax"], &cfg);
    assert_eq!(value.and_then(|v| v.as_number()), Some(8.0));
    assert!(
        (db.more(
            &["Damage"],
            &EvalConfig {
                keyword_flags: pob_core::mod_db::KeywordFlags::BLEED,
                ..cfg
            }
        ) - 0.5)
            .abs()
            < 1e-9
    );
}

#[test]
fn timeless_historical_and_cluster_keystones_come_from_game_data() {
    // Timeless legion keystones and historical passive tree keystones parse with conditions.
    for name in [
        "Worship the Blightheart",
        "Black Scythe Training",
        "Strength of Blood",
        "Phase Acrobatics",
    ] {
        let parsed = crate::support::parse_complete(name);
        assert_eq!(parsed.mods.len(), 2, "keystone: {name}");
        assert_eq!(parsed.mods[0].name, "Keystone");
        assert!(parsed.mods[1].name.starts_with("Condition:Have"));
    }
    // Cluster jewel keystones emit only the Keystone list entry without Condition:Have*.
    for name in [
        "Hollow Palm Technique",
        "Lone Messenger",
        "Disciple of Kitava",
    ] {
        assert_eq!(names(name), ["Keystone"], "cluster keystone: {name}");
    }
    // Unicode skill name from game data parses cleanly.
    let golem =
        crate::support::parse_complete("20% increased Summon Chaos Golem of the Maelström Damage");
    assert_eq!(golem.mods.len(), 1);
}

#[test]
fn parser_derives_skills_keystones_and_classes_from_its_loaded_data()
-> Result<(), Box<dyn std::error::Error>> {
    use std::collections::BTreeSet;

    use pob_core::mod_db::ModTag;
    use pob_data_gen::game_data::GameDataBundle;
    use pob_data_gen::tree::TreeNames;
    use pob_poe1::mod_parser::ModParser;
    use serde_json::json;

    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1",
        "upstream_commit": "test",
        "gems": [{
            "id": "G/SynthNova",
            "name": "Synthetic Nova",
            "granted_effect_id": "SynthNova",
            "secondary_granted_effect_id": null,
            "additional_granted_effect_ids": [],
            "tags": ["spell", "area"],
            "req_str": 0, "req_dex": 0, "req_int": 0,
            "natural_max_level": 20, "is_support": false
        }],
        "skills": [pob_fixtures::complete_skill(serde_json::json!({
            "id": "SynthNova",
            "name": "Synthetic Nova",
            "is_support": false,
            "cast_time": 1.0,
            "skill_types": ["Spell"],
            "stat_sets": [{
                "label": null, "base_flags": [], "stat_keys": [], "constant_stats": [],
                "stat_map": {}, "levels": []
            }]
        }))]
    })))?;
    let trees = TreeNames {
        keystones: BTreeSet::from(["Synthetic Keystone".to_owned()]),
        cluster_keystones: BTreeSet::from(["Synthetic Cluster".to_owned()]),
        classes: BTreeSet::from(["Artificer".to_owned()]),
    };
    let parser = ModParser::new(&data, &trees);
    let empty = ModParser::empty();

    let skill_res = parser.parse_mod("30% increased Synthetic Nova Damage");
    assert!(skill_res.is_complete(), "{skill_res:?}");
    assert!(
        !empty
            .parse_mod("30% increased Synthetic Nova Damage")
            .is_complete()
    );

    let ks_res = parser.parse_mod("Synthetic Keystone");
    assert!(ks_res.is_complete());
    assert_eq!(ks_res.mods.len(), 2);
    assert!(!empty.parse_mod("Synthetic Keystone").is_complete());

    let cluster_res = parser.parse_mod("Synthetic Cluster");
    assert!(cluster_res.is_complete());
    assert_eq!(cluster_res.mods.len(), 1);
    assert!(parser.is_cluster_keystone("Synthetic Cluster"));
    assert!(!parser.is_cluster_keystone("Synthetic Keystone"));

    let class_res = parser.parse_mod("Artificer: +10 to maximum Life");
    assert!(class_res.is_complete(), "{class_res:?}");
    assert!(
        class_res.mods[0]
            .tags
            .contains(&ModTag::condition("ConnectedToArtificerStart"))
    );
    assert!(
        !empty
            .parse_mod("Artificer: +10 to maximum Life")
            .is_complete()
    );
    Ok(())
}
