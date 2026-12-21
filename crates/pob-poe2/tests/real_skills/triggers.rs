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
