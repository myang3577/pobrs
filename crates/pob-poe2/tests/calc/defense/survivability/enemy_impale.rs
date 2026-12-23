//! Impales that the enemy inflicts on the player, as the client keyword `Impale` describes them.

use pob_poe2::calc::CalcOutput;
use serde_json::json;

use crate::common::builders::num;
use crate::common::client_constants::eval_with_constants;
use crate::common::{fire_spell, gem_slot};

/// Physical damage of the enemy hit.
const DAMAGE: f64 = 1000.0;

const IMPALE: &str = "Nearby Enemies have 100% chance to Impale Enemies on Hit";

/// A build that takes `DAMAGE` physical damage of the category `category`, with the custom
/// modifiers `mods`.
fn eval(category: &str, mods: &[&str]) -> Result<CalcOutput, String> {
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
        |_| {},
    )
}

/// "Hits that can inflict Impale cannot Extract Impale", so an enemy with a chance to impale does
/// not add the stored damage of its Impales to its own hits.
#[test]
fn an_enemy_that_impales_extracts_no_impale() -> Result<(), String> {
    let half = "Nearby Enemies have 50% chance to Impale Enemies on Hit";
    for category in ["Melee", "Projectile", "Average", "Spell"] {
        let base = eval(category, &[])?;
        assert_eq!(num(&base, "PhysicalTakenHit")?, DAMAGE, "{category}");
        for chance in [half, IMPALE] {
            let out = eval(category, &[chance])?;
            for key in ["PhysicalTakenHit", "totalTakenHit", "TotalEHP"] {
                assert_eq!(num(&out, key)?, num(&base, key)?, "{category} {key}");
            }
        }
    }
    Ok(())
}

/// The chance to avoid Impales is a percentage, and an output of its own.
#[test]
fn impale_avoidance_is_a_percentage() -> Result<(), String> {
    let out = eval("Melee", &[IMPALE, "50% chance to Avoid being Impaled"])?;
    assert_eq!(num(&out, "ImpaleAvoidChance")?, 50.0);
    assert_eq!(num(&out, "PhysicalTakenHit")?, DAMAGE);
    Ok(())
}
