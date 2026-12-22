//! Equipment: flasks, tinctures, jewels, gloves, and item pools.

use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::calculate_build;
use serde_json::{Value, json};

use crate::{Gear, Node, Spec, TestResult, base_json, build_xml, data, item, run, tree};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_determination_quality, add_skill, eval_bundle,
};

#[test]
fn flasks_apply_after_custom_mods_weapon_conditions_and_config() -> TestResult {
    let gear = [
        Gear {
            slot: "Weapon 2",
            text: item("Buckler", &["Quality: 0"]),
        },
        Gear {
            slot: "Flask 1",
            text: item(
                "Granite Flask",
                &["+20% to Fire Resistance while using a Flask"],
            ),
        },
    ];
    let shield_node = Node(
        2,
        "ShieldFlask",
        "normal",
        &["20% increased effect of Flasks while holding a Shield"],
    );
    let custom =
        r#"<Input name="customMods" string="Flasks applied to you have 30% increased Effect"/>"#;
    let out = run(
        &Spec {
            nodes: &[2],
            gear: &gear,
            config: &[custom],
            ..Spec::default()
        },
        &[START_NODE, shield_node],
    )?;
    // 1500 * (1 + 0.20 + 0.30) = 2250 Armor.
    assert_eq!(out.stat("Armour"), 2250.0);

    // Unchecked conditionUsingFlask does not disable an active flask (`ConfigOptions.lua:1121`).
    let active_flask = Spec {
        gear: &[Gear {
            slot: "Flask 1",
            text: item("Granite Flask", &["+25% to Fire Resistance"]),
        }],
        config: &[
            r#"<Input name="conditionUsingFlask" boolean="false"/>"#,
            r#"<Input name="customMods" string="+30% to Fire Resistance while using a flask"/>"#,
        ],
        ..Spec::default()
    };
    assert_eq!(run(&active_flask, &[START_NODE])?.stat("FireResist"), -5.0);
    let no_flask = Spec {
        gear: &[],
        ..active_flask
    };
    assert_eq!(run(&no_flask, &[START_NODE])?.stat("FireResist"), -60.0);
    Ok(())
}

#[test]
fn unscalable_tag_and_corrupted_magic_jewel_mod_merge() -> TestResult {
    let adorned = "\
        Rarity: UNIQUE\nThe Adorned\nCrimson Jewel\n\
        50% increased Effect of Jewel Socket Passive Skills containing Corrupted Magic Jewels";
    let magic_jewel = "\
        Rarity: MAGIC\nCrimson Jewel\nImplicits: 1\n\
        +7 to Strength\n+7 to Strength\n+10 to Dexterity - Unscalable Value\nCorrupted";
    let gear = [
        Gear {
            slot: "Jewel 20",
            text: adorned.to_owned(),
        },
        Gear {
            slot: "Jewel 21",
            text: magic_jewel.to_owned(),
        },
        Gear {
            slot: "Flask 1",
            text: item("Granite Flask", &["+10 to Intelligence - Unscalable Value"]),
        },
    ];
    let flask_node = Node(
        2,
        "FlaskEff",
        "normal",
        &["Flasks applied to you have 100% increased Effect"],
    );
    let tree_data = tree(&[
        START_NODE,
        flask_node,
        Node(20, "S1", "jewel_socket", &[]),
        Node(21, "S2", "jewel_socket", &[]),
    ])?;
    let spec = Spec {
        nodes: &[2, 20, 21],
        gear: &gear,
        tree_xml: r#"<Sockets><Socket nodeId="20" itemId="1"/><Socket nodeId="21" itemId="2"/></Sockets>"#,
        ..Spec::default()
    };
    let out = calculate_build(
        &build_xml(&spec)?,
        &tree_data,
        &data()?,
        &crate::constants()?,
        crate::parser(),
    )?;
    // Merged +7 + +7 = +14 Str * 1.5 = 21 (not 10 + 10 = 20). Base Marauder Str 32 -> 53.
    assert_eq!(out.stat("Str"), 53.0);
    // Unscalable Dex on jewel and unscalable Int on flask stay at +10.
    assert_eq!(out.stat("Dex"), 24.0);
    assert_eq!(out.stat("Int"), 24.0);
    Ok(())
}

