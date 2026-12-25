//! Abyssal Wasting on the enemy, which gives the player and the enemy the modifiers of other lines.

use super::{Build, Group, num};

const SIGNET: &str = "Rarity: RARE\nDoom Loop\nAbyssal Signet\nImplicits: 1\n\
    Inflict Abyssal Wasting on Hit";

fn stat(name: &str, items: &[(&'static str, &'static str)], mods: &[&str]) -> Result<f64, String> {
    let result = Build::new(&[Group::new(&[("Fireball", 20)])])
        .items(items)
        .custom_mods(mods)
        .calculate()?;
    num(&result, name)
}

#[test]
fn abyssal_wasting_grants_modifiers_only_when_the_skill_inflicts_it() -> Result<(), String> {
    let line = ["100% increased Accuracy Rating against Enemies affected by Abyssal Wasting"];
    let base = stat("Accuracy", &[], &[])?;
    assert_eq!(stat("Accuracy", &[], &line)?, base);
    assert_eq!(stat("Accuracy", &[("Ring 1", SIGNET)], &line)?, base * 2.0);
    Ok(())
}

#[test]
fn the_magnitude_scales_the_resistance_that_abyssal_wasting_lowers() -> Result<(), String> {
    let damage = |mods: &[&str]| stat("AverageDamage", &[("Ring 1", SIGNET)], mods);
    let resistance = "Abyssal Wasting also applies -10% to Fire Resistance";
    let magnitude = "100% increased Magnitude of Abyssal Wasting you inflict";
    let base = damage(&[])?;
    let wasted = damage(&[resistance])? - base;
    let doubled = damage(&[resistance, magnitude])? - base;
    assert!(wasted > 0.0);
    assert!((doubled - wasted * 2.0).abs() < 0.05, "{doubled} {wasted}");
    Ok(())
}

#[test]
fn abyssal_wasting_implies_a_condition_of_the_enemy() -> Result<(), String> {
    let line = ["Abyssal Wasting you inflict also prevents targets from dealing Critical Hits"];
    assert!(stat("EnemyCritChance", &[], &line)? > 0.0);
    assert_eq!(stat("EnemyCritChance", &[("Ring 1", SIGNET)], &line)?, 0.0);
    Ok(())
}
