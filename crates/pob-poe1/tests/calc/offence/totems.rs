//! Totem placement speed/time, life, defences, per-second cost, and secondary/tertiary `AoE`.

use serde_json::{Value, json};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_skill, assert_close, eval_main, spell_group,
};
use crate::{Node, Spec, TestResult, constants, data};

fn add_totem_and_aoe_stat_maps(consts: &mut pob_data_gen::constants::Poe1Constants) -> TestResult {
    let mut ally_table = vec![100.0; 100];
    ally_table[69] = 1478.0;
    consts.monster_tables.ally_life = ally_table.try_into()?;
    for (stat, key) in [
        ("active_skill_base_area_of_effect_radius", "radius"),
        (
            "active_skill_base_secondary_area_of_effect_radius",
            "radiusSecondary",
        ),
        (
            "active_skill_base_tertiary_area_of_effect_radius",
            "radiusTertiary",
        ),
        ("active_skill_area_of_effect_radius_+_final", "radiusExtra"),
    ] {
        let mod_entry = json!({
            "name": "SkillData",
            "mod_type": "LIST",
            "value": {"key": key},
            "flags": 0,
            "keyword_flags": 0,
            "tags": []
        });
        let mapping = json!({
            "mods": [mod_entry],
            "groups": [],
            "skill_flag": null,
            "base": null,
            "value": null,
            "mult": null,
            "div": null
        });
        consts
            .skill_stat_map
            .insert(stat.to_owned(), serde_json::from_value(mapping)?);
    }
    Ok(())
}

#[test]
fn totem_stats_placement_cost_and_secondary_tertiary_aoe() -> TestResult {
    let mut bundle = data()?;
    let mut consts = constants()?;
    add_totem_and_aoe_stat_maps(&mut consts)?;

    let pyre = SkillSpec {
        types: &["Spell", "Area", "Fire", "Damage", "SummonsTotem"],
        ..SkillSpec::spell("GrimBonfire", "spell_min_fire", [100.0, 100.0], "FireMin")
    };
    add_skill(&mut bundle, &pyre)?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "GrimBonfire")
        .ok_or("missing GrimBonfire")?;
    skill.cast_time = Some(1.5);
    skill.levels[0].level_requirement = 70;
    skill.levels[0].cost.insert("Mana".to_owned(), 20.0);
    skill.stat_sets[0].constant_stats = serde_json::from_value(json!([
        {"key": "active_skill_base_area_of_effect_radius", "value": 80.0},
        {"key": "active_skill_base_secondary_area_of_effect_radius", "value": 12.0},
        {"key": "active_skill_base_tertiary_area_of_effect_radius", "value": 27.0}
    ]))?;

    let node = Node(
        2,
        "TotemAndAoe",
        "notable",
        &[
            "30% increased Totem Life",
            "50% increased Totem Placement speed",
            "59% increased Area of Effect",
            "5% of Damage from Hits is taken from your nearest Totem's Life before you",
        ],
    );
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2],
            groups: &spell_group("GrimBonfire", 1),
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;

    // Base placement time 0.6s -> base speed 1/0.6; * 1.5 placement speed = 2.5/s.
    assert_close(out.stat("TotemPlacementSpeed"), 2.5);
    assert_close(out.stat("TotemPlacementTime"), 0.4);
    assert_eq!(out.stat("TotemLifeMod"), 1.3);
    assert_eq!(out.stat("TotemLife"), 1921.0);
    assert_eq!(out.stat("TotalTotemLife"), 1921.0);
    assert_eq!(out.stat("TotemActionSpeed"), 1.0);
    assert_eq!(out.stat("TotemArmour"), 0.0);
    assert_eq!(out.stat("TotemBlockChance"), 0.0);
    assert_eq!(out.stat("TotemEnergyShield"), 0.0);
    // ManaPerSecondCost uses placement speed (20 * 2.5 = 50), not cast rate (1/1.5).
    assert_close(out.stat("ManaPerSecondCost"), 50.0);

    // Secondary/tertiary AoE: mod 1.59, sqrt 1.26 -> floor(12*1.26) = 15, floor(27*1.26) = 34.
    assert_close(out.stat("AreaOfEffectModSecondary"), 1.59);
    assert_eq!(out.stat("AreaOfEffectRadiusSecondary"), 15.0);
    assert_close(out.stat("AreaOfEffectRadiusSecondaryMetres"), 1.5);
    assert_close(out.stat("AreaOfEffectModTertiary"), 1.59);
    assert_eq!(out.stat("AreaOfEffectRadiusTertiary"), 34.0);
    assert_close(out.stat("AreaOfEffectRadiusTertiaryMetres"), 3.4);
    Ok(())
}

