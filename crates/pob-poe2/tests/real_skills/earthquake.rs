//! Surpassing Aftershocks and the Earthquake limit (`TestAftershock_spec.lua`,
//! `TestEarthquake_spec.lua`).

use pob_poe2::calc::CalcResult;

use super::{Build, Group, num};

const CLUB: (&str, &str) = ("Weapon 1", "Rarity: NORMAL\nWooden Club");
const SURPASSING: &str =
    "25% Surpassing chance for Slam Skills you use yourself to cause an Aftershock";
const FAST: &str = "500% increased Attack Speed";

/// Checks that `actual` is `expected` to three decimals, as upstream's `assertClose`.
fn close(actual: f64, expected: f64) -> Result<(), String> {
    if (actual - expected).abs() < 0.001 {
        Ok(())
    } else {
        Err(format!("expected {expected}, got {actual}"))
    }
}

fn slam(gem: &'static str, mods: &[&str]) -> Result<CalcResult, String> {
    Build::new(&[Group::new(&[(gem, 20)])])
        .items(&[CLUB])
        .custom_mods(mods)
        .calculate()
}

#[test]
fn surpassing_aftershocks_scale_the_dps_of_slams_but_not_the_average_hit() -> Result<(), String> {
    let base = slam("Leap Slam", &[])?;
    assert!(num(&base, "TotalDPS")? > 0.0);
    assert_eq!(base.output.number("AftershockChance").unwrap_or(0.0), 0.0);
    let out = slam("Leap Slam", &[SURPASSING])?;
    assert_eq!(num(&out, "AftershockChance")?, 25.0);
    close(num(&out, "TotalDPS")?, num(&base, "TotalDPS")? * 1.25)?;
    close(num(&out, "AverageDamage")?, num(&base, "AverageDamage")?)?;

    let strike = slam("Perfect Strike", &[SURPASSING])?;
    assert!(num(&strike, "TotalDPS")? > 0.0);
    assert_eq!(strike.output.number("AftershockChance"), None);
    Ok(())
}

