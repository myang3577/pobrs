//! Debuffs: enemy damage taken, stack counts, and aura debuffs.

use pob_data_gen::game_data::GameDataBundle;
use serde_json::{Value, json};

use crate::{Gear, Node, Spec, TestResult, data, item, run};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_skill, assert_close, assert_ratio, eval_bundle, eval_groups,
    spell_group,
};

#[test]
fn enemy_consecrated_ground_scales_tree_and_active_flask_damage_taken() -> TestResult {
    let node = Node(
        2,
        "Consecrated Ground",
        "notable",
        &[
            "Consecrated Ground you create applies 15% increased Damage taken to Enemies",
            "25% increased Effect of Consecrated Ground you create",
        ],
    );
    let gear = [
        Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &["Quality: 0"]),
        },
        Gear {
            slot: "Flask 1",
            text: item(
                "Granite Flask",
                &[
                    "Consecrated Ground created during Effect applies 10% increased Damage taken to Enemies",
                ],
            ),
        },
    ];
    let ground = r#"<Input name="conditionEnemyOnConsecratedGround" boolean="true"/>"#;
    let spec = Spec {
        nodes: &[2],
        skill: true,
        gear: &gear,
        ..Spec::default()
    };
    let nodes = &[START_NODE, node];
    let baseline = run(&spec, nodes)?.stat("MainHand.PhysicalHitAverage");
    let spec = Spec {
        config: &[ground],
        ..spec
    };
    let active = run(&spec, nodes)?;
    let no_flask = run(
        &Spec {
            gear: &gear[..1],
            ..spec
        },
        nodes,
    )?;
    assert_ratio(no_flask.stat("MainHand.PhysicalHitAverage"), baseline, 1.18);
    assert_ratio(active.stat("MainHand.PhysicalHitAverage"), baseline, 1.31);
    Ok(())
}

#[test]
fn debuff_raises_damage_taken_by_the_enemy() -> TestResult {
    let mut bundle = data()?;
    let spell = SkillSpec::spell("PlainSpell", "spell_min_fire", [100.0, 100.0], "FireMin");
    add_skill(&mut bundle, &spell)?;
    let debuff = SkillSpec {
        id: "WeakenDebuff",
        is_support: false,
        types: &["Duration"],
        req: &[],
        add: &[],
        excl: &[],
        stat_key: "weaken_damage_taken",
        vals: [25.0, 25.0],
        mod_name: "FireDamageTaken",
        mod_type: "INC",
        mod_val: Value::Null,
        kw_flags: 0,
        tags: json!([{"type": "GlobalEffect", "effectType": "Debuff"}]),
    };
    add_skill(&mut bundle, &debuff)?;
    let base = eval_groups(&spell_group("PlainSpell", 1), &bundle)?.stat("TotalDPS");
    let groups = format!(
        "{}{}",
        spell_group("PlainSpell", 1),
        spell_group("WeakenDebuff", 1)
    );
    let with_debuff = eval_groups(&groups, &bundle)?.stat("TotalDPS");
    assert!((with_debuff / base - 1.25).abs() < 1e-6, "{with_debuff}");
    Ok(())
}

const AURA_EFFECT: Node = Node(
    2,
    "AuraEffect",
    "notable",
    &["20% increased effect of Non-Curse Auras from your Skills"],
);

const SELF_AURAS: Node = Node(
    3,
    "SelfAuras",
    "notable",
    &["Auras from your Skills can only affect you"],
);

/// A debuff skill that gives the enemy 10% increased fire damage taken.
fn debuff_spec(tags: Value, types: &'static [&'static str]) -> SkillSpec<'static> {
    SkillSpec {
        id: "TestDebuff",
        is_support: false,
        types,
        req: &[],
        add: &[],
        excl: &[],
        stat_key: "test_damage_taken",
        vals: [10.0, 10.0],
        mod_name: "FireDamageTaken",
        mod_type: "INC",
        mod_val: Value::Null,
        kw_flags: 0,
        tags,
    }
}

/// Adds fixed `base_mods` to the skill `id`.
fn set_base_mods(bundle: &mut GameDataBundle, id: &str, mods: &Value) -> TestResult {
    let skill = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == id)
        .ok_or("missing skill")?;
    skill.base_mods = serde_json::from_value(mods.clone())?;
    Ok(())
}

