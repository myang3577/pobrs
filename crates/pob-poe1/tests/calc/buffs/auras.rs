//! Auras, reservation, support gem stat maps, flasks, tattoos, and hit stages.

use crate::{Gear, Node, Spec, TestResult, item, run};

use crate::calc::fixtures::START_NODE;

const AURA_EFFECT: Node = Node(
    2,
    "Aura Effect",
    "normal",
    &["25% increased effect of non-curse auras you cast"],
);

const EFFICIENCY: Node = Node(
    3,
    "Efficiency",
    "normal",
    &["10% increased Reservation Efficiency of Skills"],
);

const FLASK_EFFECT: Node = Node(
    4,
    "Flask Effect",
    "normal",
    &["Flasks applied to you have 20% increased Effect"],
);

const STRONG: Node = Node(5, "Strong", "normal", &["+100 to Strength"]);

const GEM_LEVEL: Node = Node(
    6,
    "Gem Level",
    "normal",
    &["+1 to Level of all Spell Skill Gems"],
);

const DETERMINATION: &str = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"Determination\" \
    skillId=\"Determination\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";

const LINKED: &str = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"Determination\" \
    skillId=\"Determination\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
    <Gem nameSpec=\"TestAuraSupport\" skillId=\"TestAuraSupport\" level=\"1\" quality=\"0\" \
    enabled=\"true\" count=\"1\"/></Skill>";

const DISABLED: &str = "<Skill enabled=\"false\" slot=\"\"><Gem nameSpec=\"Determination\" \
    skillId=\"Determination\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";

fn aura_spec(groups: &'static str, nodes: &'static [u32]) -> Spec<'static> {
    Spec {
        nodes,
        groups,
        ..Spec::default()
    }
}

#[test]
fn aura_grants_armour_and_reserves_mana() -> TestResult {
    let out = run(&aura_spec(DETERMINATION, &[]), &[START_NODE])?;
    assert_eq!(out.stat("Armour"), 100.0);
    // Level 1 Marauder has 47 mana. 50 percent reserved rounds up to 24.
    assert_eq!(out.stat("ManaReserved"), 24.0);
    assert_eq!(out.stat("ManaUnreserved"), 23.0);
    assert_eq!(out.stat("LifeReserved"), 0.0);
    Ok(())
}

#[test]
fn reservation_sets_low_mana_before_buffs_read_it() -> TestResult {
    let run_line = |groups: &'static str, lines: &'static [&'static str]| {
        let node = Node(2, "Low Mana", "notable", lines);
        run(&aura_spec(groups, &[2]), &[START_NODE, node])
    };
    let onslaught = &["You have Onslaught while not on Low Mana"];
    let speed = |groups| run_line(groups, onslaught).map(|out| out.stat("MovementSpeedMod"));
    assert_eq!(speed(DISABLED)?, 1.2);
    assert_eq!(speed(DETERMINATION)?, 1.0);
    let effect = &["25% increased effect of non-curse auras from your skills while on Low Mana"];
    assert_eq!(run_line(DETERMINATION, effect)?.stat("Armour"), 125.0);
    Ok(())
}

#[test]
fn low_and_full_life_apply_before_buffs_read_them() -> TestResult {
    const CHAOS_INOCULATION: &str = "Maximum Life becomes 1, Immune to Chaos Damage";
    const BLOOD_MAGIC: &str = "Skills Reserve Life instead of Mana";
    let speed = |lines: &'static [&'static str]| {
        let node = Node(2, "Life", "notable", lines);
        run(&aura_spec(DETERMINATION, &[2]), &[START_NODE, node])
            .map(|out| out.stat("MovementSpeedMod"))
    };
    assert_eq!(speed(&["You have Onslaught while on Low Life"])?, 1.0);
    assert_eq!(
        speed(&["You have Onslaught while on Low Life", BLOOD_MAGIC])?,
        1.2
    );
    assert_eq!(speed(&["You have Onslaught while on Full Life"])?, 1.0);
    assert_eq!(
        speed(&["You have Onslaught while on Full Life", CHAOS_INOCULATION])?,
        1.2
    );
    Ok(())
}

#[test]
fn disabled_group_has_no_effect() -> TestResult {
    let out = run(&aura_spec(DISABLED, &[]), &[START_NODE])?;
    assert_eq!(out.stat("Armour"), 0.0);
    assert_eq!(out.stat("ManaUnreserved"), 47.0);
    Ok(())
}