/// The Aftershock chance of `gems` with the weapon `base` and the modifiers `mods`.
fn aftershock_chance(
    base: &'static str,
    gems: &[(&'static str, u32)],
    mods: &[&str],
    config: &str,
) -> Result<Option<f64>, String> {
    let item = match base {
        "Hardwood Spear" => "Rarity: NORMAL\nHardwood Spear",
        "Changeling Talisman" => "Rarity: NORMAL\nChangeling Talisman",
        _ => CLUB.1,
    };
    let out = Build::new(&[Group::new(gems)])
        .items(&[("Weapon 1", item)])
        .custom_mods(mods)
        .config(config)
        .calculate()?;
    assert!(num(&out, "TotalDPS")? > 0.0);
    Ok(out.output.number("AftershockChance"))
}

#[test]
fn surpassing_aftershock_chances_stack_without_a_cap() -> Result<(), String> {
    let leap = [("Leap Slam", 20)];
    let chance = aftershock_chance(
        "Wooden Club",
        &leap,
        &[
            SURPASSING,
            "10% Surpassing chance for Mace Slam Skills you use yourself to cause an Aftershock",
            "5% Surpassing chance for Slam Skills to cause an Aftershock",
        ],
        "",
    )?;
    assert_eq!(chance, Some(40.0));
    let base = slam("Leap Slam", &[])?;
    let out = Build::new(&[Group::new(&[("Leap Slam", 20), ("Aftershock II", 20)])])
        .items(&[CLUB])
        .custom_mods(&[
            "80% Surpassing chance for Slam Skills you use yourself to cause an Aftershock",
        ])
        .calculate()?;
    assert_eq!(num(&out, "AftershockChance")?, 115.0);
    close(num(&out, "TotalDPS")?, num(&base, "TotalDPS")? * 2.15)
}

#[test]
fn surpassing_aftershock_chances_apply_to_their_kind_of_slam() -> Result<(), String> {
    let mace = "10% Surpassing chance for Mace Slam Skills you use yourself to cause an Aftershock";
    let thunderous = [("Thunderous Leap", 20)];
    let leap = [("Leap Slam", 20)];
    assert_eq!(
        aftershock_chance("Hardwood Spear", &thunderous, &[mace], "")?,
        Some(0.0)
    );
    assert_eq!(
        aftershock_chance("Hardwood Spear", &thunderous, &[SURPASSING], "")?,
        Some(25.0)
    );
    assert_eq!(
        aftershock_chance("Wooden Club", &leap, &[mace], "")?,
        Some(10.0)
    );

    let shapeshift =
        "15% Surpassing chance for Shapeshift Slam Skills you use yourself to cause an Aftershock";
    assert_eq!(
        aftershock_chance("Changeling Talisman", &[("Rampage", 20)], &[shapeshift], "")?,
        Some(15.0)
    );
    assert_eq!(
        aftershock_chance("Wooden Club", &leap, &[shapeshift], "")?,
        Some(0.0)
    );

    let empowered = "25% Surpassing chance for Empowered Slams to cause an Aftershock";
    assert_eq!(
        aftershock_chance("Wooden Club", &leap, &[empowered], "")?,
        Some(0.0)
    );
    let condition = r#"<Input name="conditionEmpowered" boolean="true"/>"#;
    assert_eq!(
        aftershock_chance("Wooden Club", &leap, &[empowered], condition)?,
        Some(25.0)
    );
    Ok(())
}

#[test]
fn hrimnors_hymn_adds_an_aftershock_on_top_of_other_chances() -> Result<(), String> {
    let hymn = "Slam Skills you use yourself cause an additional Aftershock";
    let base = slam("Leap Slam", &[])?;
    let out = slam("Leap Slam", &[hymn])?;
    assert_eq!(num(&out, "AftershockChance")?, 100.0);
    close(num(&out, "TotalDPS")?, num(&base, "TotalDPS")? * 2.0)?;
    let both = slam(
        "Leap Slam",
        &[
            hymn,
            "35% Surpassing chance for Slam Skills you use yourself to cause an Aftershock",
        ],
    )?;
    assert_eq!(num(&both, "AftershockChance")?, 135.0);
    close(num(&both, "TotalDPS")?, num(&base, "TotalDPS")? * 2.35)?;
    assert_eq!(
        slam("Perfect Strike", &[hymn])?
            .output
            .number("AftershockChance"),
        None
    );
    Ok(())
}

/// Earthquake with its Aftershock (stat set 2) or Impact (stat set 1).
fn earthquake(
    group: Group,
    weapons: &[(&'static str, &'static str)],
    mods: &[&str],
) -> Result<CalcResult, String> {
    Build::new(&[group])
        .items(weapons)
        .custom_mods(mods)
        .calculate()
}

fn aftershock() -> Group {
    Group::new(&[("Earthquake", 20)]).stat_set(2)
}

#[test]
fn the_earthquake_limit_caps_the_aftershock_hit_rate() -> Result<(), String> {
    // A level 20 gem allows 4 patches with a 4s detonation time: one Aftershock per second.
    let out = earthquake(aftershock(), &[CLUB], &[FAST])?;
    assert_eq!(num(&out, "ActiveEarthquakeLimit")?, 4.0);
    close(num(&out, "DetonationTime")?, 4.0)?;
    assert!(num(&out, "Speed")? > 1.0);
    close(num(&out, "HitSpeed")?, 1.0)?;
    close(
        num(&out, "TotalDPS")?,
        num(&out, "AverageDamage")? * num(&out, "DpsMultiplier")?,
    )?;
    assert!(!out.output.skill.has_flag("showAverage"));

    let limit = earthquake(aftershock(), &[CLUB], &[FAST, "Skills have +4 to Limit"])?;
    assert_eq!(num(&limit, "ActiveEarthquakeLimit")?, 8.0);
    close(num(&limit, "HitSpeed")?, 2.0)?;

    // One more patch for each 10% quality.
    let quality = earthquake(aftershock().quality(20), &[CLUB], &[FAST])?;
    assert_eq!(num(&quality, "ActiveEarthquakeLimit")?, 6.0);
    close(num(&quality, "HitSpeed")?, 1.5)?;

    let detonation = earthquake(
        aftershock(),
        &[CLUB],
        &[FAST, "50% reduced Detonation Time"],
    )?;
    close(num(&detonation, "DetonationTime")?, 2.0)?;
    close(num(&detonation, "HitSpeed")?, 2.0)
}

#[test]
fn dual_wield_earthquake_caps_the_hit_rate_by_the_combined_attack_time() -> Result<(), String> {
    let maces = [
        (
            "Weapon 1",
            "Rarity: RARE\nFast Mace\nMarauding Mace\n20% increased Attack Speed",
        ),
        ("Weapon 2", "Rarity: NORMAL\nMarauding Mace"),
    ];
    let fast = earthquake(aftershock(), &maces, &[FAST])?;
    assert_ne!(num(&fast, "MainHand.Speed")?, num(&fast, "OffHand.Speed")?);
    assert!(num(&fast, "Speed")? > 1.0);
    close(num(&fast, "HitSpeed")?, 1.0)?;

    let slow = earthquake(aftershock(), &maces, &["50% reduced Attack Speed"])?;
    let speed = num(&slow, "Speed")?;
    assert!(speed < 1.0);
    assert_ne!(speed, num(&slow, "MainHand.Speed")?);
    close(num(&slow, "HitSpeed")?, speed)?;
    close(
        num(&slow, "TotalDPS")?,
        num(&slow, "AverageDamage")? * speed * num(&slow, "DpsMultiplier")?,
    )
}

#[test]
fn surpassing_aftershocks_apply_to_the_aftershock_but_not_the_impact() -> Result<(), String> {
    let impact = Group::new(&[("Earthquake", 20)]).stat_set(1);
    let impact_base = earthquake(impact.clone(), &[CLUB], &[])?;
    let out = earthquake(impact.clone(), &[CLUB], &[SURPASSING])?;
    assert!(out.output.number("AftershockChance").unwrap_or(0.0) <= 0.0);
    close(num(&out, "TotalDPS")?, num(&impact_base, "TotalDPS")?)?;

    let base = earthquake(aftershock(), &[CLUB], &[])?;
    let out = earthquake(aftershock(), &[CLUB], &[SURPASSING])?;
    assert_eq!(num(&out, "AftershockChance")?, 25.0);
    close(num(&out, "TotalDPS")?, num(&base, "TotalDPS")? * 1.25)
}

#[test]
fn the_earthquake_limit_does_not_cap_the_impact() -> Result<(), String> {
    let impact = Group::new(&[("Earthquake", 20)]).stat_set(1);
    let base = earthquake(impact.clone(), &[CLUB], &[])?;
    assert_eq!(base.output.number("HitSpeed"), None);
    let fast = earthquake(impact, &[CLUB], &[FAST])?;
    assert_eq!(fast.output.number("HitSpeed"), None);
    close(
        num(&fast, "TotalDPS")?,
        num(&base, "TotalDPS")? * num(&fast, "Speed")? / num(&base, "Speed")?,
    )
}
