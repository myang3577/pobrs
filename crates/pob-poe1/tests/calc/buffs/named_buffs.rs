//! Named buffs, reservation efficiency, and global-effect stat maps.

use pob_poe1::calc::calculate_build;
use serde_json::{Value, json};

use crate::{Node, Spec, TestResult, build_xml, data, run, tree};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_determination_quality, add_skill, assert_close, eval_bundle,
    eval_groups, mapping_entry,
};

#[test]
fn adrenaline_config_grants_movement_speed_and_physical_damage_reduction() -> TestResult {
    let spec = Spec {
        config: &[r#"<Input name="buffAdrenaline" boolean="true"/>"#],
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    assert_close(out.stat("MovementSpeedMod"), 1.25);
    assert_close(out.stat("BasePhysicalDamageReduction"), 10.0);
    Ok(())
}

#[test]
fn reservation_efficiency_of_zero_or_negative_100_does_not_divide_by_zero() -> TestResult {
    for stats in [
        &["100% reduced Reservation Efficiency of Skills"][..],
        &["100% less Reservation Efficiency of Skills"][..],
    ] {
        let node = Node(2, "ZeroEff", "normal", stats);
        let spec = Spec {
            nodes: &[2],
            groups: r#"<Skill enabled="true" slot=""><Gem nameSpec="Determination" skillId="Determination" level="1" quality="0" enabled="true" count="1"/></Skill>"#,
            ..Spec::default()
        };
        let out = run(&spec, &[START_NODE, node])?;
        assert!(out.stat("ManaUnreserved").is_finite());
        assert_eq!(out.stat("ManaReserved"), 0.0);
        assert_eq!(out.stat("ManaUnreserved"), 47.0);
    }
    Ok(())
}

#[test]
fn active_non_global_stat_map_and_support_global_effect() -> TestResult {
    let mut bundle = data()?;
    add_determination_quality(&mut bundle, "aura_effect_+%", 2.5)?;
    let mut surge = SkillSpec::support(
        "SurgeSup",
        &["Spell"],
        "support_arcane_surge_cast_speed_+%",
        [20.0, 20.0],
        "ArcaneSurgeCastSpeed",
        "MAX",
    );
    surge.tags = json!([{
        "type": "GlobalEffect",
        "effectType": "Buff",
        "effectName": "Arcane Surge",
        "unscalable": true
    }]);
    add_skill(&mut bundle, &surge)?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell(
            "PlainSpell",
            "spell_minimum_base_fire_damage",
            [100.0, 100.0],
            "FireMin",
        ),
    )?;

    let out = eval_groups(
        r#"<Skill enabled="true" mainActiveSkill="1" slot="">
            <Gem nameSpec="PlainSpell" skillId="PlainSpell" level="1" quality="0" enabled="true" count="1"/>
            <Gem nameSpec="SurgeSup" skillId="SurgeSup" level="1" quality="0" enabled="true" count="1"/>
        </Skill>
        <Skill enabled="true" slot="">
            <Gem nameSpec="Determination" skillId="Determination" level="1" quality="20" enabled="true" count="1"/>
        </Skill>"#,
        &bundle,
    )?;
    assert_eq!(out.stat("Armour"), 150.0);
    assert!((out.stat("Speed") - 1.2).abs() < 1e-6);
    Ok(())
}

#[test]
fn named_buffs_onslaught_flag_and_arcane_surge_damage() -> TestResult {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell(
            "BuffCarrier",
            "spell_minimum_base_fire_damage",
            [200.0, 200.0],
            "FireMin",
        ),
    )?;
    let carrier = bundle.skills.last_mut().ok_or("missing BuffCarrier")?;
    let ss = &mut carrier.stat_sets[0];
    ss.stat_keys.push("grant_onslaught".to_owned());
    ss.levels[0].stat_interpolation = vec![1, 1];
    ss.levels[0].values = vec![200.0, 1.0];
    let global_db = json!([{"type": "GlobalEffect", "effectType": "GlobalDB"}]);
    ss.stat_map.insert(
        "grant_onslaught".to_owned(),
        mapping_entry("Onslaught", "FLAG", &json!(true), 0, &global_db)?,
    );
    let arcane_blessing = Node(
        2,
        "Arcane Blessing",
        "notable",
        &[
            "Arcane Surge also grants 20% more Spell Damage to you",
            "90% increased Effect of Arcane Surge on you",
        ],
    );
    let spec = Spec {
        config: &[r#"<Input name="buffArcaneSurge" boolean="true"/>"#],
        nodes: &[2],
        groups: r#"<Skill enabled="true" mainActiveSkill="1" slot="">
            <Gem nameSpec="BuffCarrier" skillId="BuffCarrier" level="1" quality="0" enabled="true" count="1"/>
        </Skill>"#,
        ..Spec::default()
    };
    let out = eval_bundle(&spec, &[START_NODE, arcane_blessing], &bundle)?;
    assert!((out.stat("MovementSpeedMod") - 1.2).abs() < 1e-6);
    assert!((out.stat("Speed") - 1.58).abs() < 1e-6);
    assert!((out.stat("FireHitAverage") - 138.0).abs() < 1e-6);
    Ok(())
}

fn add_buff_skill(
    bundle: &mut pob_data_gen::game_data::GameDataBundle,
    id: &str,
    name: &str,
    not_player: bool,
) -> TestResult {
    add_skill(
        bundle,
        &SkillSpec {
            id,
            is_support: false,
            types: &["Buff", "Spell"],
            req: &[],
            add: &[],
            excl: &[],
            stat_key: "minion_only_armour_stat",
            vals: [100.0, 100.0],
            mod_name: "Armour",
            mod_type: "BASE",
            mod_val: Value::Null,
            kw_flags: 0,
            tags: json!([{"type": "GlobalEffect", "effectType": "Buff"}]),
        },
    )?;
    let skill = bundle.skills.last_mut().ok_or("missing added skill")?;
    name.clone_into(&mut skill.name);
    if not_player {
        skill.base_mods.push(serde_json::from_value(json!({
            "name": "SkillData", "mod_type": "LIST", "flags": 0, "keyword_flags": 0,
            "tags": [], "value": {"key": "buffNotPlayer", "value": true}
        }))?);
    }
    Ok(())
}

#[test]
fn buff_not_player_skill_does_not_buff_the_player() -> TestResult {
    let armour = |not_player: bool| -> Result<f64, Box<dyn std::error::Error>> {
        let mut bundle = data()?;
        add_buff_skill(&mut bundle, "MinionOnlyBuff", "MinionOnlyBuff", not_player)?;
        let groups = r#"<Skill enabled="true" mainActiveSkill="1" slot="">
            <Gem nameSpec="MinionOnlyBuff" skillId="MinionOnlyBuff" level="1" quality="0" enabled="true" count="1"/>
        </Skill>"#;
        let out = eval_groups(groups, &bundle)?;
        Ok(out.stat("Armour"))
    };
    // `buffNotPlayer` on the active skill keeps its own buff off the player.
    assert_eq!(armour(false)? - armour(true)?, 100.0);
    Ok(())
}

/// Armour from a `buffNotPlayer` buff skill when `node_stats` sit on an allocated notable.
fn armour_with_buff_not_player_skill(
    id: &str,
    node_stats: &'static [&'static str],
) -> Result<f64, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    add_buff_skill(&mut bundle, id, id, true)?;
    let groups = format!(
        r#"<Skill enabled="true" mainActiveSkill="1" slot="">
            <Gem nameSpec="{id}" skillId="{id}" level="1" quality="0" enabled="true" count="1"/>
        </Skill>"#
    );
    let nodes: &[u32] = if node_stats.is_empty() { &[] } else { &[2] };
    let spec = Spec {
        nodes,
        groups: &groups,
        ..Spec::default()
    };
    let notable = Node(2, "Mistress of Sacrifice", "notable", node_stats);
    let out = eval_bundle(&spec, &[START_NODE, notable], &bundle)?;
    Ok(out.stat("Armour"))
}

