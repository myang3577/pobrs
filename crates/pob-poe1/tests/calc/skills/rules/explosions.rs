//! Monster explosions (`EnemyExplode`): a share of the life of the monster, with a chance.

use serde_json::{Value, json};

use super::{CalcResult, bundle_with, skill_data};
use crate::calc::fixtures::{START_NODE, assert_close, eval_bundle};
use crate::{Node, Spec, TestResult};

/// Calculates part `part` of the explosion of a monster of 1000 life, with the passive `lines`.
fn explosion(part: u32, lines: &'static [&'static str]) -> CalcResult {
    let bundle = bundle_with("EnemyExplode", |skill| {
        skill["stat_sets"][0]["base_flags"] = json!(["area", "monsterExplode"]);
        skill["parts"] = json!([
            {"name": "This Source Only", "flags": {}},
            {"name": "This Source Only, Ignoring Chance", "flags": {}},
            {"name": "Average Of All Sources", "flags": {}},
        ]);
        let mut mods = skill_data(&[
            ("corpseLife", json!(1000)),
            ("explodeCorpse", json!(true)),
            ("corpseExplosionLifeMultiplier", json!(0)),
            ("hitChanceIsExplodeChance", json!(true)),
        ]);
        mods[3]["tags"] = json!([{"type": "SkillPart", "skillPart": 1}]);
        skill["base_mods"] = Value::Array(mods);
    })?;
    let groups = format!(
        r#"<Skill enabled="true" source="Explode" mainActiveSkill="1"><Gem skillId="EnemyExplode" level="1" quality="0" enabled="true" count="1" skillPart="{part}"/></Skill>"#
    );
    let spec = Spec {
        nodes: &[2],
        groups: &groups,
        config: &[r#"<Input name="enemyChaosResist" number="0"/>"#],
        ..Spec::default()
    };
    eval_bundle(
        &spec,
        &[START_NODE, Node(2, "Explode", "notable", lines)],
        &bundle,
    )
}

const QUARTER: &[&str] = &[
    "Enemies you Kill have a 20% chance to Explode, dealing a quarter of their maximum Life as Chaos Damage",
];

#[test]
fn an_explosion_deals_a_share_of_the_life_of_the_monster() -> TestResult {
    let out = explosion(1, QUARTER)?;
    assert_close(out.stat("AverageHit"), 250.0);
    assert_close(out.stat("AverageHitToMonsterLifePercentage"), 25.0);
    assert_close(out.stat("ExplodeChance"), 20.0);
    // The chance to explode is the chance to hit.
    assert_close(out.stat("HitChance"), 20.0);
    assert_close(out.stat("AverageDamage"), 50.0);
    Ok(())
}

#[test]
fn a_part_can_ignore_the_chance_or_average_the_sources() -> TestResult {
    let ignore = explosion(2, QUARTER)?;
    assert_close(ignore.stat("ExplodeChance"), 100.0);
    assert_close(ignore.stat("AverageHit"), 250.0);
    let average = explosion(3, QUARTER)?;
    assert_close(average.stat("ExplodeChance"), 20.0);
    // A quarter of the life with a chance of 20%.
    assert_close(average.stat("AverageHit"), 50.0);
    Ok(())
}

#[test]
fn without_a_source_there_is_no_explosion() -> TestResult {
    let out = explosion(1, &[])?;
    assert!(!out.stats.contains_key("ExplodeChance"));
    Ok(())
}