fn base_mod(name: &str, mod_type: &str, value: &Value, tags: &Value) -> Value {
    json!({
        "name": name, "mod_type": mod_type, "value": value, "flags": 0,
        "keyword_flags": 0, "tags": tags,
    })
}

/// Fire spell damage with the debuff divided by the damage without it.
fn debuff_ratio(
    bundle: &mut GameDataBundle,
    debuff: &SkillSpec<'_>,
    base_mods: Option<Value>,
    nodes: &[Node],
    config: &[&str],
) -> Result<f64, Box<dyn std::error::Error>> {
    add_skill(
        bundle,
        &SkillSpec::spell("PlainSpell", "spell_min_fire", [100.0, 100.0], "FireMin"),
    )?;
    add_skill(bundle, debuff)?;
    if let Some(mods) = base_mods {
        set_base_mods(bundle, debuff.id, &mods)?;
    }
    let node_ids: Vec<u32> = nodes.iter().skip(1).map(|node| node.0).collect();
    let dps = |groups: String| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            nodes: &node_ids,
            groups: &groups,
            config,
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, nodes, bundle)?.stat("TotalDPS"))
    };
    let base = dps(spell_group("PlainSpell", 1))?;
    let with = dps(format!(
        "{}{}",
        spell_group("PlainSpell", 1),
        spell_group(debuff.id, 1)
    ))?;
    Ok(with / base)
}

fn debuff_tag(extra: &Value) -> Value {
    let mut tag = json!({"type": "GlobalEffect", "effectType": "Debuff"});
    if let (Some(tag), Some(extra)) = (tag.as_object_mut(), extra.as_object()) {
        tag.extend(extra.clone());
    }
    json!([tag])
}

fn stack_count_mod() -> Value {
    json!([
        base_mod(
            "SkillData",
            "LIST",
            &json!({"key": "stackCount", "value": 1}),
            &json!([{"type": "Multiplier", "var": "SpiderWebApplyStack",
            "limitVar": "SpiderWebApplyStackMax"}]),
        ),
        base_mod(
            "Multiplier:SpiderWebApplyStackMax",
            "BASE",
            &json!(5),
            &json!([])
        )
    ])
}

/// `Aspect of the Spider`: the skill name makes the `aspectOfTheSpiderWebStacks` input apply.
fn spider_spec() -> SkillSpec<'static> {
    SkillSpec {
        id: "Aspect of the Spider",
        ..debuff_spec(debuff_tag(&json!({})), &["Duration"])
    }
}

/// Debuff ratio with `stacks` web stacks configured and a maximum of 5.
fn spider_ratio(stacks: u32) -> Result<f64, Box<dyn std::error::Error>> {
    let web = format!(r#"<Input name="aspectOfTheSpiderWebStacks" number="{stacks}"/>"#);
    debuff_ratio(
        &mut data()?,
        &spider_spec(),
        Some(stack_count_mod()),
        &[START_NODE],
        &[web.as_str()],
    )
}

/// An aura debuff skill `TestDebuff` that gives the enemy 10% increased fire damage taken.
pub(super) fn aura_debuff() -> SkillSpec<'static> {
    let tags = json!([{"type": "GlobalEffect", "effectType": "AuraDebuff"}]);
    debuff_spec(tags, &["Aura", "Spell"])
}

#[test]
fn skill_data_stack_count_scales_the_debuff() -> TestResult {
    assert_close(spider_ratio(3)?, 1.3);
    // The maximum limits the configured stacks.
    assert_close(spider_ratio(9)?, 1.5);
    Ok(())
}

#[test]
fn zero_stack_count_skips_the_debuff() -> TestResult {
    let spec = debuff_spec(debuff_tag(&json!({})), &["Duration"]);
    let ratio = debuff_ratio(
        &mut data()?,
        &spec,
        Some(stack_count_mod()),
        &[START_NODE],
        &[],
    )?;
    assert_close(ratio, 1.0);
    Ok(())
}

#[test]
fn debuff_without_stack_source_applies_one_stack() -> TestResult {
    let spec = debuff_spec(debuff_tag(&json!({})), &["Duration"]);
    assert_close(
        debuff_ratio(&mut data()?, &spec, None, &[START_NODE], &[])?,
        1.1,
    );
    Ok(())
}

