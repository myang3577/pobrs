//! Stat set messages and the skill functions of 1.0 skills (`TestSkills_spec.lua`).

use pob_poe2::calc::CalcResult;

use super::{Build, Group, near, num, skill_stat};

#[test]
fn the_selected_stat_set_explains_its_damage() -> Result<(), String> {
    let message = |gem, item, stat_set| -> Result<Option<String>, String> {
        let out = Build::new(&[Group::new(&[(gem, 20)]).stat_set(stat_set)])
            .items(&[("Weapon 1", item)])
            .calculate()?;
        Ok(out.output.skill.info_message)
    };
    let sword = "Rarity: NORMAL\nShortsword";
    assert_eq!(message("Perforate", sword, 1)?, None);
    assert_eq!(
        message("Perforate", sword, 2)?.as_deref(),
        Some("DPS while the drill is hitting an enemy")
    );
    assert_eq!(
        message("Perforate", sword, 4)?.as_deref(),
        Some("DPS of a single disk")
    );
    assert_eq!(
        message("Cyclone", "Rarity: NORMAL\nCorroded Longsword", 2)?.as_deref(),
        Some("Damage of every disk hitting")
    );
    Ok(())
}

#[test]
fn corrupted_blood_scales_with_the_configured_monster_power() -> Result<(), String> {
    let corrupted_blood = |config: &str| {
        let out =
            Build::new(&[Group::new(&[("Seismic Cry", 20), ("Corrupting Cry I", 1)]).main(2)])
                .config(config)
                .calculate()?;
        num(&out, "CorruptedBlood")
    };
    let power = |value: u32| format!(r#"<Input name="monsterPower" number="{value}"/>"#);
    let unique = corrupted_blood("")?;
    assert!(unique > 0.0);
    // A Unique enemy has 20 Power.
    near(corrupted_blood(&power(20))?, unique)?;
    near(corrupted_blood(&power(10))?, unique / 2.0)
}

const LONGSWORD: (&str, &str) = ("Weapon 1", "Rarity: NORMAL\nCorroded Longsword");

fn cyclone(stat_set: u32, mods: &[&str]) -> Result<CalcResult, String> {
    Build::new(&[Group::new(&[("Cyclone", 20)]).stat_set(stat_set)])
        .items(&[LONGSWORD])
        .custom_mods(mods)
        .calculate()
}

#[test]
fn cyclone_sand_disks_hit_once_per_spawn_and_hit_interval_over_their_duration() -> Result<(), String>
{
    let out = cyclone(2, &[])?;
    let spawn = skill_stat(
        "CyclonePlayer",
        2,
        "cyclone_sand_coating_disk_frequency_ms",
        20,
    )? / 1000.0;
    let hit = skill_stat("CyclonePlayer", 2, "sand_disk_hit_frequency_ms", 20)? / 1000.0;
    near(num(&out, "HitTime")?, spawn * hit / num(&out, "Duration")?)
}

#[test]
fn cyclone_blood_waves_replace_the_attack_time_with_their_frequency() -> Result<(), String> {
    let wave = skill_stat(
        "CyclonePlayer",
        3,
        "cyclone_blood_coating_wave_frequency_ms",
        20,
    )? / 1000.0;
    near(num(&cyclone(3, &[])?, "Speed")?, 1.0 / wave)?;
    near(
        num(&cyclone(3, &["100% increased Attack Speed"])?, "Speed")?,
        2.0 / wave,
    )
}

#[test]
fn perforate_drills_for_eight_tenths_of_a_second() -> Result<(), String> {
    let out = Build::new(&[Group::new(&[("Perforate", 20)]).stat_set(2)])
        .items(&[("Weapon 1", "Rarity: NORMAL\nShortsword")])
        .calculate()?;
    let interval =
        skill_stat("PerforatePlayer", 2, "perforate_drill_hit_frequency_ms", 20)? / 1000.0;
    near(num(&out, "HitTime")?, interval)?;
    near(
        num(&out, "AverageBurstHits")?,
        (0.8 / interval).floor() + 1.0,
    )
}

#[test]
fn eviscerate_strikes_for_each_consumed_frenzy_charge() -> Result<(), String> {
    let per_charge = skill_stat(
        "EvisceratePlayer",
        1,
        "eviscerate_number_of_flickers_per_frenzy_charges_consumed",
        20,
    )?;
    for charges in [1.0, 2.0] {
        let out = Build::new(&[Group::new(&[("Eviscerate", 20)])])
            .items(&[LONGSWORD])
            .config(&format!(
                r#"<Input name="useFrenzyCharges" boolean="true"/><Input name="overrideFrenzyCharges" number="{charges}"/>"#
            ))
            .calculate()?;
        near(num(&out, "AverageBurstHits")?, per_charge * charges)?;
    }
    Ok(())
}

#[test]
fn eviscerate_uses_both_swords_for_average_burst_damage() -> Result<(), String> {
    let out = Build::new(&[Group::new(&[("Eviscerate", 20)])])
        .items(&[
            ("Weapon 1", "Rarity: NORMAL\nKopis"),
            ("Weapon 2", "Rarity: NORMAL\nShortsword"),
        ])
        .config(r#"<Input name="useFrenzyCharges" boolean="true"/>"#)
        .calcs()
        .calculate()?;
    let hits = num(&out, "AverageBurstHits")?;
    assert!(hits > 1.0, "{hits}");
    let main = num(&out, "MainHand.AverageDamage")?;
    let off = num(&out, "OffHand.AverageDamage")?;
    assert!(main > off, "{main} {off}");
    let avg = f64::midpoint(main, off);
    let burst = num(&out, "AverageBurstDamage")?;
    assert!(
        (burst - avg * hits).abs() <= 1e-4,
        "{burst} vs {}",
        avg * hits
    );
    let lines = &out
        .output
        .breakdowns
        .as_ref()
        .and_then(|b| b.get("AverageBurstDamage"))
        .ok_or("no AverageBurstDamage breakdown")?
        .lines;
    assert_eq!(lines[0], format!("{avg:.1} ^8(average damage)"));
    Ok(())
}

#[test]
fn detonating_arrow_explosion_uses_arrow_max_stages_for_timing_and_fire_gain() -> Result<(), String>
{
    let bow = ("Weapon 1", "Rarity: NORMAL\nWarmonger Bow");
    let max_stages = skill_stat(
        "DetonatingArrowPlayer",
        1,
        "detonating_arrow_max_number_of_stages",
        20,
    )?;
    let fire_per_stage = skill_stat(
        "DetonatingArrowPlayer",
        2,
        "detonating_arrow_all_damage_%_to_gain_as_fire_per_stage",
        20,
    )?;
    let explosion = Build::new(&[Group::new(&[("Detonating Arrow", 20)]).stat_set(2)])
        .items(&[bow])
        .calculate()?;
    let speed = num(&explosion, "Speed")?;
    near(num(&explosion, "ChannelTime")?, max_stages / speed)?;
    near(num(&explosion, "HitTime")?, max_stages / speed)?;
    let phys_min = num(&explosion, "MainHand.PhysicalMinBase")?;
    let fire_summed = num(&explosion, "MainHand.FireSummedMinBase")?;
    near(
        fire_summed,
        phys_min * (max_stages * fire_per_stage / 100.0),
    )
}

#[test]
fn infernal_step_flickers_more_for_each_sacrificial_flame() -> Result<(), String> {
    let id = "InfernalStepPlayer";
    let base = skill_stat(id, 1, "passions_rebuke_base_flicker_count", 20)?;
    let per_flame = skill_stat(
        id,
        1,
        "passions_rebuke_extra_flickers_per_sacrificial_flame_stack",
        20,
    )?;
    let more_speed = skill_stat(id, 1, "flicker_strike_repeat_attack_speed_+%_final", 20)? / 100.0;
    let flicker = |flames: f64| {
        Build::new(&[Group::new(&[("Infernal Step", 20)])])
            .items(&[LONGSWORD])
            .config(&format!(
                r#"<Input name="multiplierSacrificialFlame" number="{flames}"/>"#
            ))
            .calculate()
    };
    // The first strike has the normal attack time; the repeats are faster.
    let speed = |strikes: f64| strikes / (1.0 + (strikes - 1.0) / (1.0 + more_speed));
    let one = flicker(1.0)?;
    let two = flicker(2.0)?;
    near(num(&one, "AverageBurstHits")?, base + per_flame)?;
    near(num(&two, "AverageBurstHits")?, base + 2.0 * per_flame)?;
    let ratio = num(&two, "Speed")? / num(&one, "Speed")?;
    let expected = speed(base + 2.0 * per_flame) / speed(base + per_flame);
    assert!((ratio - expected).abs() < 0.01, "{ratio} {expected}");
    Ok(())
}

#[test]
fn additional_projectiles_raise_the_maximum_stages_of_crushing_earth() -> Result<(), String> {
    let id = "CrushingEarthPlayer";
    let max_stages = skill_stat(id, 1, "crushing_earth_max_stages", 20)?;
    let per_projectile = skill_stat(
        id,
        1,
        "crushing_earth_max_stages_per_additional_projectile",
        20,
    )?;
    let damage = |stages: f64, mods: &[&str]| -> Result<f64, String> {
        let out = Build::new(&[Group::new(&[("Crushing Earth", 20)]).stages(stages)])
            .custom_mods(mods)
            .calculate()?;
        num(&out, "AverageDamage")
    };
    let extra = ["Skills fire an additional Projectile"];
    let raised = max_stages + per_projectile;
    // The projectile does not change the damage of a stage below the maximum.
    near(damage(max_stages, &extra)?, damage(max_stages, &[])?)?;
    near(damage(raised, &[])?, damage(max_stages, &[])?)?;
    assert!(damage(raised, &extra)? > damage(max_stages, &extra)?);
    near(damage(raised + 1.0, &extra)?, damage(raised, &extra)?)
}

#[test]
fn a_fixed_projectile_count_ignores_modifiers_to_the_projectile_count() -> Result<(), String> {
    let projectiles = |stat_set, mods: &[&str]| -> Result<f64, String> {
        let out = Build::new(&[Group::new(&[("Fireball", 20)]).stat_set(stat_set)])
            .custom_mods(mods)
            .calculate()?;
        num(&out, "ProjectileCount")
    };
    let extra = ["Skills fire an additional Projectile"];
    assert_eq!(projectiles(1, &extra)?, projectiles(1, &[])? + 1.0);
    assert_eq!(projectiles(3, &extra)?, projectiles(3, &[])?);
    Ok(())
}
