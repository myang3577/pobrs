//! Boss skills, and damage over time from the enemy.

use super::condition_effects::eval;
use crate::common::builders::num;

#[test]
fn a_boss_skill_sets_the_options_without_an_input() -> Result<(), String> {
    let out = eval(
        r#"<Input name="presetBossSkills" string="Sirus Meteor"/>
        <Input name="enemyDamageRollRange" number="0"/>
        <Input name="enemyCritChance" number="0"/>
        <Input name="enemySpeed" number="900"/>
        <Input name="enemyDamageType" string="DamageOverTime"/>"#,
    )?;
    // The level table gives 100 base damage, and the lowest Meteor roll gives 2818. It converts
    // three quarters of its damage.
    for kind in ["Physical", "Fire", "Lightning", "Chaos"] {
        assert_eq!(num(&out, &format!("{kind}EnemyDamage"))?, 704.5, "{kind}");
    }
    assert_eq!(num(&out, "ColdEnemyDamage")?, 0.0);
    assert_eq!(num(&out, "FireEnemyPen")?, 0.0);
    assert_eq!(num(&out, "enemySkillTime")?, 0.9);
    Ok(())
}

#[test]
fn only_an_uber_shaper_slam_is_unavoidable() -> Result<(), String> {
    let evade = |tier: &str| {
        let out = eval(&format!(
            r#"<Input name="presetBossSkills" string="Shaper Slam"/>
            <Input name="enemyIsBoss" string="{tier}"/>
            <Input name="customMods" string="+5000 to Evasion Rating"/>"#
        ))?;
        num(&out, "MeleeEvadeChance")
    };
    assert!(evade("Pinnacle")? > 0.0);
    assert_eq!(evade("Uber")?, 0.0);
    Ok(())
}

#[test]
fn a_skill_with_damage_over_time_degenerates_the_player() -> Result<(), String> {
    let out = eval(r#"<Input name="presetBossSkills" string="Shaper Beam"/>"#)?;
    let mut total = 0.0;
    for (kind, damage) in [("Lightning", 1259.0), ("Cold", 914.0), ("Fire", 1114.0)] {
        let degen = damage * num(&out, &format!("{kind}TakenDotMult"))?;
        assert!((num(&out, &format!("{kind}EnemyDegen"))? - degen).abs() < 1e-6);
        total += degen;
    }
    assert!((num(&out, "TotalDegen")? - total).abs() < 1e-6);
    let net = num(&out, "ComprehensiveNetLifeRegen")?;
    assert!(net < num(&out, "LifeRegenRecovery")?, "{net}");
    Ok(())
}

#[test]
fn critical_hits_of_the_enemy_ignite_the_player() -> Result<(), String> {
    let degen = |chance: u32| -> Result<Option<f64>, String> {
        let out = eval(&format!(
            r#"<Input name="enemyCritChance" number="{chance}"/>"#
        ))?;
        Ok(out.number("FireEnemyDegen"))
    };
    assert!(degen(20)?.is_some_and(|fire| fire > 0.0));
    // A chance of 10% or less does not count.
    assert_eq!(degen(10)?, None);
    Ok(())
}
