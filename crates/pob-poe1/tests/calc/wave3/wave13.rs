//! Debuff skills on the enemy and gems that grant a second active skill.

use serde_json::json;

use super::buffs::{SkillSpec, add_skill, eval_groups};
use crate::TestResult;

fn spell_group(id: &str, main_active_skill: u32) -> String {
    format!(
        r#"<Skill enabled="true" mainActiveSkill="{main_active_skill}" slot=""><Gem nameSpec="{id}" skillId="{id}" level="1" quality="0" enabled="true" count="1"/></Skill>"#
    )
}

#[test]
fn debuff_raises_damage_taken_by_the_enemy() -> TestResult {
    let mut bundle = crate::data()?;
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
        mod_val: serde_json::Value::Null,
        kw_flags: 0,
        tags: json!([{"type": "GlobalEffect", "effectType": "Debuff"}]),
    };
    add_skill(&mut bundle, &debuff)?;
    let base = eval_groups(&spell_group("PlainSpell", 1), &bundle, true)?.stat("TotalDPS");
    let groups = format!(
        "{}{}",
        spell_group("PlainSpell", 1),
        spell_group("WeakenDebuff", 1)
    );
    let with_debuff = eval_groups(&groups, &bundle, true)?.stat("TotalDPS");
    assert!((with_debuff / base - 1.25).abs() < 1e-6, "{with_debuff}");
    Ok(())
}

#[test]
fn second_granted_effect_is_the_second_active_skill() -> TestResult {
    let mut bundle = crate::data()?;
    for (id, damage) in [("PrimaryHit", 100.0), ("SecondaryHit", 300.0)] {
        let spec = SkillSpec::spell(id, "spell_min_fire", [damage, damage], "FireMin");
        add_skill(&mut bundle, &spec)?;
    }
    let gem = bundle
        .gems
        .iter_mut()
        .find(|gem| gem.granted_effect_id == "PrimaryHit")
        .ok_or("missing gem")?;
    gem.secondary_granted_effect_id = Some("SecondaryHit".to_owned());
    let dps = |index| -> Result<f64, Box<dyn std::error::Error>> {
        let group = spell_group("PrimaryHit", index);
        Ok(eval_groups(&group, &bundle, true)?.stat("TotalDPS"))
    };
    let ratio = dps(2)? / dps(1)?;
    assert!((ratio - 3.0).abs() < 1e-6, "ratio {ratio}");
    Ok(())
}

#[test]
fn self_triggered_skill_reports_trigger_rate_from_its_cooldown() -> TestResult {
    let mut bundle = crate::data()?;
    let spec = SkillSpec::spell("Automation", "spell_min_fire", [100.0, 100.0], "FireMin");
    add_skill(&mut bundle, &spec)?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == "Automation")
        .ok_or("missing skill")?;
    for level in &mut skill.levels {
        level.cooldown = Some(1.0);
    }
    let out = eval_groups(&spell_group("Automation", 1), &bundle, true)?;
    // A cooldown of 1 second rounds up to 31 server ticks of 0.033 seconds.
    let cooldown = 31.0 * 0.033;
    for (key, value) in [
        ("Cooldown", cooldown),
        ("TriggerTime", cooldown),
        ("TriggerRateCap", 1.0 / cooldown),
        ("SkillTriggerRate", 1.0 / cooldown),
        ("Speed", 1.0 / cooldown),
    ] {
        assert!(
            (out.stat(key) - value).abs() < 1e-9,
            "{key}: {}",
            out.stat(key)
        );
    }
    Ok(())
}