#[test]
fn offering_skills_also_affect_you_overrides_buff_not_player() -> TestResult {
    let without = armour_with_buff_not_player_skill("Bone Offering", &[])?;
    let with_mistress = armour_with_buff_not_player_skill(
        "Bone Offering",
        &["Your Offering Skills also affect you"],
    )?;
    let with_triggered = armour_with_buff_not_player_skill(
        "Bone Offering",
        &["Offering Skills Triggered this way also affect you"],
    )?;
    assert_eq!(with_mistress - without, 100.0);
    assert_eq!(with_triggered - without, 100.0);
    Ok(())
}

#[test]
fn offering_override_does_not_apply_to_other_buff_not_player_skills() -> TestResult {
    let without = armour_with_buff_not_player_skill("Convocation", &[])?;
    let with_mistress = armour_with_buff_not_player_skill(
        "Convocation",
        &["Your Offering Skills also affect you"],
    )?;
    assert_eq!(with_mistress, without);
    Ok(())
}

#[test]
fn inactive_weapon_swap_socket_groups_are_excluded() -> TestResult {
    let groups = r#"
        <Skill enabled="true" slot="Weapon 1"><Gem nameSpec="Determination" skillId="Determination" level="1" quality="0" enabled="true" count="1"/></Skill>
        <Skill enabled="true" slot="Weapon 1 Swap"><Gem nameSpec="Determination" skillId="Determination" level="2" quality="0" enabled="true" count="1"/></Skill>
    "#;
    let main_out = run(
        &Spec {
            groups,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert_eq!(main_out.stat("Armour"), 100.0);

    let mut swap_doc = build_xml(&Spec {
        groups,
        ..Spec::default()
    })?;
    swap_doc.item_sets[0].use_second_weapon_set = true;
    let swap_out = calculate_build(
        &swap_doc,
        &tree(&[START_NODE])?,
        &data()?,
        &crate::constants()?,
    )?;
    assert_eq!(swap_out.stat("Armour"), 120.0);
    Ok(())
}

#[test]
fn elusive_needs_a_source_and_scales_with_its_effect() -> TestResult {
    let elusive = |lines: &'static [&'static str]| {
        let node = Node(2, "Elusive", "notable", lines);
        let spec = Spec {
            nodes: &[2],
            config: &[r#"<Input name="buffElusive" boolean="true"/>"#],
            ..Spec::default()
        };
        run(&spec, &[START_NODE, node])
    };
    let none = elusive(&[])?;
    assert_eq!(none.stat("AvoidAllDamageFromHitsChance"), 0.0);
    let plain = elusive(&["10% chance to gain Elusive on Critical Strike"])?;
    // The buff effect starts at 100% and decays, so the average is 50%.
    assert_eq!(plain.stat("ElusiveEffectMod"), 50.0);
    assert_eq!(plain.stat("AvoidAllDamageFromHitsChance"), 7.0);
    let boosted = elusive(&[
        "10% chance to gain Elusive on Critical Strike",
        "100% increased Elusive Effect",
    ])?;
    assert_eq!(boosted.stat("ElusiveEffectMod"), 100.0);
    assert_eq!(boosted.stat("AvoidAllDamageFromHitsChance"), 15.0);
    Ok(())
}

#[test]
fn elusive_config_override_is_capped_by_the_peak_effect() -> TestResult {
    let run_with = |config: &'static [&'static str]| {
        let node = Node(
            2,
            "Elusive",
            "notable",
            &["10% chance to gain Elusive on Critical Strike"],
        );
        let spec = Spec {
            nodes: &[2],
            config,
            ..Spec::default()
        };
        run(&spec, &[START_NODE, node])
    };
    let low = run_with(&[
        r#"<Input name="buffElusive" boolean="true"/>"#,
        r#"<Input name="overrideBuffElusive" number="30"/>"#,
    ])?;
    assert_eq!(low.stat("ElusiveEffectMod"), 30.0);
    assert_eq!(low.stat("AvoidAllDamageFromHitsChance"), 4.0);
    let high = run_with(&[
        r#"<Input name="buffElusive" boolean="true"/>"#,
        r#"<Input name="overrideBuffElusive" number="400"/>"#,
    ])?;
    assert_eq!(high.stat("ElusiveEffectMod"), 100.0);
    Ok(())
}

#[test]
fn nightblade_and_skill_effects_add_to_elusive_effect() -> TestResult {
    let mut bundle = data()?;
    let mut nightblade = SkillSpec::support(
        "SupportNightblade",
        &["Spell"],
        "elusive_effect_+%",
        [40.0, 40.0],
        "ElusiveEffect",
        "MAX",
    );
    nightblade.tags =
        json!([{"type": "GlobalEffect", "effectType": "Buff", "effectName": "Nightblade"}]);
    add_skill(&mut bundle, &nightblade)?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell(
            "PlainSpell",
            "spell_minimum_base_fire_damage",
            [1.0, 1.0],
            "FireMin",
        ),
    )?;
    let run_with = |groups: &str| {
        let spec = Spec {
            nodes: &[2],
            groups,
            config: &[r#"<Input name="buffElusive" boolean="true"/>"#],
            ..Spec::default()
        };
        let node = Node(
            2,
            "Elusive",
            "notable",
            &[
                "10% chance to gain Elusive on Critical Strike",
                "Skills Supported by Nightblade have 100% increased Effect of Elusive",
            ],
        );
        eval_bundle(&spec, &[START_NODE, node], &bundle)
    };
    let gem = |id: &str| {
        format!(
            r#"<Gem nameSpec="{id}" skillId="{id}" level="1" quality="0" enabled="true" count="1"/>"#
        )
    };
    let plain = run_with(&format!(
        r#"<Skill enabled="true" mainActiveSkill="1" slot="">{}</Skill>"#,
        gem("PlainSpell")
    ))?;
    assert_eq!(plain.stat("ElusiveEffectMod"), 50.0);
    // 100 + 100 (supported skill) + 40 (maximum skill effect) increased, halved by the decay.
    let supported = run_with(&format!(
        r#"<Skill enabled="true" mainActiveSkill="1" slot="">{}{}</Skill>"#,
        gem("PlainSpell"),
        gem("SupportNightblade")
    ))?;
    assert_eq!(supported.stat("ElusiveEffectMod"), 120.0);
    Ok(())
}

#[test]
fn while_elusive_modifiers_apply_from_the_config_box_at_setup() -> TestResult {
    let life = |config: &'static [&'static str]| {
        let node = Node(
            2,
            "Elusive",
            "notable",
            &[
                "10% chance to gain Elusive on Critical Strike",
                "+100 to Armour while Elusive",
            ],
        );
        let spec = Spec {
            nodes: &[2],
            config,
            ..Spec::default()
        };
        run(&spec, &[START_NODE, node]).map(|out| out.stat("Armour"))
    };
    let off = life(&[])?;
    let on = life(&[r#"<Input name="buffElusive" boolean="true"/>"#])?;
    assert!(on > off, "{on} vs {off}");
    Ok(())
}

#[test]
fn tailwind_scales_its_action_speed_with_its_effect() -> TestResult {
    let action_speed = |lines: &'static [&'static str]| {
        let spec = Spec {
            nodes: &[2],
            config: &[r#"<Input name="buffTailwind" boolean="true"/>"#],
            ..Spec::default()
        };
        run(&spec, &[START_NODE, Node(2, "Tailwind", "notable", lines)])
            .map(|out| out.stat("ActionSpeedMod"))
    };
    assert_eq!(action_speed(&[])?, 1.08);
    assert_eq!(
        action_speed(&["25% increased Effect of Tailwind on you"])?,
        1.1
    );
    Ok(())
}
