//! Buffs and attributes of the character that change its damage and speed.

use super::eval_skill;
use crate::common::builders::num;
use crate::common::fire_spell;

#[test]
fn soul_eater_gives_cast_speed_for_each_soul() -> Result<(), String> {
    let bolt = fire_spell("Bolt", 100.0, 100.0);
    let speed = |mods: &[&str], souls: u32| -> Result<f64, String> {
        let config = format!(r#"<Input name="multiplierSoulEater" number="{souls}"/>"#);
        num(&eval_skill(&bolt, mods, &config)?, "Speed")
    };
    assert_eq!(speed(&[], 4)?, 1.0);
    assert_eq!(speed(&["Soul Eater"], 4)?, 1.04);
    // The limit is 50 souls.
    assert_eq!(speed(&["Soul Eater"], 60)?, 1.5);
    Ok(())
}

#[test]
fn minion_damage_can_apply_to_the_character() -> Result<(), String> {
    let bolt = fire_spell("Bolt", 100.0, 100.0);
    let minions = "20% increased Minion Damage";
    let line = "Increases and Reductions to Minion Damage also affect you";
    assert_eq!(
        num(&eval_skill(&bolt, &[minions], "")?, "AverageHit")?,
        100.0
    );
    let out = eval_skill(&bolt, &[minions, line], "")?;
    assert_eq!(num(&out, "AverageHit")?, 120.0);
    let half = format!("{line} at 50% of their value");
    let out = eval_skill(&bolt, &[minions, &half], "")?;
    assert_eq!(num(&out, "AverageHit")?, 110.0);
    Ok(())
}

#[test]
fn damage_can_scale_with_the_lowest_attribute() -> Result<(), String> {
    // The character has 7 Strength, 7 Dexterity, and 15 Intelligence.
    let mods = [
        "10% increased Damage per 10 of your lowest Attribute",
        "+20 to Strength",
    ];
    let bolt = fire_spell("Bolt", 100.0, 100.0);
    assert_eq!(num(&eval_skill(&bolt, &mods, "")?, "AverageHit")?, 100.0);
    let mods = [mods[0], mods[1], "+20 to Dexterity", "+10 to Intelligence"];
    assert_eq!(num(&eval_skill(&bolt, &mods, "")?, "AverageHit")?, 120.0);
    Ok(())
}

#[test]
fn conditions_compare_two_attributes() -> Result<(), String> {
    let bolt = fire_spell("Bolt", 100.0, 100.0);
    let line = "Cannot be Ignited if Strength is higher than Dexterity";
    let avoid = |mods: &[&str]| num(&eval_skill(&bolt, mods, "")?, "IgniteAvoidChance");
    assert_eq!(avoid(&[line])?, 0.0);
    assert_eq!(avoid(&[line, "+1 to Strength"])?, 100.0);
    Ok(())
}

#[test]
fn unarmed_characters_get_the_bonuses_of_no_weapon() -> Result<(), String> {
    let bolt = fire_spell("Bolt", 100.0, 100.0);
    let line = "Adds 10 to 10 Lightning Damage to Spells while Unarmed";
    let out = eval_skill(&bolt, &[line], "")?;
    assert_eq!(num(&out, "LightningHitAverage")?, 10.0);
    Ok(())
}

#[test]
fn satiated_stacks_give_life_and_extra_physical_damage() -> Result<(), String> {
    let bolt = fire_spell("Bolt", 100.0, 100.0);
    let satiated = "Gain 1 Satiated each second while standing on Blood Ground";
    let eval = |mods: &[&str], stacks: u32| {
        let config = format!(r#"<Input name="multiplierSatiated" number="{stacks}"/>"#);
        eval_skill(&bolt, mods, &config)
    };
    let max_bonus = "50% increased Cast Speed while at maximum Satiated";
    let without = eval(&[max_bonus], 10)?;
    let five = eval(&[satiated, max_bonus], 5)?;
    let full = eval(&[satiated, max_bonus], 20)?;
    assert_eq!(num(&without, "AverageHit")?, 100.0);
    // The armour of the enemy reduces the extra physical damage.
    let hit = num(&full, "AverageHit")?;
    assert!(num(&five, "AverageHit")? > 100.0 && hit > num(&five, "AverageHit")?);
    // The limit is 10 stacks.
    assert_eq!(num(&eval(&[satiated], 10)?, "AverageHit")?, hit);
    assert!(num(&full, "Life")? > num(&without, "Life")?);
    assert_eq!(num(&five, "Speed")?, 1.0);
    assert_eq!(num(&full, "Speed")?, 1.5);
    Ok(())
}
