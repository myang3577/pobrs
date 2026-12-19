//! The non-damaging Decay debuff and the skills that consume it.

use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

use crate::common::builders::num;
use crate::common::{
    calcs_output, config_usage, eval_build_with_data, gem_slot, map_entry, skill_def,
};

const INFLICT: &str = "base_decay_to_inflict_per_minute";
const REMOVE: &str = "base_decay_to_consume_per_minute";
const BONUS: &str = "base_chaos_damage_to_deal_per_minute_if_target_has_decay";
const DOT: &str = "base_chaos_damage_to_deal_per_minute";

fn data_map(key: &str) -> Value {
    let mut entry = map_entry("SkillData", "LIST", Some(key), 0);
    entry["div"] = json!(60.0);
    entry
}

fn data() -> Value {
    let decay = |id, stats: &Value| {
        let mut skill = skill_def(
            id,
            Some(1.0),
            &["Spell", "DamageOverTime", "Chaos"],
            &["spell"],
            stats,
        );
        skill["stat_sets"][0]["stat_map"] = json!({
            (INFLICT): data_map("decayPerSecond"),
            (REMOVE): data_map("decayRemovedPerSecond"),
            (BONUS): data_map("ChaosDotIfDecay"),
            (DOT): data_map("ChaosDot")
        });
        skill
    };
    let with_projectile = |mut skill: Value| {
        let projectile = skill_def(
            "Projectile",
            Some(1.0),
            &["Spell", "Chaos"],
            &["spell", "projectile", "hit"],
            &json!([]),
        );
        skill["stat_sets"] = json!([projectile["stat_sets"][0], skill["stat_sets"][0]]);
        skill
    };
    let source = |id, rate| {
        decay(
            id,
            &json!([{"key": INFLICT, "value": rate}, {"key": DOT, "value": 6000}]),
        )
    };
    let spender = |id, rate| {
        decay(
            id,
            &json!([{"key": REMOVE, "value": rate}, {"key": DOT, "value": 6000}, {"key": BONUS, "value": 12000}]),
        )
    };
    let support_stats = [
        "support_decay_decay_inflicted_+%_final",
        "support_decay_damage_+%_final",
    ];
    let mut support = skill_def(
        "SupportDecayPlayer",
        None,
        &[],
        &[],
        &json!([{"key": support_stats[0], "value": 100}, {"key": support_stats[1], "value": -25}]),
    );
    support["is_support"] = json!(true);
    support["require_skill_types"] = json!(["DamageOverTime"]);
    support["stat_sets"][0]["stat_map"] = json!({
        (support_stats[0]): map_entry("DecayInflicted", "MORE", None, 0),
        (support_stats[1]): map_entry("Damage", "MORE", None, 0)
    });
    json!({"skills": [
        with_projectile(source("EssenceDrainPlayer", 6000)),
        source("ContagionPlayer", 1800),
        with_projectile(spender("SoulrendPlayer", 24000)),
        spender("SoulExtractionPlayer", 30000),
        support
    ]})
}

fn group(skill: &str, stat_set: u32, support: &str) -> String {
    format!(
        r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true">
            <Gem nameSpec="{skill}" skillId="{skill}" level="1" enabled="true">
                <StatSetIndex grantedEffect="{skill}" index="{stat_set}"/>
            </Gem>{support}
        </Skill>"#
    )
}

fn evaluate(groups: &str, mods: &str, config: &str) -> Result<CalcOutput, String> {
    calcs_output(
        &data(),
        "",
        groups,
        &format!(
            r#"<Input name="enemyIsBoss" string="None"/>{config}
            <CustomModifierBlock title="Decay" enabled="true">{mods}</CustomModifierBlock>"#
        ),
    )
}

#[test]
fn decay_rates_count_distinct_skills_and_use_either_stat_set() -> Result<(), String> {
    let dot = group("EssenceDrainPlayer", 2, "");
    let projectile = group("EssenceDrainPlayer", 1, "");
    for selected in [&dot, &projectile] {
        let out = evaluate(selected, "", "")?;
        assert_eq!(num(&out, "DecayInflicted")?, 100.0);
        assert_eq!(num(&out, "DecayInflictedTotal")?, 100.0);
        assert_eq!(num(&out, "DecayRemovedTotal")?, 0.0);
        assert_eq!(num(&out, "DecayUptimeRatio")?, 100.0);
        assert!(out.skill.has_flag("decayInteraction"));
        assert!(out.number("DecayDPS").is_none());
    }
    let groups = format!(
        "{}{}{}",
        gem_slot("ContagionPlayer", false),
        dot,
        projectile
    );
    assert_eq!(
        num(&evaluate(&groups, "", "")?, "DecayInflictedTotal")?,
        130.0
    );
    Ok(())
}

