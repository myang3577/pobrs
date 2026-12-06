//! Integration tests for masteries, per-skill `stat_map`, gem quality, `customMods`,
//! negative evasion, and `PoE` 1 oracle-diagnosed mechanics.

use pob_core::build_xml::NodeOverride;
use pob_data_gen::constants::SkillStatMapping;
use pob_data_gen::game_data::QualityStatDef;
use pob_poe1::calc::calculate_build_with_constants;
use serde_json::json;

use crate::{
    Gear, Node, Spec, TestResult, build_xml, constants, data, item, run, run_with_constants, tree,
};

use crate::calc::fixtures::START_NODE;

fn stat_mapping(
    name: &str,
    mod_type: &str,
    tags: &serde_json::Value,
) -> serde_json::Result<SkillStatMapping> {
    serde_json::from_value(json!({
        "mods": [{
            "name": name,
            "mod_type": mod_type,
            "value": null,
            "flags": 0,
            "keyword_flags": 0,
            "tags": tags
        }],
        "groups": [],
        "div": null,
        "mult": null,
        "value": null,
        "base": null,
        "skill_flag": null
    }))
}

#[test]
fn allocated_mastery_effects_apply_and_unallocated_do_not() -> TestResult {
    let mastery = Node(10, "Life Mastery", "mastery", &[]);
    let mut tree_data = tree(&[START_NODE, mastery])?;
    tree_data.nodes[1].mastery_effect_ids = vec![101, 102];
    tree_data
        .mastery_effects
        .insert(101, vec!["+50 to maximum Life".to_owned()]);
    tree_data
        .mastery_effects
        .insert(102, vec!["+999 to maximum Mana".to_owned()]);

    let plain = run(&Spec::default(), &[START_NODE])?;
    let mut active_doc = build_xml(&Spec {
        nodes: &[10],
        ..Spec::default()
    })?;
    active_doc.specs[0].mastery_effects = vec![(10, 101)];
    let mut unalloc_doc = build_xml(&Spec::default())?;
    unalloc_doc.specs[0].mastery_effects = vec![(10, 102)];
    let out_active = calculate_build_with_constants(&active_doc, &tree_data, &data()?, None)?;
    let out_unalloc = calculate_build_with_constants(&unalloc_doc, &tree_data, &data()?, None)?;
    assert_eq!(out_active.stat("Life"), plain.stat("Life") + 50.0);
    assert_eq!(out_unalloc.stat("Mana"), plain.stat("Mana"));
    Ok(())
}

/// A tree of `nodes` where every mastery node offers effect 101 (`+50 to maximum Life`).
fn life_mastery_tree(
    nodes: &[Node],
) -> Result<pob_data_gen::tree::PassiveTreeData, Box<dyn std::error::Error>> {
    let mut tree_data = tree(nodes)?;
    for (node, spec) in tree_data.nodes.iter_mut().zip(nodes) {
        if spec.2 == "mastery" {
            node.mastery_effect_ids = vec![101];
        }
    }
    tree_data
        .mastery_effects
        .insert(101, vec!["+50 to maximum Life".to_owned()]);
    Ok(tree_data)
}

#[test]
fn overridden_mastery_nodes_drop_their_selected_effect() -> TestResult {
    let tree_data = life_mastery_tree(&[START_NODE, Node(10, "Life Mastery", "mastery", &[])])?;
    let plain = run(&Spec::default(), &[START_NODE])?;
    let mut doc = build_xml(&Spec {
        nodes: &[10],
        ..Spec::default()
    })?;
    doc.specs[0].mastery_effects = vec![(10, 101)];
    doc.specs[0].overrides = vec![NodeOverride {
        node_id: 10,
        name: Some("Runegraft of Treachery".to_owned()),
        icon: None,
        active_effect_image: None,
        lines: vec!["+7 to maximum Mana".to_owned()],
    }];
    let out = calculate_build_with_constants(&doc, &tree_data, &data()?, None)?;
    assert_eq!(out.stat("Life"), plain.stat("Life"));
    assert!(out.stat("Mana") > plain.stat("Mana"));
    Ok(())
}

