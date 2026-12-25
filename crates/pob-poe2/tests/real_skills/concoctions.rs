//! Concoction skills: unarmed replacement, bleed aggravation, Mini Flasks, Acidic Gas Cloud,
//! Fulminating Shock, and Shattering Exposure (`TestAttacks_spec.lua`, `TestAilments_spec.lua`,
//! `TestDebuffs_spec.lua`).

use pob_poe2::calc::group_active_skill_entries;

use super::{Build, Group, near, num, real_data};

#[test]
fn bleeding_concoction_aggravates_its_own_bleed_without_aggravating_other_attacks()
-> Result<(), String> {
    let groups = [
        Group::new(&[("BleedingConcoctionPlayer", 20)]),
        Group::new(&[("AcidicConcoctionPlayer", 20)]),
    ];
    let base = Build::new(&groups).main_group(1).calculate()?;
    assert_eq!(num(&base, "BleedChance")?, 100.0);
    assert_eq!(num(&base, "BleedMagnitudeEffect")?, 2.0);

    let aggravated = Build::new(&groups)
        .main_group(1)
        .config(r#"<Input name="conditionBleedAggravated" boolean="true"/>"#)
        .calculate()?;
    near(num(&base, "BleedDPS")?, num(&aggravated, "BleedDPS")?)?;

    let other = Build::new(&groups)
        .main_group(2)
        .custom_mods(&["100% chance to Bleed on Hit"])
        .calculate()?;
    assert_eq!(num(&other, "BleedMagnitudeEffect")?, 1.0);
    Ok(())
}

#[test]
fn fulminating_concoction_applies_shock_chance_and_scales_magnitude_with_quality()
-> Result<(), String> {
    let calc = |quality| {
        Build::new(&[Group::new(&[("FulminatingConcoctionPlayer", 20)]).quality(quality)])
            .config(r#"<Input name="conditionEnemyShocked" boolean="true"/>"#)
            .calculate()
    };
    let q0 = calc(0)?;
    let shock_mult = real_data()?
        .constants
        .game_constants
        .shock_chance_multiplier;
    let base_chance =
        num(&q0, "MainHand.LightningHitAverage")? / num(&q0, "EnemyAilmentThreshold")? * shock_mult;
    near(num(&q0, "MainHand.ShockChanceOnHit")?, 3.0 * base_chance)?;
    assert_eq!(num(&q0, "CurrentShock")?, 30.0);

    let q20 = calc(20)?;
    assert_eq!(num(&q20, "CurrentShock")?, 36.0);
    Ok(())
}

#[test]
fn explosive_concoction_uses_own_damage_and_attack_time_while_keeping_added_attack_damage()
-> Result<(), String> {
    let ring = "\
Rarity: Rare
Test Ring
Ruby Ring
Adds 7 to 12 Physical Damage to Attacks
Adds 3 to 5 Fire Damage to Attacks";
    let out = Build::new(&[Group::new(&[("ExplosiveConcoctionPlayer", 1)])])
        .items(&[("Ring 1", ring)])
        .custom_mods(&[
            "Adds 100 to 200 Physical Damage to Unarmed Attacks",
            "100% increased Attack Speed with Unarmed Attacks",
        ])
        .calculate()?;
    assert_eq!(num(&out, "MainHand.PhysicalMinBase")?, 7.0);
    assert_eq!(num(&out, "MainHand.PhysicalMaxBase")?, 12.0);
    assert_eq!(num(&out, "MainHand.FireMinBase")?, 17.0 + 3.0);
    assert_eq!(num(&out, "MainHand.FireMaxBase")?, 25.0 + 5.0);
    let speed = num(&out, "Speed")?;
    assert!((speed - 0.85 / 0.714).abs() <= 1e-4, "{speed}");
    Ok(())
}

#[test]
fn explosive_concoction_mini_flask_shows_dps_and_never_ignites() -> Result<(), String> {
    let flask = Build::new(&[Group::new(&[("ExplosiveConcoctionPlayer", 20)])]).calculate()?;
    assert!(num(&flask, "IgniteDPS")? > 0.0);

    let mini = |quality| {
        let out = Build::new(&[Group::new(&[("ExplosiveConcoctionPlayer", 20)])
            .stat_set(2)
            .quality(quality)])
        .calculate()?;
        assert_eq!(out.output.number("IgniteDPS").unwrap_or(0.0), 0.0);
        let dps = num(&out, "TotalDPS")?;
        assert!(dps > 0.0);
        Ok::<_, String>(dps)
    };
    let base_dps = mini(0)?;
    near(base_dps, mini(20)?)
}

#[test]
fn acidic_concoction_scales_only_gas_cloud_with_poisons_converted() -> Result<(), String> {
    let calc = |part, converted: u32| {
        Build::new(&[Group::new(&[("AcidicConcoctionPlayer", 20)])
            .stat_set(part)
            .quality(20)])
        .config(&format!(
            r#"<Input name="multiplierPoisonOnEnemy" number="5"/>
            <Input name="multiplierPoisonsConverted" number="{converted}"/>"#
        ))
        .calculate()
    };
    let cloud = calc(2, 0)?;
    assert_eq!(num(&cloud, "TotalDPS")?, 0.0);
    assert!(num(&cloud, "PoisonDPS")? > 0.0);
    assert_eq!(num(&cloud, "AreaOfEffectRadius")?, 15.0);

    let boosted = calc(2, 2)?;
    let ratio_diff = (num(&boosted, "PoisonDPS")? - 1.6 * num(&cloud, "PoisonDPS")?).abs();
    assert!(ratio_diff <= 0.2, "{ratio_diff}");
    near(num(&boosted, "AreaOfEffectMod")?, 1.6)?;
    assert_eq!(num(&boosted, "AreaOfEffectRadius")?, 18.0);

    let flask = calc(1, 0)?;
    assert_eq!(num(&flask, "AreaOfEffectRadius")?, 22.0);
    assert!(num(&flask, "TotalDPS")? > 0.0);
    let boosted_flask = calc(1, 2)?;
    near(num(&flask, "TotalDPS")?, num(&boosted_flask, "TotalDPS")?)?;
    assert_eq!(
        num(&flask, "AreaOfEffectRadius")?,
        num(&boosted_flask, "AreaOfEffectRadius")?
    );

    let explosion = calc(3, 0)?;
    assert!(num(&explosion, "TotalDPS")? > 0.0);
    near(num(&explosion, "TotalDPS")?, num(&calc(3, 2)?, "TotalDPS")?)
}

#[test]
fn shattering_concoction_scales_exposure_on_another_skill_with_quality() -> Result<(), String> {
    let fire_res = |quality| {
        let out = Build::new(&[
            Group::new(&[("Fireball", 20)]),
            Group::new(&[("ShatteringConcoctionPlayer", 20)]).quality(quality),
        ])
        .main_group(1)
        .config(
            r#"<Input name="enemyIsBoss" string="None"/>
            <Input name="conditionEnemyFireExposure" boolean="true"/>"#,
        )
        .calculate()?;
        num(&out, "FireEffMult")
    };
    // 0% base Fire Resist with -30% / -39% Exposure gives 1.30 and 1.39 effective multipliers.
    near(fire_res(0)?, 1.30)?;
    near(fire_res(20)?, 1.39)
}

#[test]
fn a_saved_gem_keeps_its_skill_after_a_new_name_and_skill_id() -> Result<(), String> {
    let data = &real_data()?.data;
    let mut doc = Build::new(&[Group::new(&[("Acidic Concoction", 20)])]).document()?;
    let group = &mut doc.skill_sets[0].groups[0];
    group.gems[0].name_spec = "Poisonous Concoction".to_owned();
    group.gems[0].gem_id =
        Some("Metadata/Items/Gem/SkillGemAscendancyPoisonousConcoction".to_owned());
    group.gems[0].skill_id = Some("PoisonousConcoctionPlayer".to_owned());
    let skills = group_active_skill_entries(data, group);
    assert!(
        skills
            .iter()
            .any(|(_, skill)| skill.id == "AcidicConcoctionPlayer")
    );
    Ok(())
}

#[test]
fn a_saved_ballista_keeps_its_skill_with_the_id_of_the_app_or_of_upstream() -> Result<(), String> {
    // The ID of Artillery Ballista is the game ID of Siege Ballista.
    let data = &real_data()?.data;
    for (skill, gem_id) in [
        ("ArtilleryBallistaPlayer", "SkillGemArtilleryBallista"),
        ("ArtilleryBallistaPlayer", "SkillGemRipwireBallista"),
        ("SiegeBallistaPlayer", "SkillGemSiegeBallista"),
        ("SiegeBallistaPlayer", "SkillGemArtilleryBallista"),
    ] {
        let mut doc = Build::new(&[Group::new(&[(skill, 20)])]).document()?;
        let group = &mut doc.skill_sets[0].groups[0];
        group.gems[0].gem_id = Some(format!("Metadata/Items/Gems/{gem_id}"));
        group.gems[0].skill_id = Some(skill.to_owned());
        let skills = group_active_skill_entries(data, group);
        assert_eq!(
            skills.first().map(|(_, skill)| skill.id.as_str()),
            Some(skill),
            "{gem_id}"
        );
    }
    Ok(())
}
