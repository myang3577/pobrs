//! Impales that the enemy inflicts on the player, as the client keyword `Impale` describes them.

use pob_data_gen::constants::Poe2Constants;
use pob_poe2::calc::CalcOutput;
use serde_json::json;

use crate::common::builders::num;
use crate::common::client_constants::eval_with_constants;
use crate::common::{fire_spell, gem_slot};

/// Physical damage of the enemy hit.
const DAMAGE: f64 = 1000.0;

/// A build that takes `DAMAGE` physical damage of the category `category`, with the custom
/// modifiers `mods`, after `change` edits the constants.
fn eval_with(
    category: &str,
    mods: &[&str],
    change: impl FnOnce(&mut Poe2Constants),
) -> Result<CalcOutput, String> {
    let zero = ["Fire", "Cold", "Lightning", "Chaos"]
        .map(|kind| format!(r#"<Input name="enemy{kind}Damage" number="0"/>"#))
        .concat();
    let config = format!(
        r#"<CustomModifierBlock title="T" enabled="true">{}</CustomModifierBlock>
        <Input name="enemyDamageType" string="{category}"/>
        <Input name="enemyCritChance" number="0"/>
        <Input name="enemyPhysicalDamage" number="{DAMAGE}"/>{zero}"#,
        mods.join("\n")
    );
    eval_with_constants(
        &json!([fire_spell("TestSpell", 1.0, 1.0)]),
        (&gem_slot("TestSpell", false), &config),
        change,
    )
}

/// The physical damage taken from one hit of the category `category`.
fn taken(category: &str, mods: &[&str]) -> Result<f64, String> {
    let out = eval_with(category, mods, |_| {})?;
    assert_eq!(num(&out, "PhysicalTakenDamage")?, DAMAGE);
    num(&out, "PhysicalTakenHit")
}

fn assert_near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
}

const IMPALE: &str = "Nearby Enemies have 100% chance to Impale Enemies on Hit";

/// One attack hit extracts one Impale, which stores 30% of the physical damage.
#[test]
fn an_attack_hit_extracts_one_impale() -> Result<(), String> {
    assert_near(taken("Melee", &[])?, DAMAGE);
    assert_near(taken("Melee", &[IMPALE])?, 1300.0);
    assert_near(taken("Projectile", &[IMPALE])?, 1300.0);
    // Half of the hits of the category "Average" are attacks.
    assert_near(taken("Average", &[IMPALE])?, 1150.0);
    // A spell hit extracts none.
    assert_near(taken("Spell", &[IMPALE])?, DAMAGE);

    let half = "Nearby Enemies have 50% chance to Impale Enemies on Hit";
    assert_near(taken("Melee", &[half])?, 1150.0);
    // A chance over 100% does not add a second Impale.
    assert_near(taken("Melee", &[IMPALE, half])?, 1300.0);
    Ok(())
}

/// The chance to avoid Impales is a percentage.
#[test]
fn avoided_impales_add_no_damage() -> Result<(), String> {
    let avoid = |percent: u32| format!("{percent}% chance to Avoid being Impaled");
    assert_near(taken("Melee", &[IMPALE, &avoid(50)])?, 1150.0);
    assert_near(taken("Melee", &[IMPALE, &avoid(100)])?, DAMAGE);
    Ok(())
}

/// The stored damage is added to the hit before the mitigation, so armour is less effective
/// against the larger hit, and the modifiers to damage taken apply to it.
#[test]
fn stored_damage_is_mitigated_with_the_hit() -> Result<(), String> {
    let mods = ["+1000 to Armour", "10% reduced Damage taken"];
    let out = eval_with("Melee", &mods, |_| {})?;
    let armour = num(&out, "Armour")?;
    assert!(armour > 0.0);
    let mitigated = |raw: f64| {
        let reduction = (100.0 * armour / (armour + 10.0 * raw)).round();
        raw * (1.0 - reduction / 100.0) * 0.9
    };
    assert_near(num(&out, "PhysicalTakenHit")?, mitigated(DAMAGE));
    assert_near(
        taken("Melee", &[mods[0], mods[1], IMPALE])?,
        mitigated(1.3 * DAMAGE),
    );
    Ok(())
}

/// `ImpalePercentage` and `ImpaleMaximumStacks` give the stored share and the limit.
#[test]
fn impales_follow_the_client_constants() -> Result<(), String> {
    let hit = |share: f64, limit: f64| -> Result<f64, String> {
        let out = eval_with("Melee", &[IMPALE], |constants| {
            constants.game_constants.impale_percentage = share;
            constants.game_constants.impale_maximum_stacks = limit;
        })?;
        num(&out, "PhysicalTakenHit")
    };
    assert_near(hit(0.3, 20.0)?, 1300.0);
    assert_near(hit(0.5, 20.0)?, 1500.0);
    assert_near(hit(0.3, 0.0)?, DAMAGE);
    Ok(())
}
