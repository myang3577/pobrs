//! Map affixes of the config, and other rules about ailments and hits that they use.

use pob_poe1::calc::Poe1CalcOutput;

use crate::calc::fixtures::{START_NODE, assert_close, rusted_sword};
use crate::{Spec, TestResult, run};

type Output = Result<Poe1CalcOutput, Box<dyn std::error::Error>>;

fn attack(config: &[&str]) -> Output {
    let spec = Spec {
        gear: &rusted_sword(),
        skill: true,
        config,
        ..Spec::default()
    };
    run(&spec, &[START_NODE])
}

/// Calculates an attack in a red map with `affix`, which is a choice of `option`. The player has 10
/// Withered stacks, if an affix withers.
fn in_map(option: &str, affix: &str) -> Output {
    attack(&[
        r#"<Input name="multiplierMapModTier" string="HIGH"/>"#,
        r#"<Input name="enemyDamageType" string="Melee"/>"#,
        r#"<Input name="multiplierWitheredStackCountSelf" number="10"/>"#,
        r#"<Input name="enemyPhysicalDamage" number="1000"/>"#,
        &format!(r#"<Input name="{option}" string="{affix}"/>"#),
    ])
}

fn without_affix() -> Output {
    in_map("MapPrefix1", "None")
}

#[test]
fn the_enemy_avoids_elemental_ailments() -> TestResult {
    assert_eq!(without_affix()?.stat("MainHand.ChillChanceOnHit"), 100.0);
    let out = in_map("MapSuffix1", "of Insulation")?;
    assert_close(out.stat("MainHand.ChillChanceOnHit"), 30.0);
    Ok(())
}

#[test]
fn only_critical_strikes_inflict_ailments_in_the_crit_mode() -> TestResult {
    let out = attack(&[r#"<Input name="ailmentMode" string="CRIT"/>"#])?;
    assert_eq!(out.stat("MainHand.ChillChanceOnHit"), 0.0);
    assert_eq!(out.stat("MainHand.ChillChanceOnCrit"), 100.0);
    Ok(())
}

#[test]
fn the_enemy_deals_more_damage_with_critical_strikes() -> TestResult {
    let multiplier =
        |out: &Poe1CalcOutput| (out.stat("EnemyCritEffect") - 1.0) / out.stat("EnemyCritChance");
    let added = multiplier(&in_map("MapSuffix1", "of Deadliness")?) - multiplier(&without_affix()?);
    assert_close(added * 10_000.0, 45.0);
    Ok(())
}

#[test]
fn wither_increases_the_chaos_damage_that_the_player_takes() -> TestResult {
    let plain = without_affix()?.stat("ChaosAttackTakenHitMult");
    let out = in_map("MapPrefix1", "Profane")?;
    // 10 stacks of 6%.
    assert_close(out.stat("ChaosAttackTakenHitMult"), plain + 0.6);
    Ok(())
}

#[test]
fn impale_adds_physical_damage_to_the_hits_of_the_enemy() -> TestResult {
    let plain = without_affix()?.stat("PhysicalTakenHit");
    let out = in_map("MapPrefix1", "Impaling")?;
    // Five stacks of 10% with a chance of 60%.
    assert_close(out.stat("PhysicalTakenHit"), plain * 1.3);
    Ok(())
}