#[test]
fn effect_stack_var_is_limited_by_stack_limit() -> TestResult {
    let tag = debuff_tag(&json!({"effectStackVar": "TestStacks", "effectStackLimit": 3}));
    let spec = debuff_spec(tag, &["Duration"]);
    let stacks = json!([base_mod(
        "Multiplier:TestStacks",
        "BASE",
        &json!(5),
        &json!([])
    )]);
    assert_close(
        debuff_ratio(&mut data()?, &spec, Some(stacks), &[START_NODE], &[])?,
        1.3,
    );
    Ok(())
}

#[test]
fn effect_stack_var_is_limited_by_limit_var() -> TestResult {
    let tag = debuff_tag(&json!({
        "effectStackVar": "TestStacks", "effectStackLimitVar": "TestStacksMax"
    }));
    let spec = debuff_spec(tag, &["Duration"]);
    let mods = json!([
        base_mod("Multiplier:TestStacks", "BASE", &json!(5), &json!([])),
        base_mod("Multiplier:TestStacksMax", "BASE", &json!(2), &json!([])),
    ]);
    assert_close(
        debuff_ratio(&mut data()?, &spec, Some(mods), &[START_NODE], &[])?,
        1.2,
    );
    Ok(())
}

#[test]
fn aura_debuff_scales_with_aura_effect() -> TestResult {
    let ratio = debuff_ratio(
        &mut data()?,
        &aura_debuff(),
        None,
        &[START_NODE, AURA_EFFECT],
        &[],
    )?;
    assert_close(ratio, 1.12);
    Ok(())
}

#[test]
fn self_auras_only_affect_you_removes_the_aura_debuff() -> TestResult {
    let ratio = debuff_ratio(
        &mut data()?,
        &aura_debuff(),
        None,
        &[START_NODE, SELF_AURAS],
        &[],
    )?;
    assert_close(ratio, 1.0);
    Ok(())
}

const AURAS_AFFECT_ENEMIES: Node = Node(
    4,
    "AurasAffectEnemies",
    "notable",
    &["Auras from your Skills which affect Allies also affect Enemies"],
);

fn aura_buff() -> SkillSpec<'static> {
    let tags = json!([{"type": "GlobalEffect", "effectType": "Aura"}]);
    debuff_spec(tags, &["Aura", "Spell"])
}

#[test]
fn auras_affect_enemies_copies_the_scaled_aura_to_the_enemy() -> TestResult {
    let without = debuff_ratio(
        &mut data()?,
        &aura_buff(),
        None,
        &[START_NODE, AURA_EFFECT],
        &[],
    )?;
    assert_close(without, 1.0);
    let with = debuff_ratio(
        &mut data()?,
        &aura_buff(),
        None,
        &[START_NODE, AURA_EFFECT, AURAS_AFFECT_ENEMIES],
        &[],
    )?;
    assert_close(with, 1.12);
    Ok(())
}

#[test]
fn unscalable_aura_copy_ignores_the_aura_effect() -> TestResult {
    let tags = json!([{"type": "GlobalEffect", "effectType": "Aura", "unscalable": true}]);
    let spec = debuff_spec(tags, &["Aura", "Spell"]);
    let nodes = [START_NODE, AURA_EFFECT, AURAS_AFFECT_ENEMIES];
    let ratio = debuff_ratio(&mut data()?, &spec, None, &nodes, &[])?;
    assert_close(ratio, 1.1);
    Ok(())
}

#[test]
fn aura_that_cannot_affect_self_still_affects_enemies() -> TestResult {
    let mut bundle = data()?;
    let mods = json!([base_mod(
        "SkillData",
        "LIST",
        &json!({"key": "auraCannotAffectSelf", "value": true}),
        &json!([]),
    )]);
    let nodes = [START_NODE, AURA_EFFECT, AURAS_AFFECT_ENEMIES];
    let ratio = debuff_ratio(&mut bundle, &aura_buff(), Some(mods), &nodes, &[])?;
    assert_close(ratio, 1.12);
    Ok(())
}

#[test]
fn self_auras_only_affect_you_blocks_the_enemy_copy() -> TestResult {
    let nodes = [START_NODE, AURAS_AFFECT_ENEMIES, SELF_AURAS];
    let ratio = debuff_ratio(&mut data()?, &aura_buff(), None, &nodes, &[])?;
    assert_close(ratio, 1.0);
    Ok(())
}

