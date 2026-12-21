//! Leech and gain on hit of skills with fake hits (`TestLeech_spec.lua`).

use super::{Build, Group, num};

#[test]
fn fake_hits_do_not_leech_or_gain_on_hit() -> Result<(), String> {
    let calculate = |stat_set| {
        Build::new(&[Group::new(&[("Gas Arrow", 10)]).stat_set(stat_set)])
            .items(&[(
                "Weapon 1",
                "Rarity: RARE\nTest Bow\nCrude Bow\nQuality: 0\nAdds 200 to 200 Physical Damage",
            )])
            .config(r#"<Input name="enemyLevel" number="1"/>"#)
            .custom_mods(&[
                "Leech 5% of Physical Damage as Life",
                "Leech 5% of Physical Damage as Mana",
                "Leech 5% of Physical Damage as Energy Shield",
                "Gain 10 Life per Enemy Hit with Attacks",
            ])
            .calculate()
    };
    let arrow = calculate(1)?;
    assert!(num(&arrow, "LifeLeechRateTotal")? > 0.0);
    assert_eq!(num(&arrow, "LifeOnHit")?, 10.0);
    // The Gas Cloud stat set has a fake hit.
    let gas = calculate(2)?;
    for output in [
        "LifeLeechRateTotal",
        "LifeLeechAmountTotal",
        "ManaLeechRateTotal",
        "EnergyShieldLeechRateTotal",
        "LifeOnHit",
    ] {
        assert_eq!(gas.output.number(output).unwrap_or(0.0), 0.0, "{output}");
    }
    Ok(())
}
