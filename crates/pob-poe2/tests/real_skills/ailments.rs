//! Gas Cloud and Necrotic Poison, fake hit ailments, and the poisons of each hand
//! (`TestDebuffs_spec.lua`).

use super::{Build, Group, near, num};

/// A weak dagger in the main hand and a strong dagger in the off hand.
const UNEQUAL_DAGGERS: [(&str, &str); 2] = [
    ("Weapon 1", "Rarity: NORMAL\nSimple Dagger"),
    ("Weapon 2", "Rarity: NORMAL\nMoon Dagger"),
];

#[test]
fn full_dps_adds_the_weaker_hand_of_dual_wield_necrotic_poison() -> Result<(), String> {
    let out = Build::new(&[Group::new(&[("Viper's Bite", 20)])
        .stat_set(2)
        .in_full_dps(2)])
    .items(&UNEQUAL_DAGGERS)
    .custom_mods(&["100% chance to Poison on Hit"])
    .calculate()?;
    assert!(num(&out, "PoisonStacksMax")?.is_infinite());
    let main = num(&out, "MainHand.PoisonDPS")?;
    let off = num(&out, "OffHand.PoisonDPS")?;
    assert!(off > main, "{main} {off}");
    // No share of infinite stacks uses the stronger hand (`combineStat` "CHANCE_AILMENT").
    near(num(&out, "PoisonDPS")?, main)?;
    near(num(&out, "TotalPoisonDPS")?, f64::midpoint(main, off))?;
    near(num(&out, "FullDPS")?, 2.0 * (num(&out, "TotalDPS")? + main))
}

#[test]
fn viper_strike_gains_an_extra_poison_stack_only_while_dual_wielding() -> Result<(), String> {
    let group = [Group::new(&[("Viper Strike", 20)])];
    for (hands, stacks) in [(1, 1.0), (2, 2.0)] {
        let out = Build::new(&group)
            .items(&UNEQUAL_DAGGERS[..hands])
            .calculate()?;
        assert_eq!(num(&out, "PoisonStacksMax")?, stacks);
    }
    Ok(())
}

#[test]
fn full_dps_counts_only_the_strongest_gas_cloud_alongside_regular_poison() -> Result<(), String> {
    let gas = Group::new(&[("Gas Arrow", 20)]).stat_set(2).in_full_dps(1);
    let regular = Group::new(&[("Poisonburst Arrow", 20)])
        .stat_set(2)
        .in_full_dps(1);
    let mods = [
        "Targets can be affected by +3 of your Poisons at the same time",
        "Adds 100 to 200 Fire Damage to Attacks",
        "100% chance to Bleed on Hit",
        "100% chance to Poison on Hit",
    ];
    let build = |groups: &[Group], main_group, extra: &[&str]| {
        let lines: Vec<&str> = mods.iter().chain(extra).copied().collect();
        Build::new(groups)
            .items(&[("Weapon 1", "Rarity: NORMAL\nWarmonger Bow")])
            .main_group(main_group)
            .custom_mods(&lines)
            .calculate()
    };
    let cloud = build(std::slice::from_ref(&gas), 1, &[])?;
    assert_eq!(num(&cloud, "PoisonStacksMax")?, 1.0);
    let cloud_dps = num(&cloud, "PoisonDPS")?;
    assert!(cloud_dps > 0.0);
    assert_eq!(cloud.output.number("IgniteDPS").unwrap_or(0.0), 0.0);
    assert_eq!(cloud.output.number("BleedDPS").unwrap_or(0.0), 0.0);

    let faster = build(
        std::slice::from_ref(&gas),
        1,
        &["100% increased Attack Speed"],
    )?;
    assert!(num(&faster, "Speed")? > num(&cloud, "Speed")?);
    near(num(&faster, "PoisonDPS")?, cloud_dps)?;

    let both = build(&[gas.clone(), gas.clone(), regular], 3, &[])?;
    assert_eq!(num(&both, "PoisonStacksMax")?, 4.0);
    near(num(&both, "FullDPS")?, cloud_dps + num(&both, "PoisonDPS")?)?;

    let hit = build(&[gas.stat_set(1)], 1, &[])?;
    for ailment in ["IgniteDPS", "BleedDPS", "PoisonDPS"] {
        assert!(num(&hit, ailment)? > 0.0, "{ailment}");
    }
    Ok(())
}

#[test]
fn explosive_spear_ignites_only_with_its_frenzy_charged_fake_hit() -> Result<(), String> {
    let out = Build::new(&[Group::new(&[("Explosive Spear", 20)]).stat_set(3)])
        .items(&[("Weapon 1", "Rarity: NORMAL\nHardwood Spear")])
        .custom_mods(&[
            "Adds 100 to 200 Chaos Damage to Attacks",
            "100% chance to Poison on Hit",
        ])
        .calculate()?;
    assert!(num(&out, "IgniteDPS")? > 0.0);
    assert_eq!(num(&out, "TotalDPS")?, 0.0);
    assert_eq!(out.output.number("PoisonDPS").unwrap_or(0.0), 0.0);
    Ok(())
}

