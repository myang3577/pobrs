//! Regression tests for `rev-phase4-wave3` `PoE` 1 flask, jewel, `stat_map`, and pool fixes
//! (`F11`, `F16`, `F17`).

use pob_poe1::calc::calculate_build_with_constants;
use serde_json::json;

use super::wave3_buffs::{SkillSpec, add_skill, eval_bundle};
use crate::{Gear, Node, START, Spec, TestResult, build_xml, data, item, run, tree};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);

#[test]
fn f11_flasks_apply_after_custom_mods_weapon_conditions_and_config() -> TestResult {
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
    // 1500 * (1 + 0.20 + 0.30) = 2250 Armour.
    assert_eq!(out.stat("Armour"), 2250.0);

    // Explicit conditionUsingFlask = false keeps UsingFlask disabled despite active flask.
    let disabled_flask = Spec {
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
    let no_cond = run(&disabled_flask, &[START_NODE])?;
    assert_eq!(no_cond.stat("FireResist"), -60.0 + 25.0);
    Ok(())
}

#[test]
fn f16_unscalable_tag_and_corrupted_magic_jewel_mod_merge() -> TestResult {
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
    let out = calculate_build_with_constants(&build_xml(&spec)?, &tree_data, &data()?, None)?;
    // Merged +7 + +7 = +14 Str * 1.5 = 21 (not 10 + 10 = 20). Base Marauder Str 32 -> 53.
    assert_eq!(out.stat("Str"), 53.0);
    // Unscalable Dex on jewel and unscalable Int on flask stay at +10.
    assert_eq!(out.stat("Dex"), 24.0);
    assert_eq!(out.stat("Int"), 24.0);
    Ok(())
}

#[test]
fn f17_stat_map_false_flag_and_negative_life_pool_with_full_mom() -> TestResult {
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
    let out = eval_bundle(&spec, &[START_NODE, mom_node], &bundle, true)?;
    assert!(out.stat("Life") > 1.0);
    assert!(out.stat("PhysicalTotalHitPool").is_finite());
    assert!(out.stat("PhysicalTotalHitPool") > 0.0);
    Ok(())
}