#[test]
fn aura_skills_other_than_the_named_one_are_disabled() -> TestResult {
    let run_line = |lines: &'static [&'static str]| {
        let node = Node(2, "Sublime", "notable", lines);
        run(&aura_spec(DETERMINATION, &[2]), &[START_NODE, node])
    };
    // A disabled aura neither grants its buff nor reserves mana (`CalcActiveSkill.lua:541`).
    let disabled = run_line(&["Aura Skills other than Purity of Fire are Disabled"])?;
    assert_eq!(disabled.stat("Armour"), 0.0);
    assert_eq!(disabled.stat("ManaUnreserved"), 47.0);
    let enabled = run_line(&["Aura Skills other than Determination are Disabled"])?;
    assert_eq!(enabled.stat("Armour"), 100.0);
    Ok(())
}

#[test]
fn life_reservation_sets_low_life() -> TestResult {
    let node = Node(
        2,
        "Blood Reserve",
        "notable",
        &[
            "Skills reserve Life instead of Mana",
            "20% increased Armour while on Low Life",
        ],
    );
    let out = run(&aura_spec(DETERMINATION, &[2]), &[START_NODE, node])?;
    // Half of life is reserved, which is at the 50% low life threshold (`CalcPerform.lua:584`).
    assert!(out.stat("LifeUnreservedPercent") <= 50.0);
    assert_eq!(out.stat("Armour"), 120.0);
    Ok(())
}

fn herald_of_purity_bundle()
-> Result<pob_data_gen::game_data::GameDataBundle, Box<dyn std::error::Error>> {
    use crate::calc::fixtures::{SkillSpec, with_skills};

    with_skills(&[SkillSpec {
        types: &["Spell", "Herald", "CreatesSentinelMinion"],
        ..SkillSpec::spell(
            "HeraldOfPurity",
            "base_number_of_champions_of_light_allowed",
            [4.0, 4.0],
            "ActiveSentinelOfPurityLimit",
        )
    }])
}

#[test]
fn enabled_herald_of_purity_reports_its_sentinel_limit() -> TestResult {
    use crate::calc::fixtures::{eval, group};

    let bundle = herald_of_purity_bundle()?;
    let enabled = group(&["HeraldOfPurity"]);
    let disabled = enabled.replacen("enabled=\"true\"", "enabled=\"false\"", 1);
    let key = "ActiveSentinelOfPurityLimit";
    assert_eq!(eval(&bundle, &enabled, &[START_NODE], &[])?.stat(key), 4.0);
    assert!(
        !eval(&bundle, &disabled, &[START_NODE], &[])?
            .stats
            .contains_key(key)
    );
    Ok(())
}

#[test]
fn sentinel_limit_scales_with_inc_more_and_feeds_per_stat() -> TestResult {
    use crate::calc::fixtures::{eval, group};

    let bundle = herald_of_purity_bundle()?;
    let enabled = group(&["HeraldOfPurity"]);
    // 4 base * (1 + 50% INC) * 2.0 MORE = 12 sentinels; +10 Armour per sentinel = +120 Armour.
    let node = Node(
        2,
        "Purity Scaling",
        "notable",
        &[
            "50% increased Maximum number of Sentinels of Purity",
            "100% more Maximum number of Sentinels of Purity",
            "+10 to Armour per Summoned Sentinel of Purity",
        ],
    );
    let out = eval(&bundle, &enabled, &[START_NODE, node], &[])?;
    assert_eq!(out.stat("ActiveSentinelOfPurityLimit"), 12.0);
    assert_eq!(out.stat("Armour"), 120.0);
    Ok(())
}

#[test]
fn aura_effect_scales_buff() -> TestResult {
    let out = run(&aura_spec(DETERMINATION, &[2]), &[START_NODE, AURA_EFFECT])?;
    assert_eq!(out.stat("Armour"), 125.0);
    Ok(())
}

#[test]
fn aura_effect_can_scale_with_the_auras_mana_reservation() -> TestResult {
    let node = Node(
        2,
        "Supreme Ego",
        "keystone",
        &["Aura Skills have 1% more Aura Effect per 2% of maximum Mana they Reserve"],
    );
    let out = run(&aura_spec(DETERMINATION, &[2]), &[START_NODE, node])?;
    assert_eq!(out.stat("Armour"), 125.0);
    Ok(())
}

#[test]
fn skill_data_reservation_overrides_the_gem_level_even_with_zero() -> TestResult {
    let mut bundle = crate::data()?;
    let support = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == "TestAuraSupport")
        .ok_or("missing support")?;
    support
        .base_mods
        .push(serde_json::from_value(serde_json::json!({
            "flags": 0, "keyword_flags": 0, "mod_type": "LIST", "name": "SkillData", "tags": [],
            "value": {"key": "manaReservationPercent", "value": 0}
        }))?);
    let out = crate::calc::fixtures::eval_bundle(&aura_spec(LINKED, &[]), &[START_NODE], &bundle)?;
    // Eternal Blessing works like this: the support removes the reservation of the aura.
    assert_eq!(out.stat("ManaReserved"), 0.0);
    // The support increases the 100 Armour of the aura by 50 percent.
    assert_eq!(out.stat("Armour"), 150.0);
    Ok(())
}