#[test]
fn holy_flame_totem_and_ballista_use_type_multipliers() -> TestResult {
    let mut bundle = data()?;
    let mut consts = constants()?;
    add_totem_and_aoe_stat_maps(&mut consts)?;

    let holy = SkillSpec {
        types: &["Spell", "Fire", "Damage", "SummonsTotem"],
        ..SkillSpec::spell("HolyFlameTotem", "spell_min_fire", [50.0, 50.0], "FireMin")
    };
    add_skill(&mut bundle, &holy)?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "HolyFlameTotem")
        .ok_or("missing HolyFlameTotem")?;
    skill.levels[0].level_requirement = 70;

    let ballista = SkillSpec {
        id: "TestBallista",
        is_support: false,
        types: &["Attack", "RangedAttack", "SummonsTotem"],
        req: &[],
        add: &[],
        excl: &[],
        stat_key: "dummy",
        vals: [0.0, 0.0],
        mod_name: "Dummy",
        mod_type: "BASE",
        mod_val: Value::Null,
        kw_flags: 0,
        tags: Value::Array(Vec::new()),
    };
    add_skill(&mut bundle, &ballista)?;
    let b_skill = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "TestBallista")
        .ok_or("missing TestBallista")?;
    b_skill.levels[0].level_requirement = 70;
    b_skill.stat_sets[0].base_flags.push("ballista".to_owned());

    let holy_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            groups: &spell_group("HolyFlameTotem", 1),
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    // HolyFlameTotem uses totemLifeMult 1.2: floor(1478 * 1.2) = 1773.
    assert_eq!(holy_out.stat("TotemLife"), 1773.0);

    let ballista_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            groups: &spell_group("TestBallista", 1),
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    // Ballista uses BallistaPlacementTime = 0.5s -> 2.0/s base speed.
    assert_close(ballista_out.stat("TotemPlacementSpeed"), 2.0);
    assert_close(ballista_out.stat("TotemPlacementTime"), 0.5);
    assert_eq!(ballista_out.stat("TotemLife"), 1478.0);
    Ok(())
}

#[test]
fn avenging_flame_deals_a_part_of_the_life_of_the_totem() -> TestResult {
    let mut bundle = data()?;
    let mut consts = constants()?;
    add_totem_and_aoe_stat_maps(&mut consts)?;
    for id in ["GrimBonfire", "AvengingFlame"] {
        let spec = SkillSpec {
            types: &["Spell", "Fire", "Damage", "SummonsTotem"],
            ..SkillSpec::spell(id, "spell_min_fire", [0.0, 0.0], "FireMin")
        };
        add_skill(&mut bundle, &spec)?;
    }
    for skill in &mut bundle.skills {
        if skill.id == "AvengingFlame" {
            skill.base_mods = serde_json::from_value(json!([{
                "name": "SkillData", "mod_type": "LIST",
                "value": {"key": "lifeDealtAsFire", "value": 50},
                "flags": 0, "keyword_flags": 0, "tags": []
            }]))?;
        }
    }
    let gem = |id: &str| spell_group(id, 2).replace("</Skill>", "");
    let second = spell_group("AvengingFlame", 2);
    let second = second.split_once("<Gem").map_or("", |(_, rest)| rest);
    let groups = format!("{}<Gem{second}", gem("GrimBonfire"));
    let spec = Spec {
        groups: &groups,
        ..Spec::default()
    };
    let out = eval_main(&bundle, &consts, &spec, &[START_NODE])?;
    assert_close(out.stat("FireHitAverage"), out.stat("TotemLife") / 2.0);
    Ok(())
}