#[test]
fn decay_inflicted_scales_separately_from_damage() -> Result<(), String> {
    let dot = group("EssenceDrainPlayer", 2, "");
    let damage = evaluate(&dot, "100% increased Damage\n50% more Damage", "")?;
    assert_eq!(num(&damage, "DecayInflictedTotal")?, 100.0);
    let decay = evaluate(
        &dot,
        "100% increased Decay inflicted\n50% more Decay inflicted",
        "",
    )?;
    assert_eq!(num(&decay, "DecayInflictedTotal")?, 300.0);
    let per_life = evaluate(
        &dot,
        "+500 to maximum Life\n3% increased Decay inflicted per 100 maximum Life",
        "",
    )?;
    assert!(num(&per_life, "Life")? > 500.0);
    assert_eq!(num(&per_life, "DecayInflicted")?, 100.0);
    assert_eq!(num(&per_life, "DecayInflictedTotal")?, 100.0);
    let support =
        r#"<Gem nameSpec="Decay" skillId="SupportDecayPlayer" level="1" enabled="true"/>"#;
    let with_support = evaluate(&group("EssenceDrainPlayer", 2, support), "", "")?;
    assert_eq!(num(&with_support, "DecayInflictedTotal")?, 200.0);
    assert_eq!(num(&with_support, "ChaosDot")?, 75.0);
    Ok(())
}

#[test]
fn decay_consumption_scales_bonus_damage_and_exposes_config() -> Result<(), String> {
    let soulrend = group("SoulrendPlayer", 2, "");
    let base = evaluate(&soulrend, "", "")?;
    assert_eq!(num(&base, "DecayInflictedTotal")?, 0.0);
    assert_eq!(num(&base, "DecayRemovedTotal")?, 400.0);
    assert_eq!(num(&base, "DecayBonusUptime")?, 0.0);
    assert_eq!(num(&base, "ChaosDot")?, 100.0);
    assert!(base.skill.has_flag("removesDecay"));
    let source = group("EssenceDrainPlayer", 1, "");
    let supplied = evaluate(&format!("{soulrend}{source}"), "", "")?;
    assert_eq!(num(&supplied, "DecayUptimeRatio")?, 25.0);
    assert_eq!(num(&supplied, "ChaosDot")?, 150.0);
    assert_eq!(num(&supplied, "FullDPS")?, 150.0);
    let extraction = gem_slot("SoulExtractionPlayer", false);
    let extraction = evaluate(&format!("{extraction}{source}"), "", "")?;
    assert_eq!(num(&extraction, "DecayUptimeRatio")?, 20.0);
    assert_eq!(num(&extraction, "ChaosDot")?, 140.0);
    let usage = config_usage(&data(), &soulrend, "")?;
    let unrelated = config_usage(&data(), "", "")?;
    for option in ["decayInflictedPerSecond", "conditionEnemyAlwaysDecayed"] {
        assert!(usage.visible_options.iter().any(|id| id == option));
        assert!(!unrelated.visible_options.iter().any(|id| id == option));
    }
    Ok(())
}

#[test]
fn decay_config_adds_sources_or_sets_full_uptime() -> Result<(), String> {
    let soulrend = group("SoulrendPlayer", 2, "");
    let forced = r#"<Input name="conditionEnemyAlwaysDecayed" boolean="true"/>"#;
    let out = evaluate(&soulrend, "", forced)?;
    assert_eq!(num(&out, "DecayUptimeRatio")?, 100.0);
    assert_eq!(num(&out, "ChaosDot")?, 300.0);
    for (extra, uptime, dps) in [(200, 50.0, 200.0), (800, 100.0, 300.0)] {
        let source = format!(r#"<Input name="decayInflictedPerSecond" number="{extra}"/>"#);
        let out = evaluate(&soulrend, "", &source)?;
        assert_eq!(num(&out, "DecayUptimeRatio")?, uptime);
        assert_eq!(num(&out, "ChaosDot")?, dps);
    }
    Ok(())
}

#[test]
fn decaying_hex_adds_the_triggered_skills_decay() -> Result<(), String> {
    let curse = skill_def(
        "DespairPlayer",
        Some(0.7),
        &["AppliesCurse", "Spell"],
        &["curse"],
        &json!([]),
    );
    let mut support = skill_def("SupportDecayingHexPlayer", None, &[], &[], &json!([]));
    support["is_support"] = json!(true);
    support["require_skill_types"] = json!(["AppliesCurse"]);
    let mut triggered = skill_def(
        "TriggeredDecayingHexPlayer",
        Some(1.0),
        &[
            "SkillGrantedBySupport",
            "Triggered",
            "DamageOverTime",
            "Spell",
        ],
        &[],
        &json!([{"key": INFLICT, "value": 12000}]),
    );
    triggered["stat_sets"][0]["stat_map"] = json!({(INFLICT): data_map("decayPerSecond")});
    let data = json!({
        "skills": [curse, support, triggered],
        "gems": [{
            "id": "G/DecayingHex", "name": "Decaying Hex", "is_support": true,
            "granted_effect_id": "SupportDecayingHexPlayer",
            "secondary_granted_effect_id": null,
            "additional_granted_effect_ids": ["TriggeredDecayingHexPlayer"],
            "tags": ["support"], "gem_family": null, "natural_max_level": 1,
            "req_str": 0, "req_dex": 0, "req_int": 0
        }]
    });
    let gems = r#"<Skill mainActiveSkill="1" enabled="true">
        <Gem nameSpec="Despair" skillId="DespairPlayer" level="1" enabled="true"/>
        <Gem nameSpec="Decaying Hex" gemId="G/DecayingHex" level="1" enabled="true"/>
    </Skill>"#;
    let out = eval_build_with_data(&data, "", gems, "")?;
    assert_eq!(num(&out, "DecayInflictedTotal")?, 200.0);
    assert_eq!(num(&out, "DecayRemovedTotal")?, 0.0);
    Ok(())
}
