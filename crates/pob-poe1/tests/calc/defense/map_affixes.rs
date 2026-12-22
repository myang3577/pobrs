//! Map affixes of the config, and other rules about ailments and hits that they use.

use pob_data_gen::constants::Poe1Constants;
use pob_poe1::calc::Poe1CalcOutput;

use crate::calc::fixtures::{START_NODE, assert_close, eval_main, rusted_sword};
use crate::{Spec, TestResult, constants, data};

type Output = Result<Poe1CalcOutput, Box<dyn std::error::Error>>;

fn attack(config: &[&str]) -> Output {
    attack_with(&constants()?, config)
}

fn attack_with(consts: &Poe1Constants, config: &[&str]) -> Output {
    let spec = Spec {
        gear: &rusted_sword(),
        skill: true,
        config,
        ..Spec::default()
    };
    eval_main(&data()?, consts, &spec, &[START_NODE])
}

/// Calculates an attack in a red map with `affix`, which is a choice of `option`. The player has 10
/// Withered stacks, if an affix withers.
fn in_map(option: &str, affix: &str) -> Output {
    in_map_with(&constants()?, option, affix)
}

/// Like [`in_map`], with the game constants `consts`.
fn in_map_with(consts: &Poe1Constants, option: &str, affix: &str) -> Output {
    attack_with(
        consts,
        &[
            r#"<Input name="multiplierMapModTier" string="HIGH"/>"#,
            r#"<Input name="enemyDamageType" string="Melee"/>"#,
            r#"<Input name="multiplierWitheredStackCountSelf" number="10"/>"#,
            r#"<Input name="enemyPhysicalDamage" number="1000"/>"#,
            &format!(r#"<Input name="{option}" string="{affix}"/>"#),
        ],
    )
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

#[test]
fn the_enemy_impales_with_the_client_monster_impale_stacks() -> TestResult {
    let mut consts = constants()?;
    consts.monster.impaled_debuff_number_of_reflected_hits = 3.0;
    let plain = in_map_with(&consts, "MapPrefix1", "None")?.stat("PhysicalTakenHit");
    let out = in_map_with(&consts, "MapPrefix1", "Impaling")?;
    // Three stacks of 10% with a chance of 60%.
    assert_close(out.stat("PhysicalTakenHit"), plain * 1.18);
    Ok(())
}

#[test]
fn enemy_crit_ignites_use_the_client_monster_crit_dot_multiplier() -> TestResult {
    let degen = |multiplier: f64| -> Result<(f64, f64), Box<dyn std::error::Error>> {
        let mut consts = constants()?;
        consts.monster.critical_ailment_dot_multiplier = multiplier;
        let out = attack_with(
            &consts,
            &[
                r#"<Input name="enemyFireDamage" number="1000"/>"#,
                r#"<Input name="enemyCritChance" number="50"/>"#,
            ],
        )?;
        Ok((out.stat("FireEnemyDegen"), out.stat("EnemyCritChance")))
    };
    let (without, crit_chance) = degen(0.0)?;
    assert!(without > 0.0 && crit_chance > 0.0);
    for multiplier in [30.0, 100.0] {
        let (with, _) = degen(multiplier)?;
        assert_close(
            with / without,
            1.0 + crit_chance / 100.0 * multiplier / 100.0,
        );
    }
    Ok(())
}

#[test]
fn enemy_ailments_deal_the_client_monster_ailment_damage() -> TestResult {
    let degen = |ignite: f64, poison: f64| -> Result<[f64; 2], Box<dyn std::error::Error>> {
        let mut consts = constants()?;
        consts.monster.ignite_damage_final = ignite;
        consts.monster.poison_damage_final = poison;
        let burning = attack_with(
            &consts,
            &[
                r#"<Input name="enemyFireDamage" number="1000"/>"#,
                r#"<Input name="enemyCritChance" number="50"/>"#,
            ],
        )?;
        let venom = in_map_with(&consts, "MapSuffix1", "of Venom")?;
        Ok([
            burning.stat("FireEnemyDegen"),
            venom.stat("ChaosEnemyDegen"),
        ])
    };
    let [fire, chaos] = degen(0.0, 0.0)?;
    assert!(fire > 0.0 && chaos > 0.0);
    let [ignite, poison] = degen(-72.0, -50.0)?;
    assert_close(ignite, fire * 0.28);
    assert_close(poison, chaos * 0.5);
    Ok(())
}