#[test]
fn inflict_exposure_on_hit_applies_strongest_resistance_penalty() -> TestResult {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell("PlainSpell", "spell_min_fire", [100.0, 100.0], "FireMin"),
    )?;
    let weak = Node(
        5,
        "WeakExposure",
        "notable",
        &["Inflict Fire Exposure on Hit, applying -10% to Fire Resistance"],
    );
    let strong = Node(
        6,
        "StrongExposure",
        "notable",
        &["Inflict Fire Exposure on Hit, applying -18% to Fire Resistance"],
    );
    let groups = spell_group("PlainSpell", 1);
    let base = eval_bundle(
        &Spec {
            groups: &groups,
            ..Spec::default()
        },
        &[START_NODE],
        &bundle,
    )?
    .stat("TotalDPS");
    let nodes = [START_NODE, weak, strong];
    let exposed = eval_bundle(
        &Spec {
            nodes: &[5, 6],
            groups: &groups,
            ..Spec::default()
        },
        &nodes,
        &bundle,
    )?
    .stat("TotalDPS");
    assert_close(exposed / base, 1.18);
    // Exposure runs after self buffs, so buff-sourced `ExtraExposure` scales it.
    let buff = SkillSpec {
        types: &["Buff", "Spell"],
        tags: json!([{"type": "GlobalEffect", "effectType": "Buff"}]),
        ..SkillSpec::spell("ExposureBuff", "extra_exp", [-5.0, -5.0], "ExtraExposure")
    };
    add_skill(&mut bundle, &buff)?;
    let with_buff = eval_bundle(
        &Spec {
            nodes: &[5, 6],
            groups: &format!("{groups}{}", spell_group("ExposureBuff", 1)),
            ..Spec::default()
        },
        &nodes,
        &bundle,
    )?
    .stat("TotalDPS");
    assert_close(with_buff / base, 1.23);
    Ok(())
}

#[test]
fn enemy_modifiers_read_the_ailments_of_your_skills() -> TestResult {
    let mut bundle = data()?;
    let spell = SkillSpec::spell("PlainSpell", "spell_min_fire", [100.0, 100.0], "FireMin");
    add_skill(&mut bundle, &spell)?;
    let chill = SkillSpec {
        types: &["Spell", "ChillingArea"],
        ..SkillSpec::spell("TestChill", "dummy_stat", [1.0, 1.0], "Armour")
    };
    add_skill(&mut bundle, &chill)?;
    let plain = spell_group("PlainSpell", 1);
    let with_chill = format!("{plain}{}", spell_group("TestChill", 1));
    let config = r#"<Input name="conditionEnemyChilled" boolean="true"/>"#;
    for (stats, expected) in [
        (
            &["Enemies Ignited or Chilled by you have -5% to Elemental Resistances"],
            1.05,
        ),
        (
            &[
                "Enemies take 8% increased Damage for each type of Ailment you have inflicted on them",
            ],
            1.08,
        ),
    ] {
        let nodes = [START_NODE, Node(2, "Ailments", "notable", stats)];
        let dps = |groups: &str, config: &[&str]| {
            let spec = Spec {
                nodes: &[2],
                groups,
                config,
                ..Spec::default()
            };
            eval_bundle(&spec, &nodes, &bundle).map(|out| out.stat("TotalDPS"))
        };
        let base = dps(&plain, &[])?;
        assert_close(dps(&with_chill, &[])? / base, expected);
        // The config chills the enemy before the skill does. The modifier still applies once.
        assert_close(dps(&with_chill, &[config])? / base, expected);
    }
    Ok(())
}

#[test]
fn a_debuff_can_make_hits_ignore_the_resistance_of_the_enemy() -> TestResult {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec {
            types: &["Spell"],
            mod_type: "FLAG",
            mod_val: json!(true),
            tags: json!([{"type": "GlobalEffect", "effectType": "AuraDebuff"}]),
            ..SkillSpec::spell("Impurity", "ignore", [1.0, 1.0], "SelfIgnoreFireResistance")
        },
    )?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell("Bolt", "fire", [100.0, 100.0], "FireMax"),
    )?;
    let resist = r#"<Input name="enemyFireResist" number="50"/>"#;
    let hit = |groups: &str| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            groups,
            config: &[resist],
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, &[START_NODE], &bundle)?.stat("FireHitAverage"))
    };
    let bolt = spell_group("Bolt", 1);
    let base = hit(&bolt)?;
    assert!(base > 0.0);
    let impurity = spell_group("Impurity", 1);
    assert_close(hit(&format!("{bolt}{impurity}"))?, base * 2.0);
    Ok(())
}