#[test]
fn a_runegraft_on_a_mastery_counts_as_its_own_mastery_type() -> TestResult {
    let nodes = [
        START_NODE,
        Node(10, "Life Mastery", "mastery", &[]),
        Node(11, "Life Mastery", "mastery", &[]),
        Node(
            12,
            "Polymath",
            "notable",
            &["+10 to maximum Mana for each different type of Mastery you have Allocated"],
        ),
    ];
    let tree_data = life_mastery_tree(&nodes)?;
    let plain = run(&Spec::default(), &[START_NODE])?;
    let mut doc = build_xml(&Spec {
        nodes: &[10, 11, 12],
        ..Spec::default()
    })?;
    doc.specs[0].mastery_effects = vec![(10, 101), (11, 101)];
    doc.specs[0].overrides = vec![NodeOverride {
        node_id: 10,
        name: Some("Runegraft of the Warp".to_owned()),
        icon: None,
        active_effect_image: None,
        lines: vec!["Buffs on you expire 30% slower".to_owned()],
    }];
    let out = calculate_build_with_constants(&doc, &tree_data, &data()?, None)?;
    // `Life Mastery` and `Runegraft Mastery` are two types.
    assert_eq!(out.stat("Mana"), plain.stat("Mana") + 20.0);
    Ok(())
}

#[test]
fn per_skill_stat_map_overrides_global_and_drives_buffs_and_supports() -> TestResult {
    let mut bundle = data()?;
    // Override `support_more_damage` on Brutality locally to grant 50% MORE instead of 30%.
    let brutality = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "Brutality")
        .ok_or("missing Brutality")?;
    brutality.stat_sets[0].stat_map.insert(
        "support_more_damage".to_owned(),
        stat_mapping("Damage", "MORE", &json!([]))?,
    );
    brutality.stat_sets[0].levels[0].values = vec![50.0];

    // Give Determination a per-skill `stat_map` entry with `GlobalEffect` (works even without
    // global constants).
    let det = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "Determination")
        .ok_or("missing Determination")?;
    det.stat_sets[0].stat_map.insert(
        "base_physical_damage_reduction_rating".to_owned(),
        stat_mapping(
            "Armour",
            "BASE",
            &json!([{"type": "GlobalEffect", "effectType": "Aura"}]),
        )?,
    );

    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0"]),
    }];
    let spec = Spec {
        gear: &gear,
        skill: true,
        gems: r#"<Gem nameSpec="Brutality" level="1" quality="0" enabled="true" count="1"/>"#,
        groups: r#"<Skill enabled="true" slot=""><Gem nameSpec="Determination" skillId="Determination" level="1" quality="0" enabled="true" count="1"/></Skill>"#,
        ..Spec::default()
    };
    let out = calculate_build_with_constants(
        &build_xml(&spec)?,
        &tree(&[START_NODE])?,
        &bundle,
        Some(&constants()?),
    )?;
    assert_eq!(out.stat("Armour"), 100.0);
    // 16 base physical hit * 1.50 (overridden Brutality) = 24.
    assert_eq!(out.stat("PhysicalHitAverage"), 24.0);
    Ok(())
}

#[test]
fn gem_quality_stats_truncate_toward_zero_and_scale_skill() -> TestResult {
    let mut bundle = data()?;
    let det = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "Determination")
        .ok_or("missing Determination")?;
    det.quality_stats.push(QualityStatDef {
        stat: "base_physical_damage_reduction_rating".to_owned(),
        per_quality: 1.5,
        stat_set_indexes: Vec::new(),
    });
    let spec = Spec {
        groups: r#"<Skill enabled="true" slot=""><Gem nameSpec="Determination" skillId="Determination" level="1" quality="21" enabled="true" count="1"/></Skill>"#,
        ..Spec::default()
    };
    let out =
        calculate_build_with_constants(&build_xml(&spec)?, &tree(&[START_NODE])?, &bundle, None)?;
    // 100 base + trunc(1.5 * 21) = 100 + 31 = 131 Armour.
    assert_eq!(out.stat("Armour"), 131.0);
    Ok(())
}