#[test]
fn reservation_efficiency_lowers_reservation() -> TestResult {
    let out = run(&aura_spec(DETERMINATION, &[3]), &[START_NODE, EFFICIENCY])?;
    // 50 percent / 1.10 rounds to 45.45 percent, which is 22 of 47 mana.
    assert_eq!(out.stat("ManaReserved"), 22.0);
    Ok(())
}

#[test]
fn support_gem_stat_map_scales_aura() -> TestResult {
    let out = run(&aura_spec(LINKED, &[]), &[START_NODE])?;
    assert_eq!(out.stat("Armour"), 150.0);
    assert_eq!(out.stat("ManaReserved"), 31.0);
    Ok(())
}

#[test]
fn gem_level_bonus_raises_aura_level() -> TestResult {
    let out = run(&aura_spec(DETERMINATION, &[6]), &[START_NODE, GEM_LEVEL])?;
    assert_eq!(out.stat("Armour"), 120.0);
    Ok(())
}

fn flask_spec(nodes: &'static [u32]) -> Spec<'static> {
    Spec {
        gear: Vec::leak(vec![Gear {
            slot: "Flask 1",
            text: item("Granite Flask", &[]),
        }]),
        nodes,
        ..Spec::default()
    }
}

#[test]
fn active_utility_flask_adds_its_buff() -> TestResult {
    let out = run(&flask_spec(&[]), &[START_NODE])?;
    assert_eq!(out.stat("Armour"), 1500.0);
    Ok(())
}

#[test]
fn flask_effect_scales_flask_buff() -> TestResult {
    let out = run(&flask_spec(&[4]), &[START_NODE, FLASK_EFFECT])?;
    assert_eq!(out.stat("Armour"), 1800.0);
    Ok(())
}

#[test]
fn flask_effect_keeps_two_places_of_life_regen_percent() -> TestResult {
    let spec = Spec {
        gear: &[Gear {
            slot: "Flask 1",
            text: item(
                "Granite Flask",
                &["Regenerate 3% of Life per second during Effect"],
            ),
        }],
        nodes: &[4],
        ..Spec::default()
    };
    // 3 * 1.2 keeps its fraction because `LifeRegenPercent` is high precision (`Data.lua:443`).
    let out = run(&spec, &[START_NODE, FLASK_EFFECT])?;
    assert!((out.stat("LifeRegenPercent") - 3.6).abs() < 1e-9);
    Ok(())
}

#[test]
fn tattoo_override_replaces_node_text() -> TestResult {
    let spec = Spec {
        nodes: &[5],
        tree_xml: "<Overrides><Override dn=\"Tattoo\" nodeId=\"5\">+50 to Strength</Override>\
                   </Overrides>",
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE, STRONG])?;
    assert_eq!(out.stat("Str"), 82.0);
    Ok(())
}

