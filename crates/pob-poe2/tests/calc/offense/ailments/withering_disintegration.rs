//! The player's Withered stacks and the keystone's damage over time restriction.

use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

use crate::common::builders::num;
use crate::common::{
    eval_build_with_data, fire_dot_spell, fire_spell, gem_slot, map_entry, minion_entry,
    skill_with_stat_map,
};
use crate::skills::minions::summoned::minion_data;

const KEYSTONE: &str = "Withered you inflict also increases Chaos Hit Damage Taken
You deal no Damage over Time";

fn config(stacks: u32, mods: &str) -> String {
    format!(
        r#"<Input name="enemyIsBoss" string="None"/>
        <Input name="multiplierWitheredStackCount" number="{stacks}"/>
        <CustomModifierBlock title="Withered" enabled="true">{mods}</CustomModifierBlock>"#
    )
}

fn skill_build(skill: &str, stacks: u32, mods: &str) -> Result<CalcOutput, String> {
    let essence_drain = skill_with_stat_map(
        "EssenceDrain",
        Some(1.0),
        &["Spell", "Damage", "Chaos", "DamageOverTime"],
        &["spell", "hit"],
        &json!([
            {"key": "chaos_min", "value": 100}, {"key": "chaos_max", "value": 100},
            {"key": "chaos_dot", "value": 100}
        ]),
        &json!({
            "chaos_min": map_entry("SkillData", "LIST", Some("ChaosMin"), 0),
            "chaos_max": map_entry("SkillData", "LIST", Some("ChaosMax"), 0),
            "chaos_dot": map_entry("SkillData", "LIST", Some("ChaosDot"), 0)
        }),
    );
    let presence = withering_presence();
    let data = json!({"skills": [
        essence_drain, fire_spell("Fireball", 100.0, 100.0), fire_dot_spell("FlameWall", 100.0), presence
    ]});
    let groups = format!(
        "{}{}",
        gem_slot(skill, false),
        gem_slot("WitheringPresence", true)
    );
    let mods = format!("100% chance to Poison on Hit\n{mods}");
    eval_build_with_data(&data, "", &groups, &config(stacks, &mods))
}

fn withering_presence() -> Value {
    skill_with_stat_map(
        "WitheringPresence",
        Some(1.0),
        &["Spell", "Buff"],
        &["spell"],
        &json!([{"key": "wither", "value": 1}]),
        &json!({"wither": map_entry("Condition:CanWither", "FLAG", None, 0)}),
    )
}

#[test]
fn player_wither_adds_chaos_hit_damage_and_preserves_hits_without_stacks() -> Result<(), String> {
    let baseline = skill_build("EssenceDrain", 0, "")?;
    let hit = num(&baseline, "AverageHit")?;
    assert!(hit > 0.0 && num(&baseline, "PoisonDPS")? > 0.0);
    assert!(num(&baseline, "ChaosDot")? > 0.0);
    for (stacks, magnitude, multiplier) in [
        (0, "", 1.0),
        (1, "", 1.05),
        (10, "", 1.5),
        (15, "", 1.5),
        (10, "20% increased Withered Magnitude", 1.6),
    ] {
        let out = skill_build("EssenceDrain", stacks, &format!("{KEYSTONE}\n{magnitude}"))?;
        assert!((num(&out, "AverageHit")? - hit * multiplier).abs() < 1e-9);
        assert_eq!(num(&out, "TotalDotDPS")?, 0.0);
    }
    let fire = num(&skill_build("Fireball", 0, "")?, "AverageHit")?;
    assert!(fire > 0.0);
    assert_eq!(
        num(&skill_build("Fireball", 10, KEYSTONE)?, "AverageHit")?,
        fire
    );
    assert!(num(&skill_build("FlameWall", 0, "")?, "TotalDot")? > 0.0);
    assert_eq!(
        num(&skill_build("FlameWall", 10, KEYSTONE)?, "TotalDot")?,
        0.0
    );
    Ok(())
}

#[test]
fn minion_only_wither_keeps_its_effect_and_minion_damage_over_time() -> Result<(), String> {
    let mut data = minion_data();
    data["skills"][0]["stat_sets"][0]["constant_stats"] = json!([{"key": "wither", "value": 1}]);
    data["skills"][0]["stat_sets"][0]["stat_map"] =
        json!({"wither": minion_entry("Condition:CanWither", "FLAG")});
    let group = gem_slot("SummonTest", false);
    let mods =
        "Minions gain 100% of Physical Damage as Extra Chaos Damage\nMinions poison Enemies on Hit";
    let eval = |stacks, mods: &str| eval_build_with_data(&data, "", &group, &config(stacks, mods));
    let baseline = eval(10, mods)?;
    let out = eval(10, &format!("{mods}\n{KEYSTONE}"))?;
    let no_wither = eval(0, mods)?;
    for key in ["Minion.TotalDPS", "Minion.TotalDotDPS"] {
        let base = num(&baseline, key)?;
        assert!(base > 0.0);
        assert_eq!(num(&out, key)?, base);
    }
    assert!(num(&baseline, "Minion.TotalDotDPS")? > num(&no_wither, "Minion.TotalDotDPS")?);
    Ok(())
}
