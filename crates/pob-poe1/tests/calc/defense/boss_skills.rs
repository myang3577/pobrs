//! Boss skill presets: avoidance bypass and damage over time.

use serde_json::json;

use crate::TestResult;

use crate::calc::fixtures::{assert_close, with_mods};

fn preset(name: &str, tier: &str) -> [String; 2] {
    [
        format!(r#"<Input name="presetBossSkills" string="{name}"/>"#),
        format!(r#"<Input name="enemyIsBoss" string="{tier}"/>"#),
    ]
}

fn with_preset(
    mods: &[(&str, &str, serde_json::Value)],
    name: &str,
    tier: &str,
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let config = preset(name, tier);
    let refs: Vec<&str> = config.iter().map(String::as_str).collect();
    with_mods(mods, &refs)
}

#[test]
fn exarch_ball_cannot_be_blocked_dodged_or_suppressed() -> TestResult {
    let avoidance = [
        ("SpellSuppressionChance", "BASE", json!(100.0)),
        ("SpellDodgeChance", "BASE", json!(30.0)),
    ];
    let eater = with_preset(&avoidance, "Eater Beam", "Pinnacle")?;
    assert_close(eater.stat("EffectiveSpellSuppressionChance"), 100.0);
    assert_close(eater.stat("EffectiveSpellDodgeChance"), 30.0);
    for tier in ["Pinnacle", "Uber"] {
        let exarch = with_preset(&avoidance, "Exarch Ball", tier)?;
        assert_close(exarch.stat("SpellSuppressionChance"), 100.0);
        assert_eq!(exarch.stat("EffectiveSpellSuppressionChance"), 0.0);
        assert_eq!(exarch.stat("EffectiveSpellDodgeChance"), 0.0);
    }

    let block = [("SpellBlockChance", "BASE", json!(50.0))];
    let blocking = |name| -> Result<[f64; 2], Box<dyn std::error::Error>> {
        let with = with_preset(&block, name, "Pinnacle")?;
        let without = with_preset(&[], name, "Pinnacle")?;
        Ok([with.stat("TotalEHP"), without.stat("TotalEHP")])
    };
    let [eater_block, eater_plain] = blocking("Eater Beam")?;
    assert!(eater_block > eater_plain);
    let [exarch_block, exarch_plain] = blocking("Exarch Ball")?;
    assert!(exarch_plain > 0.0);
    assert_close(exarch_block, exarch_plain);
    Ok(())
}

#[test]
fn only_uber_shaper_slam_cannot_be_evaded() -> TestResult {
    let evasion = [("Evasion", "BASE", json!(5000.0))];
    let pinnacle = with_preset(&evasion, "Shaper Slam", "Pinnacle")?;
    assert!(pinnacle.stat("MeleeEvadeChance") > 0.0);
    let uber = with_preset(&evasion, "Shaper Slam", "Uber")?;
    assert_eq!(uber.stat("MeleeEvadeChance"), 0.0);
    Ok(())
}

#[test]
fn shaper_beam_deals_its_preset_damage_as_degen() -> TestResult {
    let out = with_preset(&[], "Shaper Beam", "Pinnacle")?;
    assert_eq!(out.stat("totalEnemyDamageIn"), 0.0);
    // The level table gives 100 base damage per type multiplier.
    let mut total = 0.0;
    for (kind, damage) in [("Lightning", 1259.0), ("Cold", 914.0), ("Fire", 1114.0)] {
        let degen = damage * out.stat(&format!("{kind}TakenDotMult"));
        assert!(degen > 0.0);
        assert_close(out.stat(&format!("{kind}EnemyDegen")), degen);
        total += degen;
    }
    assert_close(out.stat("TotalDegen"), total);
    assert_close(
        out.stat("ComprehensiveNetLifeRegen"),
        out.stat("LifeRegenRecovery") - total,
    );
    Ok(())
}

#[test]
fn a_boss_skill_does_not_replace_the_entered_damage() -> TestResult {
    let [skill, tier] = preset("Eater Beam", "Pinnacle");
    let damage = |inputs: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let config = [&[skill.as_str(), tier.as_str()], inputs].concat();
        Ok(with_mods(&[], &config)?.stat("LightningEnemyDamage"))
    };
    let crit = r#"<Input name="enemyCritChance" number="0"/>"#;
    // The default 70% roll gives 2920, and a saved placeholder has no effect.
    let placeholder = r#"<Placeholder name="enemyLightningDamage" number="5000"/>"#;
    assert_close(damage(&[crit, placeholder])?, 2920.0);
    let entered = r#"<Input name="enemyLightningDamage" number="5000"/>"#;
    assert_close(damage(&[crit, entered])?, 5000.0);
    Ok(())
}

#[test]
fn critical_hits_of_the_enemy_ignite_the_player() -> TestResult {
    let degen = |chance: u32| -> Result<f64, Box<dyn std::error::Error>> {
        let input = format!(r#"<Input name="enemyCritChance" number="{chance}"/>"#);
        let damage = r#"<Input name="enemyFireDamage" number="1000"/>"#;
        Ok(with_mods(&[], &[&input, damage])?.stat("FireEnemyDegen"))
    };
    assert!(degen(20)? > 0.0);
    // A chance of 10% or less does not count.
    assert_eq!(degen(10)?, 0.0);
    Ok(())
}