fn vest(base: &'static str) -> Spec<'static> {
    Spec {
        gear: Vec::leak(vec![Gear {
            slot: "Body Armour",
            text: item(base, &[]),
        }]),
        ..Spec::default()
    }
}

#[test]
fn armour_gives_physical_damage_reduction_against_default_enemy() -> TestResult {
    let spec = Spec {
        config: &[r#"<Input name="enemyIsBoss" string="Pinnacle"/>"#],
        ..vest("Plate Vest")
    };
    let out = run(&spec, &[START_NODE])?;
    // Enemy hit: round(100 * 1.5 * 8 / 4.4) = 273. Armour 100 gives round(100 / 1465 * 100) = 7.
    assert_eq!(out.stat("PhysicalDamageReduction"), 7.0);
    Ok(())
}

#[test]
fn maximum_hit_taken_uses_life_pool_and_resistance() -> TestResult {
    let out = run(&Spec::default(), &[START_NODE])?;
    // 66 life, resistance penalty of -60 percent: 66 / 1.6 rounds to 41.
    assert_eq!(out.stat("FireMaximumHitTaken"), 41.0);
    assert_eq!(out.stat("ChaosMaximumHitTaken"), 41.0);
    Ok(())
}

#[test]
fn evade_chance_uses_enemy_accuracy() -> TestResult {
    let out = run(&vest("Shagreen Vest"), &[START_NODE])?;
    // 117 evasion (100 base + 15, +2 percent) against 10 accuracy: hit chance 46.
    assert_eq!(out.stat("MeleeEvadeChance"), 54.0);
    assert_eq!(out.stat("ProjectileEvadeChance"), 54.0);
    Ok(())
}

#[test]
fn warcry_global_effect_scales_by_power_buff_effect_and_uptime() -> TestResult {
    use serde_json::{Value, json};

    use crate::calc::fixtures::{SkillSpec, add_skill, assert_close, eval_bundle, spell_group};

    let mut bundle = crate::data()?;
    let warcry = SkillSpec {
        id: "EnduringCry",
        is_support: false,
        types: &["Buff", "Duration", "Warcry", "Cooldown"],
        req: &[],
        add: &[],
        excl: &[],
        stat_key: "enduring_regen",
        vals: [2.0, 2.0],
        mod_name: "LifeRegenPercent",
        mod_type: "BASE",
        mod_val: Value::Null,
        kw_flags: 0,
        tags: json!([{"type": "GlobalEffect", "effectType": "Warcry", "div": 5, "limit": 25}]),
    };
    add_skill(&mut bundle, &warcry)?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "EnduringCry")
        .ok_or("missing warcry")?;
    skill.name = "Enduring Cry".to_owned();
    skill.levels[0].cooldown = Some(8.0);
    skill.base_mods = serde_json::from_value(json!([{
        "name": "SkillData", "mod_type": "LIST",
        "value": {"key": "duration", "value": 4.0},
        "flags": 0, "keyword_flags": 0, "tags": []
    }]))?;

    let buff_effect = Node(
        7,
        "WarcryBuff",
        "notable",
        &[
            "30% increased Warcry Buff Effect",
            "Warcries have infinite Power",
        ],
    );
    let groups = spell_group("EnduringCry", 1);
    let nodes = [START_NODE, buff_effect];

    // Infinite power caps at limit 25 -> floor(25 / 5) = 5; uptime = 4 / 8 = 0.5;
    // 2% * 5 * 1.30 * 0.5 = 6.5%.
    let avg = eval_bundle(
        &Spec {
            nodes: &[7],
            groups: &groups,
            ..Spec::default()
        },
        &nodes,
        &bundle,
    )?;
    assert_close(avg.stat("LifeRegenPercent"), 6.5);

    // With warcryMode="MAX", uptime is 1.0 -> 2% * 5 * 1.30 = 13.0%.
    let max_hit = eval_bundle(
        &Spec {
            nodes: &[7],
            groups: &groups,
            config: &[r#"<Input name="warcryMode" string="MAX"/>"#],
            ..Spec::default()
        },
        &nodes,
        &bundle,
    )?;
    assert_close(max_hit.stat("LifeRegenPercent"), 13.0);
    Ok(())
}

#[test]
fn forced_mana_reservation_ignores_efficiency_and_blood_magic() -> TestResult {
    use serde_json::{Value, json};

    use crate::calc::fixtures::{SkillSpec, add_skill, eval_bundle, spell_group};

    let mut bundle = crate::data()?;
    let skill_spec = SkillSpec {
        id: "ForcedReserve",
        is_support: false,
        types: &["Buff", "HasReservation", "Spell"],
        req: &[],
        add: &[],
        excl: &[],
        stat_key: "forced_reserve_pct",
        vals: [30.0, 30.0],
        mod_name: "SkillData",
        mod_type: "LIST",
        mod_val: json!({"key": "ManaReservationPercentForced"}),
        kw_flags: 0,
        tags: Value::Array(Vec::new()),
    };
    add_skill(&mut bundle, &skill_spec)?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "ForcedReserve")
        .ok_or("missing skill")?;
    skill.levels[0]
        .reservation
        .insert("manaReservationPercent".to_owned(), 30.0);
    skill.base_mods = serde_json::from_value(json!([{
        "name": "SkillData", "mod_type": "LIST",
        "value": {"key": "requiresManaReservation", "value": true},
        "flags": 0, "keyword_flags": 0, "tags": []
    }]))?;

    let eff = Node(
        2,
        "Efficiency",
        "notable",
        &[
            "+1000 to maximum Mana",
            "100% increased Mana Reservation Efficiency of Skills",
            "Removes all mana. Spend Life instead of Mana for Skills",
        ],
    );
    let groups = spell_group("ForcedReserve", 1);
    let out = eval_bundle(
        &Spec {
            nodes: &[2],
            groups: &groups,
            ..Spec::default()
        },
        &[START_NODE, eff],
        &bundle,
    )?;
    // Blood Magic removes mana, so check the forced reservation without Blood Magic too.
    assert_eq!(out.stat("LifeReserved"), 0.0);

    let eff_only = Node(
        2,
        "EfficiencyOnly",
        "notable",
        &[
            "+1000 to maximum Mana",
            "100% increased Mana Reservation Efficiency of Skills",
        ],
    );
    let out = eval_bundle(
        &Spec {
            nodes: &[2],
            groups: &groups,
            ..Spec::default()
        },
        &[START_NODE, eff_only],
        &bundle,
    )?;
    let mana = out.stat("Mana");
    assert_eq!(out.stat("ManaReserved"), (mana * 0.30).ceil());
    assert_eq!(out.stat("ManaUnreserved"), mana - (mana * 0.30).ceil());
    Ok(())
}