#[test]
fn stat_map_false_flag_and_negative_life_pool_with_full_mom() -> TestResult {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec {
            id: "FalseFlag",
            is_support: false,
            types: &["Spell", "Damage"],
            req: &[],
            add: &[],
            excl: &[],
            stat_key: "false_flag_stat",
            vals: [1.0, 1.0],
            mod_name: "ChaosInoculation",
            mod_type: "FLAG",
            mod_val: json!(false),
            kw_flags: 0,
            tags: json!([{"type": "GlobalEffect", "effectType": "GlobalDB"}]),
        },
    )?;
    add_skill(
        &mut bundle,
        &SkillSpec {
            id: "OverLifeAura",
            is_support: false,
            types: &["Aura", "Spell", "HasReservation"],
            req: &[],
            add: &[],
            excl: &[],
            stat_key: "base_physical_damage_reduction_rating",
            vals: [10.0, 10.0],
            mod_name: "Armour",
            mod_type: "BASE",
            mod_val: json!(10.0),
            kw_flags: 0,
            tags: json!([]),
        },
    )?;
    bundle
        .skills
        .last_mut()
        .ok_or("missing OverLifeAura")?
        .levels[0]
        .reservation
        .insert("lifeReservationPercent".to_owned(), 200.0);

    let mom_node = Node(
        2,
        "FullMoM",
        "normal",
        &[
            "100% of Damage is taken from Mana before Life",
            "+100 to maximum Mana",
        ],
    );
    let spec = Spec {
        nodes: &[2],
        groups: r#"<Skill enabled="true" mainActiveSkill="1" slot="">
            <Gem nameSpec="FalseFlag" skillId="FalseFlag" level="1" quality="0" enabled="true" count="1"/>
        </Skill>
        <Skill enabled="true" slot="">
            <Gem nameSpec="OverLifeAura" skillId="OverLifeAura" level="1" quality="0" enabled="true" count="1"/>
        </Skill>"#,
        ..Spec::default()
    };
    let out = eval_bundle(&spec, &[START_NODE, mom_node], &bundle)?;
    assert!(out.stat("Life") > 1.0);
    assert!(out.stat("PhysicalTotalHitPool").is_finite());
    assert!(out.stat("PhysicalTotalHitPool") > 0.0);
    Ok(())
}

#[test]
fn tincture_does_not_apply_as_a_flask() -> TestResult {
    let armor = |base: &str| -> Result<f64, Box<dyn std::error::Error>> {
        let gear = [Gear {
            slot: "Flask 1",
            text: item(base, &["+500 to Armour while using a Flask"]),
        }];
        let spec = Spec {
            gear: &gear,
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, &[START_NODE], &tincture_bundle()?)?.stat("Armour"))
    };
    let flask = armor("Granite Flask")?;
    let tincture = armor("Ashbark Tincture")?;
    assert!(flask > tincture + 499.0, "{flask} vs {tincture}");
    Ok(())
}

use crate::calc::buffs::tinctures::tincture_bundle;

#[test]
fn tinctures_scale_mods_in_slot_order_and_require_mana_burn() -> TestResult {
    use crate::calc::fixtures::group;

    let gear = [
        Gear {
            slot: "Flask 2",
            text: item("Prismatic Tincture", &["+80 to Armour"]).replacen("RARE", "UNIQUE", 1),
        },
        Gear {
            slot: "Flask 1",
            text: item(
                "Ashbark Tincture",
                &["Quality: +20%", "22% increased Effect", "+100 to Armour"],
            ),
        },
        Gear {
            slot: "Ring 1",
            text: item(
                "Coral Ring",
                &["+10 to Armour while you have a Tincture active"],
            ),
        },
    ];
    let measure = |nodes: &[Node], groups: &str, bundle: &_| {
        let ids: Vec<u32> = nodes.iter().skip(1).map(|node| node.0).collect();
        let spec = Spec {
            gear: &gear,
            nodes: &ids,
            groups,
            ..Spec::default()
        };
        eval_bundle(&spec, nodes, bundle).map(|out| out.stat("Armour"))
    };
    let mut bundle = tincture_bundle()?;
    let limit = Node(
        2,
        "Extra Tincture",
        "notable",
        &["You can have an additional Tincture active"],
    );
    assert_eq!(measure(&[START_NODE], "", &bundle)?, 156.0);
    assert_eq!(measure(&[START_NODE, limit], "", &bundle)?, 236.0);
    let aura = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "Determination")
        .ok_or("missing aura")?;
    aura.levels[0]
        .reservation
        .insert("manaReservationPercent".to_owned(), 100.0);
    aura.stat_sets[0].levels[0].values[0] = 0.0;
    assert_eq!(
        measure(&[START_NODE], &group(&["Determination"]), &bundle)?,
        0.0
    );
    Ok(())
}

fn gloves_bundle() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    add_determination_quality(&mut bundle, "aura_effect_+%", 2.5)?;
    bundle.bases.push(serde_json::from_value(base_json(
        "Test Gloves",
        "Gloves",
        &Value::Null,
        &Value::Null,
    ))?);
    Ok(bundle)
}

/// Armour of a build with Determination in gloves with `mod_line`, when a gem in a socket of its
/// color gains `socket_bonus` quality.
fn determination_armor(
    mod_line: &str,
    socket_bonus: u32,
) -> Result<f64, Box<dyn std::error::Error>> {
    let gear = [Gear {
        slot: "Gloves",
        text: format!(
            "Rarity: RARE\nTest Item\nTest Gloves\nSockets: R-G-B\nItem Level: 80\nImplicits: 0\n{mod_line}"
        ),
    }];
    let groups = "<Skill enabled=\"true\" slot=\"Gloves\"><Gem nameSpec=\"Determination\" \
        skillId=\"Determination\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";
    let spec = Spec {
        gear: &gear,
        groups,
        ..Spec::default()
    };
    let mut constants = crate::constants()?;
    constants.misc.matching_socket_quality_bonus = socket_bonus;
    let bundle = serde_json::from_value(serde_json::to_value(gloves_bundle()?)?)?;
    let tree = tree(&[START_NODE])?;
    Ok(calculate_build(
        &build_xml(&spec)?,
        &tree,
        &bundle,
        &constants,
        crate::parser(),
    )?
    .stat("Armour"))
}

