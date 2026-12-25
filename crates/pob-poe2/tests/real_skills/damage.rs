//! Ignite stacks of channelled skills, and the damage modifiers of 1.0 supports and stat sets
//! (`TestAilments_spec.lua`, `TestAttacks_spec.lua`, `TestJaggedEdge_spec.lua`).

use super::{Build, Group, near, num, skill_stat};

#[test]
fn flameblast_counts_one_ignite_per_full_channel() -> Result<(), String> {
    let out = Build::new(&[Group::new(&[("Flameblast", 20)]).stages(10.0)])
        .custom_mods(&["Hits always Ignite"])
        .calculate()?;
    assert_eq!(num(&out, "ChannelTime")?, 2.5);
    near(
        num(&out, "IgniteStackPotential")?,
        num(&out, "IgniteDuration")? / num(&out, "ChannelTime")?,
    )
}

#[test]
fn searing_flame_lowers_hit_damage_and_raises_ignite_magnitude() -> Result<(), String> {
    let base = Build::new(&[Group::new(&[("Fireball", 20)])]).calculate()?;
    let base_hit = num(&base, "AverageHit")?;
    assert_eq!(num(&base, "IgniteMagnitudeEffect")?, 1.0);
    let supported =
        Build::new(&[Group::new(&[("Fireball", 20), ("Searing Flame III", 20)])]).calculate()?;
    let hit = num(&supported, "AverageHit")?;
    assert!(
        (hit - base_hit * 0.6).abs() <= base_hit * 0.005,
        "{hit} {base_hit}"
    );
    let magnitude = num(&supported, "IgniteMagnitudeEffect")?;
    assert!((magnitude - 2.5).abs() <= 0.005, "{magnitude}");
    Ok(())
}

#[test]
fn ambushing_attack_speed_adds_to_the_gem_attack_speed_multiplier() -> Result<(), String> {
    let speed = |stat_set| {
        let out = Build::new(&[Group::new(&[("Blade of Night", 20)]).stat_set(stat_set)])
            .items(&[("Weapon 1", "Rarity: NORMAL\nGlass Shank")])
            .calculate()?;
        num(&out, "Speed")
    };
    // The gem's 20% less attack speed and Ambushing's 40% more make 20% more, not 0.8 times 1.4.
    let ratio = speed(2)? / speed(1)?;
    assert!((ratio - 1.2 / 0.8).abs() <= 1e-4, "{ratio}");
    Ok(())
}

#[test]
fn glacial_cascade_final_burst_deals_more_damage_to_frozen_enemies() -> Result<(), String> {
    let hit = |config: &str| {
        let out = Build::new(&[Group::new(&[("Glacial Cascade", 19)]).stat_set(2)])
            .items(&[("Weapon 1", "Rarity: NORMAL\nWrapped Quarterstaff")])
            .config(config)
            .calculate()?;
        num(&out, "MainHand.AverageHit")
    };
    let consume_freeze = skill_stat(
        "GlacialCascadePlayer",
        2,
        "active_skill_consume_enemy_freeze_to_gain_damage_+%_final",
        19,
    )?;
    assert!(consume_freeze > 0.0);
    let base = hit("")?;
    assert!(base > 0.0);
    let frozen = hit(r#"<Input name="conditionEnemyFrozen" boolean="true"/>"#)?;
    // Hit damage is rounded, so the ratio is only close to the more multiplier.
    let ratio = frozen / base;
    assert!(
        (ratio - (1.0 + consume_freeze / 100.0)).abs() < 0.1,
        "{ratio} {consume_freeze}"
    );
    Ok(())
}

#[test]
fn jagged_edge_adds_physical_damage_per_shard_up_to_its_maximum() -> Result<(), String> {
    let damage = |shards: f64| {
        let out = Build::new(&[
            Group::new(&[("Jagged Edge", 20)]),
            Group::new(&[("Boneshatter", 20)]),
        ])
        .items(&[("Weapon 1", "Rarity: NORMAL\nPlated Mace")])
        .main_group(2)
        .config(&format!(
            r#"<Input name="jaggedEdgeShards" number="{shards}"/>"#
        ))
        .calculate()?;
        Ok::<_, String>((
            num(&out, "MainHand.PhysicalMinBase")?,
            num(&out, "MainHand.PhysicalMaxBase")?,
            num(&out, "PhysicalMinOnWeapon 1")?,
            num(&out, "PhysicalMaxOnWeapon 1")?,
        ))
    };
    let max_shards = skill_stat(
        "JaggedEdgePlayer",
        1,
        "skill_buff_grants_maximum_jagged_edges_+",
        20,
    )?;
    let min_per_shard = skill_stat(
        "JaggedEdgePlayer",
        1,
        "skill_buff_grants_jagged_edge_melee_attack_minimum_added_physical_damage",
        20,
    )?;
    let max_per_shard = skill_stat(
        "JaggedEdgePlayer",
        1,
        "skill_buff_grants_jagged_edge_melee_attack_maximum_added_physical_damage",
        20,
    )?;
    let (base_min, base_max, weapon_min, weapon_max) = damage(0.0)?;
    // The skill scales the added damage like the damage of the weapon.
    let scale = base_min / weapon_min;
    near(base_max, weapon_max * scale)?;
    for (shards, counted) in [(2.0, 2.0), (max_shards + 10.0, max_shards)] {
        let (min, max, _, _) = damage(shards)?;
        near(min, (weapon_min + counted * min_per_shard) * scale)?;
        near(max, (weapon_max + counted * max_per_shard) * scale)?;
    }
    Ok(())
}

#[test]
fn a_disabled_damage_type_lists_the_modifiers_that_disable_it() -> Result<(), String> {
    let out = Build::new(&[Group::new(&[("Leap Slam", 20)])])
        .items(&[("Weapon 1", "Rarity: NORMAL\nWooden Club")])
        .custom_mods(&["Deal no Physical Damage"])
        .calcs()
        .calculate()?;
    let physical = out
        .output
        .breakdowns
        .as_ref()
        .and_then(|b| b.get("MainHand.Physical"))
        .ok_or("no MainHand.Physical breakdown")?;
    assert_eq!(physical.lines, ["You can't deal Physical damage"]);
    let names: Vec<&str> = physical.mods.iter().map(|m| m.mod_name.as_str()).collect();
    assert_eq!(names, ["DealNoPhysical"]);
    Ok(())
}

#[test]
fn global_conversion_stacks_on_skill_conversion_to_the_same_type() -> Result<(), String> {
    let out = Build::new(&[Group::new(&[("ExsanguinatePlayer", 20)])])
        .custom_mods(&[
            "20% of Exsanguinate and Reap Physical Damage Converted to Fire Damage",
            "75% of Damage Converted to Fire Damage",
        ])
        .calculate()?;
    // Skill conversion moves 20% of Physical to Fire, then global conversion moves 75% of the
    // remaining 80% to Fire: 80% Fire and 20% Physical.
    let phys_min = num(&out, "PhysicalMinBase")?;
    assert!(phys_min > 0.0);
    near(num(&out, "FireSummedMinBase")?, phys_min * 0.8)?;
    near(num(&out, "PhysicalSummedMinBase")?, phys_min * 0.2)
}