#[test]
fn config_custom_mods_parses_with_escapes_and_skips_comments() -> TestResult {
    let cfg = r#"<Input name="customMods" string="^7+40 to Strength&#10;# ignored comment&#10;// another comment&#10;^xFF0000+25% to Fire Resistance&#10;unparsable line here"/>"#;
    let plain = run(&Spec::default(), &[START_NODE])?;
    let out = run(
        &Spec {
            config: &[cfg],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert_eq!(out.stat("Str"), plain.stat("Str") + 40.0);
    assert_eq!(out.stat("FireResist"), plain.stat("FireResist") + 25.0);
    Ok(())
}

#[test]
fn overwhelm_negative_evasion_aura_dedup_and_flask_scaling() -> TestResult {
    // 1. EnemyPhysicalOverwhelm reduces PhysicalDamageReduction, and negative evasion does not NaN.
    let gear = [Gear {
        slot: "Body Armour",
        text: item("Plate Vest", &[]),
    }];
    let evade_out = run_with_constants(
        &Spec {
            gear: &gear,
            config: &[r#"<Input name="customMods" string="200% reduced Evasion Rating"/>"#],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert!(!evade_out.stat("MeleeEvadeChance").is_nan());
    assert!(!evade_out.stat("ProjectileEvadeChance").is_nan());

    let plain_pdr = run_with_constants(
        &Spec {
            gear: &gear,
            ..Spec::default()
        },
        &[START_NODE],
    )?
    .stat("PhysicalDamageReduction");
    let overwhelm_pdr = run_with_constants(
        &Spec {
            gear: &gear,
            config: &[r#"<Input name="enemyPhysicalOverwhelm" number="5"/>"#],
            ..Spec::default()
        },
        &[START_NODE],
    )?
    .stat("PhysicalDamageReduction");
    assert!(overwhelm_pdr < plain_pdr);

    // 2. SkillAuraEffectOnSelf scales aura and duplicate active auras deduplicate.
    let skill_aura = Node(
        3,
        "AuraOnSelf",
        "normal",
        &["Auras from your Skills have 50% increased Effect on you"],
    );
    let dup_auras = Spec {
        nodes: &[3],
        groups: r#"<Skill enabled="true" slot=""><Gem nameSpec="Determination" skillId="Determination" level="1" quality="0" enabled="true" count="1"/><Gem nameSpec="Determination" skillId="Determination" level="2" quality="0" enabled="true" count="1"/></Skill>"#,
        ..Spec::default()
    };
    let out = run_with_constants(&dup_auras, &[START_NODE, skill_aura])?;
    // Level 2 Determination (120) wins over level 1 (100); 120 * 1.5 = 180 (not 150 + 180).
    assert_eq!(out.stat("Armour"), 180.0);

    // 3. Flask item mods scale by FlaskEffect + LocalEffect and duplicate flasks deduplicate.
    let flasks = [
        Gear {
            slot: "Flask 1",
            text: item(
                "Granite Flask",
                &["50% increased effect", "+20% to Fire Resistance"],
            ),
        },
        Gear {
            slot: "Flask 2",
            text: item(
                "Granite Flask",
                &["50% increased effect", "+30% to Fire Resistance"],
            ),
        },
    ];
    let flask_out = run(
        &Spec {
            gear: &flasks,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    // Two Granite Flasks share buff (+1500 * 1.5 = 2250 once) and FireResist mod (keeps higher
    // 30 * 1.5 = 45).
    assert_eq!(flask_out.stat("Armour"), 2250.0);
    assert_eq!(flask_out.stat("FireResist"), -60.0 + 45.0);
    Ok(())
}

#[test]
fn chieftain_res_conversion_and_melding_and_adorned() -> TestResult {
    let chieftain = Node(
        20,
        "Tasalio and Valako",
        "notable",
        &[
            "Modifiers to Fire Resistance also apply to Cold and Lightning Resistances at 50% of their Value",
            "Modifiers to Maximum Fire Resistance also apply to Maximum Cold and Lightning Resistances",
        ],
    );
    let gear = [
        Gear {
            slot: "Ring 1",
            text: item(
                "Buckler",
                &[
                    "+100% to Fire Resistance",
                    "+5% to maximum Fire Resistance",
                ],
            ),
        },
        Gear {
            slot: "Jewel 30",
            text: "Rarity: UNIQUE\nThe Adorned\nCrimson Jewel\n100% increased Effect of Jewel Socket Passive Skills containing Corrupted Magic Jewels".to_owned(),
        },
        Gear {
            slot: "Jewel 31",
            text: "Rarity: MAGIC\nSapphire Jewel\n+10 to Strength\nCorrupted".to_owned(),
        },
    ];
    let tree_data = tree(&[
        START_NODE,
        chieftain,
        Node(30, "Socket 1", "jewel_socket", &[]),
        Node(31, "Socket 2", "jewel_socket", &[]),
    ])?;
    let spec = Spec {
        nodes: &[20, 30, 31],
        gear: &gear,
        tree_xml: r#"<Sockets><Socket nodeId="30" itemId="2"/><Socket nodeId="31" itemId="3"/></Sockets>"#,
        config: &[
            r#"<Input name="customMods" string="Elemental Resistances have Maximum equal to Highest Maximum Elemental Resistance"/>"#,
        ],
        ..Spec::default()
    };
    let out = calculate_build_with_constants(&build_xml(&spec)?, &tree_data, &data()?, None)?;
    // Base -60 + 50% of +100 FireRes = -10 Cold/Lightning Res.
    assert_eq!(out.stat("ColdResist"), -10.0);
    assert_eq!(out.stat("LightningResist"), -10.0);
    // Max FireRes 80 -> converted to Cold/Lightning 80 -> Melding sets all three to 80.
    assert_eq!(out.stat("ColdResistMax"), 80.0);
    assert_eq!(out.stat("LightningResistMax"), 80.0);
    // Marauder 32 Str + Corrupted Magic Jewel 10 * 2.0 (The Adorned 100%) = 52 Str.
    assert_eq!(out.stat("Str"), 52.0);
    Ok(())
}

#[test]
fn mom_total_pool_applies_to_life_before_adding_energy_shield() -> TestResult {
    let node = Node(
        40,
        "MoM Test",
        "notable",
        &[
            "+34 to maximum Life",
            "+1000 to maximum Energy Shield",
            "+1000 to maximum Mana",
            "40% of Damage is taken from Mana before Life",
        ],
    );
    let config = [
        r#"<Input name="enemyFireDamage" number="100"/>"#,
        r#"<Input name="enemyCritChance" number="0"/>"#,
    ];
    let out = run_with_constants(
        &Spec {
            nodes: &[40],
            config: &config,
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    // MoM applies only to 100 Life (100 + floor(66.6667) = 166), then 1010 ES is added.
    // With -60% FireResist, taken per hit is 160 (Fire damages ES before Life + MoM).
    assert_eq!(out.stat("Life"), 100.0);
    assert_eq!(out.stat("EnergyShield"), 1010.0);
    let expected_pool = 100.0 + (100.0_f64 / 0.6 - 100.0).floor() + 1010.0;
    let hit_chance = 1.0 - out.stat("ConfiguredNotHitChance") / 100.0;
    let expected_ehp = (expected_pool / 160.0) / hit_chance * 100.0;
    let got = out.stat("TotalEHP");
    assert!(
        (got - expected_ehp).abs() < 1e-6,
        "TotalEHP got={got} expected={expected_ehp} FireMaxHit={} LifeRec={}",
        out.stat("FireMaximumHitTaken"),
        out.stat("LifeRecoverable"),
    );
    Ok(())
}

#[test]
fn zero_accuracy_against_zero_evasion_does_not_nan() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0"]),
    }];
    let node = Node(
        41,
        "Zero Accuracy",
        "normal",
        &["100% less Accuracy Rating"],
    );
    let out = run_with_constants(
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[41],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    assert_eq!(out.stat("Accuracy"), 0.0);
    assert!(!out.stat("AccuracyHitChance").is_nan());
    assert_eq!(out.stat("AccuracyHitChance"), 5.0);
    Ok(())
}

#[test]
fn pantheon_souls_apply_from_config() -> TestResult {
    let lunaris = ["<Input string=\"Lunaris\" name=\"pantheonMajorGod\"/>"];
    let none = ["<Input string=\"None\" name=\"pantheonMajorGod\"/>"];
    let with = |config: &[&str]| {
        run(
            &Spec {
                config,
                ..Spec::default()
            },
            &[START_NODE],
        )
    };
    assert_eq!(with(&lunaris)?.stat("AvoidProjectilesChance"), 10.0);
    assert_eq!(with(&none)?.stat("AvoidProjectilesChance"), 0.0);
    Ok(())
}

fn weapon_speed(slots: &[(&'static str, &[&str])]) -> Result<f64, Box<dyn std::error::Error>> {
    let gear: Vec<Gear> = slots
        .iter()
        .map(|(slot, lines)| Gear {
            slot,
            text: item("Rusted Sword", lines),
        })
        .collect();
    let spec = Spec {
        gear: &gear,
        skill: true,
        ..Spec::default()
    };
    Ok(run_with_constants(&spec, &[START_NODE])?.stat("Speed"))
}

#[test]
fn alternate_quality_attack_speed_scales_with_item_quality() -> TestResult {
    let plain = weapon_speed(&[("Weapon 1", &["Quality: 20"])])?;
    let lines = ["Quality: 20", "1% increased Attack Speed per 8% Quality"];
    let boosted = weapon_speed(&[("Weapon 1", &lines)])?;
    assert!((boosted / plain - 1.02).abs() < 0.001, "{plain} {boosted}");
    Ok(())
}

#[test]
fn dual_wielded_attacks_use_the_harmonic_mean_of_both_speeds() -> TestResult {
    let fast: &[&str] = &["20% increased Attack Speed"];
    let slow = weapon_speed(&[("Weapon 1", &[])])?;
    let quick = weapon_speed(&[("Weapon 1", fast)])?;
    let dual = weapon_speed(&[("Weapon 1", &[]), ("Weapon 2", fast)])?;
    // Dual wielding grants 10% more attack speed to both passes.
    let expected = 1.1 * 2.0 / (1.0 / slow + 1.0 / quick);
    assert!((dual - expected).abs() < 0.01, "{dual} vs {expected}");
    Ok(())
}
