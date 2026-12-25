//! Blood Nova, Plague Bearer, Doom Blast, and the Chaos Frog explosion (`TestTriggers_spec.lua`).

use pob_poe2::calc::CalcResult;

use super::{Build, Group, near, num, real_data};

/// The highest trigger rate. Upstream's cap of a skill without a cooldown is infinite.
fn rate_cap(out: &CalcResult) -> f64 {
    out.output.number("TriggerRateCap").unwrap_or(f64::INFINITY)
}

#[test]
fn seviras_devotion_triggers_blood_nova_with_damage_from_current_life() -> Result<(), String> {
    let build = |config: &str| {
        Build::new(&[Group::new(&[("Cyclone", 20), ("Sevira's Devotion", 1)]).main(2)])
            .items(&[("Weapon 1", "Rarity: NORMAL\nCorroded Longsword")])
            .config(config)
            .calculate()
    };
    let full = build("")?;
    assert_eq!(
        full.output.skill.info_message.as_deref(),
        Some("Blood Nova's Trigger: Cyclone")
    );
    let rate = num(&full, "SkillTriggerRate")?;
    assert!(
        rate > 0.0 && rate <= num(&full, "TriggerRateCap")?,
        "{rate}"
    );
    // Blood Nova has the level of the supported skill.
    let base_multiplier = real_data()?
        .data
        .skills
        .iter()
        .find(|skill| skill.id == "TriggeredBloodNovaPlayer")
        .and_then(|skill| skill.levels.iter().find(|level| level.level == 20))
        .and_then(|level| level.base_multiplier)
        .ok_or("no Blood Nova level 20")?;
    let life = num(&full, "LifeUnreserved")?;
    near(
        num(&full, "PhysicalMinBase")?,
        (life * 0.25).ceil() * base_multiplier,
    )?;
    let half = build(r#"<Input name="multiplierCurrentLifePercentage" number="50"/>"#)?;
    near(
        num(&half, "PhysicalMinBase")?,
        (life * 0.5 * 0.25).ceil() * base_multiplier,
    )
}

#[test]
fn plague_bearer_charges_from_half_of_each_hand_of_two_poison_stacks() -> Result<(), String> {
    let daggers = [
        ("Weapon 1", "Rarity: NORMAL\nSimple Dagger"),
        ("Weapon 2", "Rarity: NORMAL\nMoon Dagger"),
    ];
    let groups = [
        Group::new(&[("Plague Bearer", 20)]).main(2),
        Group::new(&[("Viper Strike", 20)]),
    ];
    let source = Build::new(&groups)
        .items(&daggers)
        .main_group(2)
        .calculate()?;
    assert_eq!(num(&source, "PoisonStacksMax")?, 2.0);
    // Enough stacks that every stack could use the stronger hand.
    assert!(num(&source, "PoisonStackPotential")? >= 1.0);
    let main = num(&source, "MainHand.PoisonDPSUnmitigated")?;
    let off = num(&source, "OffHand.PoisonDPSUnmitigated")?;
    assert!(off > main, "{main} {off}");
    // Upstream never sets `PoisonStacks`: one of the two stacks uses the stronger hand.
    let unmitigated = f64::midpoint(main, off);
    near(num(&source, "PoisonDPSUnmitigated")?, unmitigated)?;

    let nova = Build::new(&groups).items(&daggers).calculate()?;
    // Plague Bearer stores 6% of the poison damage at quality 0.
    near(num(&nova, "PlagueBearerStorage")?, unmitigated * 0.06)?;
    near(
        num(&nova, "PlagueBearerChargeTime")?,
        num(&nova, "PlagueBearerStored")? / num(&nova, "PlagueBearerStorage")?,
    )
}

#[test]
fn imminent_doom_triggers_doom_blast_when_the_curse_expires_or_is_replaced() -> Result<(), String> {
    let group = Group::new(&[("Despair", 20), ("Imminent Doom", 20)]);
    let build = |main, config: &str| {
        Build::new(&[group.clone().main(main)])
            .config(config)
            .calculate()
    };
    let curse = build(1, "")?;
    // Imminent Doom shortens the duration of the Curse.
    assert!(num(&curse, "DurationMod")? < 1.0);
    let expiry = build(2, "")?;
    assert_eq!(
        expiry.output.skill.info_message.as_deref(),
        Some("Doom Blast's Trigger: Despair")
    );
    near(
        num(&expiry, "SkillTriggerRate")?,
        1.0 / num(&curse, "Duration")?,
    )?;
    let replacement = r#"<Input name="doomBlastSource" string="replacement"/>"#;
    let replaced = build(2, replacement)?;
    near(num(&replaced, "SkillTriggerRate")?, num(&curse, "Speed")?)?;
    let overlaps = build(
        2,
        &format!(r#"{replacement}<Input name="curseOverlaps" number="3"/>"#),
    )?;
    near(
        num(&overlaps, "SkillTriggerRate")?,
        rate_cap(&overlaps).min(num(&curse, "Speed")? * 3.0),
    )?;
    assert!(num(&overlaps, "TotalDPS")? > 0.0);
    Ok(())
}

#[test]
fn imminent_doom_triggers_doom_blast_once_per_cast_of_a_cursed_ground_curse() -> Result<(), String>
{
    let gems = [
        ("Despair", 20),
        ("Doedre's Undoing", 1),
        ("Imminent Doom", 20),
        ("Spell Cascade", 20),
    ];
    let build = |main| {
        Build::new(&[Group::new(&gems).main(main)])
            .config(r#"<Input name="curseOverlaps" number="3"/>"#)
            .calculate()
    };
    let curse = build(1)?;
    let doom = (2..=4)
        .map(build)
        .find(|out| {
            out.as_ref().is_ok_and(|out| {
                out.output.skill.info_message.as_deref() == Some("Doom Blast's Trigger: Despair")
            })
        })
        .ok_or("no Doom Blast")??;
    // Spell Cascade's areas replace the area of the Cursed enemy, and do not remove the Curse.
    near(
        num(&doom, "SkillTriggerRate")?,
        rate_cap(&doom).min(num(&curse, "Speed")?),
    )?;
    assert!(num(&doom, "TotalDPS")? > 0.0);
    Ok(())
}

#[test]
fn doedres_undoing_explodes_frogs_from_cursed_ground() -> Result<(), String> {
    let out = Build::new(&[Group::new(&[("Despair", 20), ("Doedre's Undoing", 1)]).main(2)])
        .calculate()?;
    assert!(num(&out, "SkillTriggerRate")? > 0.0);
    assert!(num(&out, "TotalDPS")? > 0.0);
    Ok(())
}

fn living_skills_in_full_dps(out: &CalcResult) -> Vec<String> {
    out.output
        .full_dps_skills
        .iter()
        .filter(|row| row.skill_name.starts_with("Living "))
        .map(|row| row.skill_name.clone())
        .collect()
}

#[test]
fn living_lightning_counts_matching_bolt_only_when_supported_skill_deals_lightning()
-> Result<(), String> {
    for (skill, support, kind, weapon) in [
        ("Fireball", "Living Lightning II", "Spell", None),
        (
            "Wind Blast",
            "Living Lightning I",
            "Attack",
            Some(("Weapon 1", "Rarity: NORMAL\nWrapped Quarterstaff")),
        ),
    ] {
        // An unlinked lightning hit must not enable the bolt.
        let groups = [
            Group::new(&[(skill, 20), (support, 1)]).in_full_dps(1),
            Group::new(&[("Spark", 20)]),
        ];
        let items: Vec<_> = weapon.into_iter().collect();
        let without = Build::new(&groups).items(&items).calculate()?;
        assert_eq!(
            living_skills_in_full_dps(&without),
            Vec::<String>::new(),
            "{skill} / {support}"
        );
        let added = format!("Adds 10 to 20 Lightning Damage to {kind}s");
        let with = Build::new(&groups)
            .items(&items)
            .custom_mods(&[&added])
            .calculate()?;
        assert_eq!(
            living_skills_in_full_dps(&with),
            vec![format!("Living Bolt ({kind})")],
            "{skill} / {support}"
        );
    }
    Ok(())
}

#[test]
fn living_lightning_ignores_bolts_from_superseded_support() -> Result<(), String> {
    let groups = [Group::new(&[
        ("Fireball", 20),
        ("Living Lightning I", 1),
        ("Living Lightning II", 1),
    ])
    .in_full_dps(1)];
    let without = Build::new(&groups).calculate()?;
    assert_eq!(living_skills_in_full_dps(&without), Vec::<String>::new());
    let with = Build::new(&groups)
        .custom_mods(&["Adds 10 to 20 Lightning Damage to Spells"])
        .calculate()?;
    assert_eq!(
        living_skills_in_full_dps(&with),
        vec!["Living Bolt (Spell)"]
    );
    Ok(())
}

#[test]
fn living_lightning_excludes_bolt_when_supported_spell_never_triggers() -> Result<(), String> {
    let groups = [
        Group::new(&[("Fireball", 20)]),
        Group::new(&[
            ("Cast on Critical", 20),
            ("Spark", 20),
            ("Living Lightning II", 1),
        ])
        .main(2)
        .in_full_dps(1),
    ];
    let firing = Build::new(&groups).main_group(2).calculate()?;
    assert_eq!(
        living_skills_in_full_dps(&firing),
        vec!["Living Bolt (Spell)"]
    );
    let stopped = Build::new(&groups)
        .main_group(2)
        .custom_mods(&["Never deal Critical Hits"])
        .calculate()?;
    assert_eq!(num(&stopped, "SkillTriggerRate")?, 0.0);
    assert_eq!(num(&stopped, "FullDPS")?, 0.0);
    assert_eq!(living_skills_in_full_dps(&stopped), Vec::<String>::new());
    Ok(())
}