#[test]
fn necrotic_poison_ignores_the_configured_poison_stacks_in_its_breakdown() -> Result<(), String> {
    let out = Build::new(&[Group::new(&[("Viper's Bite", 20)]).stat_set(2)])
        .items(&UNEQUAL_DAGGERS[..1])
        .custom_mods(&["100% chance to Poison on Hit"])
        .config(r#"<Input name="multiplierPoisonOnEnemy" number="4"/>"#)
        .calcs()
        .calculate()?;
    let lines = out
        .output
        .breakdowns
        .as_ref()
        .and_then(|b| b.get("PoisonStackPotential"))
        .ok_or("no PoisonStackPotential breakdown")?
        .lines
        .join("\n");
    assert!(!lines.contains("config override"), "{lines}");
    assert!(lines.contains("chance to hit"), "{lines}");
    Ok(())
}

#[test]
fn unbound_avatar_applies_to_comet_only_while_unbound_and_respects_elemental_focus()
-> Result<(), String> {
    let build = |groups: &[Group], unbound: bool| {
        let mut b = Build::new(groups).class("Monk", 10, 2).nodes(&[64031]); // ...and I Shall Rage
        if unbound {
            b = b.config(r#"<Input name="Unbound" boolean="true"/>"#);
        }
        b.calculate()
    };
    let comet = [Group::new(&[("Comet", 20)])];
    let base = build(&comet, false)?;
    let base_hit = num(&base, "AverageHit")?;
    assert!(base_hit > 0.0);
    assert_eq!(base.output.number("ShockChanceOnHit").unwrap_or(0.0), 0.0);

    let unbound = build(&comet, true)?;
    let unbound_hit = num(&unbound, "AverageHit")?;
    assert!(
        (unbound_hit / base_hit - 1.5).abs() <= 0.001,
        "{unbound_hit} / {base_hit}"
    );
    assert!(unbound.output.number("ShockChanceOnHit").unwrap_or(0.0) > 0.0);
    assert!(unbound.output.number("IgniteDPS").unwrap_or(0.0) > 0.0);

    let focused = build(
        &[Group::new(&[("Comet", 20), ("Elemental Focus", 1)])],
        true,
    )?;
    assert!(num(&focused, "AverageHit")? > unbound_hit);
    assert_eq!(
        focused.output.number("ShockChanceOnHit").unwrap_or(0.0),
        0.0
    );
    assert_eq!(focused.output.number("IgniteDPS").unwrap_or(0.0), 0.0);
    Ok(())
}

#[test]
fn swift_affliction_separates_skill_and_ailment_duration_penalties() -> Result<(), String> {
    // Both skills have 50% reduced and 20% less skill duration. Only Poisonburst applies these
    // to its poison as well.
    for (gem, poison_duration) in [
        ("Poisonburst Arrow", 4.0 * 0.5 * 0.8 * 0.8),
        ("Gas Arrow", 4.0 * 0.8),
    ] {
        let out = Build::new(&[Group::new(&[(gem, 20), ("Swift Affliction I", 1)]).stat_set(2)])
            .items(&[("Weapon 1", "Rarity: NORMAL\nWarmonger Bow")])
            .custom_mods(&["50% reduced Skill Effect Duration"])
            .calculate()?;
        near(num(&out, "DurationMod")?, 0.4)?;
        near(num(&out, "PoisonDuration")?, poison_duration)?;
    }
    Ok(())
}

#[test]
fn radiance_applies_light_radius_increases_and_reductions_to_area_of_effect() -> Result<(), String>
{
    let out = Build::new(&[Group::new(&[("RadiancePlayer", 20)])])
        .custom_mods(&[
            "30% increased Light Radius",
            "10% reduced Light Radius",
            "50% more Light Radius",
            "20% increased Area of Effect",
        ])
        .calculate()?;
    assert_eq!(num(&out, "AverageHit")?, 0.0);
    assert_eq!(num(&out, "IgniteChance")?, 100.0);
    let ignite_dps = num(&out, "IgniteDPS")?;
    assert!(ignite_dps > 0.0);
    near(ignite_dps, num(&out, "CombinedDPS")?)?;
    near(num(&out, "AreaOfEffectMod")?, 1.4)
}

#[test]
fn radiant_grief_applies_light_radius_to_all_ignites_and_only_radiance_area() -> Result<(), String>
{
    let helmet = "\
Rarity: UNIQUE
Radiant Grief
Lace Hood
Implicits: 1
Grants Skill: Level 20 Radiance
30% increased Light Radius
Increases and Reductions to Light Radius also apply to Ignite Magnitude";
    let base_mods = [
        "10% reduced Light Radius",
        "50% more Light Radius",
        "20% increased Area of Effect",
    ];
    let radiance = Build::new(&[])
        .items(&[("Helmet", helmet)])
        .custom_mods(&base_mods)
        .calculate()?;
    assert_eq!(num(&radiance, "AverageHit")?, 0.0);
    assert_eq!(num(&radiance, "IgniteChance")?, 100.0);
    let ignite_dps = num(&radiance, "IgniteDPS")?;
    assert!(ignite_dps > 0.0);
    near(ignite_dps, num(&radiance, "CombinedDPS")?)?;
    near(num(&radiance, "IgniteMagnitudeEffect")?, 1.2)?;
    near(num(&radiance, "AreaOfEffectMod")?, 1.4)?;

    let firestorm = Build::new(&[Group::new(&[("Firestorm", 20)])])
        .items(&[("Helmet", helmet)])
        .main_group(1)
        .custom_mods(&base_mods)
        .calculate()?;
    near(num(&firestorm, "IgniteMagnitudeEffect")?, 1.2)?;
    near(num(&firestorm, "AreaOfEffectMod")?, 1.2)?;

    let mut with_area_conv = base_mods.to_vec();
    with_area_conv.push(
        "Increases and Reductions to Light Radius also apply to Area of Effect at 40% of their value",
    );
    let firestorm_area = Build::new(&[Group::new(&[("Firestorm", 20)])])
        .items(&[("Helmet", helmet)])
        .main_group(1)
        .custom_mods(&with_area_conv)
        .calculate()?;
    near(num(&firestorm_area, "AreaOfEffectMod")?, 1.28)
}