#[test]
fn socket_color_quality_always_applies_with_the_item_flag() -> TestResult {
    // The gem has no color, so its socket never matches.
    assert_eq!(determination_armor("+10 to maximum Life", 10)?, 100.0);
    // 10% matching socket quality x 2.5% aura effect per quality.
    let flagged = "Gems Socketed always have the Quality bonus from Socket Colour";
    assert_eq!(determination_armor(flagged, 10)?, 125.0);
    // The bonus is the exported `MatchingSocketQualityBonus`.
    assert_eq!(determination_armor(flagged, 20)?, 150.0);
    Ok(())
}

/// Life of a build with a Cabalist Regalia that converts its energy shield to life.
fn converted_life(title: &str, rarity: &str) -> Result<f64, Box<dyn std::error::Error>> {
    let armor = json!({
        "armour_min": 0, "armour_max": 0, "evasion_min": 0, "evasion_max": 0,
        "energy_shield_min": 75, "energy_shield_max": 88, "ward_min": 0, "ward_max": 0,
        "block_chance": 0, "movement_penalty": 3
    });
    let mut value = serde_json::to_value(data()?)?;
    let bases = value["bases"].as_array_mut().ok_or("missing bases")?;
    bases.push(base_json(
        "Cabalist Regalia",
        "Body Armour",
        &armor,
        &Value::Null,
    ));
    let bundle: GameDataBundle = serde_json::from_value(value)?;
    let gear = [Gear {
        slot: "Body Armour",
        text: format!(
            "Rarity: {rarity}\n{title}\nCabalist Regalia\nImplicits: 0\n\
             Gain Maximum Life instead of Maximum Energy Shield from Equipped Armour Items"
        ),
    }];
    let spec = Spec {
        gear: &gear,
        ..Spec::default()
    };
    Ok(eval_bundle(&spec, &[START_NODE], &bundle)?.stat("Life"))
}

#[test]
fn the_apostate_has_no_energy_shield_to_convert() -> TestResult {
    let rare = converted_life("Test Robe", "RARE")?;
    let unique = converted_life("The Apostate", "UNIQUE")?;
    // Upstream removes the base energy shield of The Apostate (`Item.lua:2653`).
    assert!(rare > unique, "{rare} vs {unique}");
    Ok(())
}

#[test]
fn flask_duration_and_recovery_lines_stay_local_to_the_flask() -> TestResult {
    let gear = [Gear {
        slot: "Flask 1",
        text: item(
            "Granite Flask",
            &[
                "36% less Duration",
                "32% reduced Duration",
                "65% increased Amount Recovered",
            ],
        ),
    }];
    let run_with = |gear: &[Gear]| {
        run(
            &Spec {
                gear,
                skill: true,
                config: &[r#"<Input name="conditionUsingFlask" boolean="true"/>"#],
                ..Spec::default()
            },
            &[START_NODE],
        )
    };
    let with_flask = run_with(&gear)?;
    let without = run_with(&[])?;
    assert_eq!(with_flask.stat("DurationMod"), without.stat("DurationMod"));
    Ok(())
}

#[test]
fn automatic_flask_condition_does_not_scale_its_own_effect() -> TestResult {
    let gear = [Gear {
        slot: "Flask 1",
        text: item("Granite Flask", &[]),
    }];
    let custom = r#"<Input name="customMods" string="100% increased effect of flasks while using a Flask"/>"#;
    let out = run(
        &Spec {
            gear: &gear,
            config: &[custom],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert_eq!(out.stat("Armour"), 1500.0);
    Ok(())
}

#[test]
fn magic_utility_flask_effect_uses_pre_flask_conditions() -> TestResult {
    let gear = [Gear {
        slot: "Flask 1",
        text: "Rarity: MAGIC\nGranite Flask\nItem Level: 80\nImplicits: 0\n".to_owned(),
    }];
    let always = r#"<Input name="customMods" string="Magic Utility Flasks applied to you have 100% increased Effect"/>"#;
    let effect = r#"<Input name="customMods" string="100% increased effect of flasks while using a Flask"/>"#;
    let using = r#"<Input name="conditionUsingFlask" boolean="true"/>"#;
    for (config, armor) in [
        (&[always][..], 3000.0),
        (&[effect][..], 1500.0),
        (&[effect, using][..], 3000.0),
    ] {
        let out = run(
            &Spec {
                gear: &gear,
                config,
                ..Spec::default()
            },
            &[START_NODE],
        )?;
        assert_eq!(out.stat("Armour"), armor);
    }
    Ok(())
}
