//! Gem level and quality, minion limits, totem life, channel timing, and low life outputs.

use std::fmt::Write as _;

use serde_json::{Value, json};

use crate::common::builders::{num, weapon_base};
use crate::common::{
    BOW_ITEMS, eval_build, eval_build_with_data, eval_build_with_gems, fire_spell, gem_slot,
    skill_def,
};
use crate::skills::skill_base_mods::base_mod;

const NO_RESIST: &str =
    r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireResist" number="0"/>"#;

/// Gem data that grants `granted` and the `additional` effects.
fn gem(granted: &str, additional: &[&str], tags: &[&str]) -> Value {
    json!({
        "id": format!("G/{granted}"), "name": granted, "granted_effect_id": granted,
        "is_support": false, "natural_max_level": 20, "req_str": 0, "req_dex": 0,
        "req_int": 0, "additional_granted_effect_ids": additional,
        "secondary_granted_effect_id": null, "tags": tags
    })
}

/// Skill whose own base modifiers are `mods`.
fn skill_with_mods(id: &str, types: &[&str], mods: &[Value]) -> Value {
    let mut skill = skill_def(id, Some(1.0), types, &["spell"], &json!([]));
    skill["stat_sets"][0]["base_mods"] = json!(mods);
    skill
}

/// Support whose skill types are added to the skills it supports.
fn support(id: &str, add_types: &[&str]) -> Value {
    let mut skill = skill_def(id, None, &[], &[], &json!([]));
    skill["is_support"] = json!(true);
    skill["add_skill_types"] = json!(add_types);
    skill
}

/// Enabled main socket group of `gems`, each an id with extra gem attributes.
fn group(gems: &[(&str, &str)]) -> String {
    let mut block = String::from(r#"<Skill mainActiveSkill="1" enabled="true">"#);
    for (id, extra) in gems {
        let _ = write!(
            block,
            r#"<Gem nameSpec="{id}" skillId="{id}" level="1" enabled="true"{extra}/>"#
        );
    }
    block.push_str("</Skill>");
    block
}

#[test]
fn main_skill_reports_gem_level_and_quality() -> Result<(), String> {
    let skills = json!([fire_spell("Bolt", 10.0, 10.0)]);
    let out = eval_build(&skills, &json!([]), "", &gem_slot("Bolt", false), "")?;
    assert_eq!(out.flag("GemHasLevel"), Some(true));
    assert_eq!(out.number("GemLevel"), Some(1.0));
    assert_eq!(out.number("GemQuality"), Some(0.0));
    Ok(())
}

#[test]
fn low_life_caps_recoverable_life() -> Result<(), String> {
    let low = r#"<Input name="conditionLowLife" boolean="true"/>"#;
    let capped = eval_build(&json!([]), &json!([]), "", "", low)?;
    assert_eq!(capped.flag("CappingLife"), Some(true));
    let normal = eval_build(&json!([]), &json!([]), "", "", "")?;
    assert_eq!(normal.flag("CappingLife"), None);
    // The recoverable life does not need the game constants.
    let without_constants = crate::run(&crate::build(1, "1", "", "", low)?)?;
    assert_eq!(without_constants.flag("CappingLife"), Some(true));
    assert!(without_constants.number("LifeRecoverable").is_some());
    Ok(())
}

#[test]
fn totem_life_scales_the_ally_life_of_the_totem_level() -> Result<(), String> {
    let totem_life = |id: &str, skill_totem_id: Option<u32>| -> Result<Option<f64>, String> {
        let mut skill = skill_def(
            id,
            Some(1.0),
            &["Spell", "SummonsTotem"],
            &["spell", "totem"],
            &json!([]),
        );
        skill["skill_totem_id"] = json!(skill_totem_id);
        let config = r#"<Input name="customMods" string="50% increased Totem Life"/>"#;
        let out = eval_build(
            &json!([skill]),
            &json!([]),
            "",
            &gem_slot(id, false),
            config,
        )?;
        Ok(out.number("TotemLife"))
    };
    // Level 1 ally life is 100. The Ancestral Warrior Totem has 20% more life (totem variation 15).
    assert_eq!(totem_life("TotemTest", None)?, Some(150.0));
    assert_eq!(
        totem_life("AncestralWarriorTotemPlayer", Some(15))?,
        Some(180.0)
    );
    Ok(())
}

#[test]
fn unarmed_fallback_attack_has_no_gem_level() -> Result<(), String> {
    let unarmed = skill_def(
        "MeleeUnarmedPlayer",
        Some(1.0),
        &["Attack"],
        &["attack"],
        &json!([]),
    );
    let out = eval_build(&json!([unarmed]), &json!([]), "", "", "")?;
    assert_eq!(out.flag("GemHasLevel"), None);
    assert_eq!(out.number("GemLevel"), None);
    assert_eq!(out.number("GemQuality"), None);
    Ok(())
}

#[test]
fn unarmed_fallback_attack_gets_no_gem_level_modifiers() -> Result<(), String> {
    // Upstream adds level 1 of the unarmed attack without a gem, so `+5 to Level of all Attack
    // Skills` does not give it level 6 and its cost (`CalcSetup.lua:2503-2515`).
    let mut unarmed = skill_def(
        "MeleeUnarmedPlayer",
        Some(1.0),
        &["Attack"],
        &["attack"],
        &json!([]),
    );
    unarmed["levels"] = json!([
        { "stat_interpolation": [], "level": 1, "level_requirement": 0, "cost": {}, "reservation": {} },
        { "stat_interpolation": [], "level": 6, "level_requirement": 0, "cost": { "Mana": 10.0 }, "reservation": {} }
    ]);
    let config = r#"<Input name="customMods" string="+5 to Level of all Attack Skills"/>"#;
    let out = eval_build(&json!([unarmed]), &json!([]), "", "", config)?;
    assert_eq!(out.number("ManaCost").unwrap_or(0.0), 0.0);
    Ok(())
}

#[test]
fn a_main_group_without_an_active_skill_uses_the_unarmed_attack_also_with_a_weapon()
-> Result<(), String> {
    // Upstream adds level 1 of `MeleeUnarmedPlayer`, not the default attack of the weapon, which
    // has its own group (`CalcSetup.lua:2503-2515`).
    let attack = |id: &str| skill_def(id, Some(1.0), &["Attack"], &["attack"], &json!([]));
    let mut bow_attack = attack("MeleeBowPlayer");
    bow_attack["levels"][0]["level"] = json!(20);
    let skills = json!([attack("MeleeUnarmedPlayer"), bow_attack, attack("Shot")]);
    let bases = json!([weapon_base("Short Bow", "Bow", 100.0, 5.0, 1.0, None)]);
    let group = r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Shot" skillId="Shot" level="1" enabled="false"/></Skill>"#;
    let out = eval_build(&skills, &bases, BOW_ITEMS, group, "")?;
    assert_eq!(out.number("GemLevel"), None);
    assert!(num(&out, "Speed")? > 0.0);
    Ok(())
}

/// Minion data with the one type `TestMinion`, whose number `limit` limits.
fn minions(limit: Option<&str>) -> Value {
    json!({ "TestMinion": {
        "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "damage_spread": 0, "base_damage_ignores_attack_speed": false, "hostile": false, "skill_list": [],
        "name": "Test Minion", "life": 1.0, "damage": 1.0, "attack_time": 1.0, "limit": limit
    } })
}

/// Skill that summons `TestMinion`.
fn summoner(id: &str, types: &[&str], mods: &[Value]) -> Value {
    let mut skill = skill_with_mods(id, types, mods);
    skill["minion_list"] = json!(["TestMinion"]);
    skill
}

/// `WolfLimit` of a summon with `mods`, whose minion has the limit stat `limit`.
fn wolf_limit(limit: Option<&str>, mods: &[Value]) -> Result<Option<f64>, String> {
    let data = json!({
        "skills": [summoner("Summon", &["Spell", "Minion"], mods)],
        "minions": minions(limit)
    });
    let out = eval_build_with_data(&data, "", &gem_slot("Summon", false), "")?;
    Ok(out.number("WolfLimit"))
}

#[test]
fn a_summon_reports_the_limit_of_its_minion_type() -> Result<(), String> {
    let modifier = [base_mod("WolfLimit", "BASE", 4.0)];
    assert_eq!(wolf_limit(Some("WolfLimit"), &modifier)?, Some(4.0));
    assert_eq!(wolf_limit(Some("WolfLimit"), &[])?, Some(0.0));
    assert_eq!(wolf_limit(Some("ActiveSkeletonLimit"), &modifier)?, None);
    assert_eq!(wolf_limit(None, &modifier)?, None);
    Ok(())
}

/// Average hit of a spell with 10% increased damage per summoned minion, in a group with the
/// Living Lightning support gem. `has_global_effect` adds a `GlobalEffect` modifier to the summon.
fn living_lightning_hit(
    enable_global2: &str,
    has_global_effect: bool,
) -> Result<(f64, Option<f64>), String> {
    let mut per_minion = base_mod("Damage", "INC", 10.0);
    per_minion["tags"] = json!([{ "type": "Multiplier", "var": "SummonedMinion" }]);
    let mut bolt = fire_spell("Bolt", 100.0, 100.0);
    bolt["stat_sets"][0]["base_mods"] = json!([per_minion]);
    let mut summon_mods = vec![base_mod("ActiveLivingLightningLimit", "BASE", 5.0)];
    if has_global_effect {
        let mut buff = base_mod("Life", "BASE", 0.0);
        buff["tags"] = json!([{ "type": "GlobalEffect", "effectType": "Buff" }]);
        summon_mods.push(buff);
    }
    let lightning = summoner(
        "TriggeredLivingLightningPlayer",
        &["Spell", "Minion", "Triggered"],
        &summon_mods,
    );
    let mut living_lightning = gem(
        "SupportLivingLightningPlayer",
        &["TriggeredLivingLightningPlayer"],
        &["support"],
    );
    living_lightning["is_support"] = json!(true);
    let skills = json!([
        bolt,
        support("SupportLivingLightningPlayer", &[]),
        lightning
    ]);
    let slots = group(&[
        ("Bolt", ""),
        ("SupportLivingLightningPlayer", enable_global2),
    ]);
    let data = json!({
        "skills": skills, "gems": [living_lightning],
        "minions": minions(Some("ActiveLivingLightningLimit"))
    });
    let out = eval_build_with_data(&data, "", &slots, NO_RESIST)?;
    Ok((
        num(&out, "AverageHit")?,
        out.number("ActiveLivingLightningLimit"),
    ))
}

#[test]
fn living_lightning_summons_without_the_global_effect_toggle() -> Result<(), String> {
    // The summon has no global effect, so `enableGlobal2` does not gate it.
    for toggle in ["", r#" enableGlobal2="false""#, r#" enableGlobal2="true""#] {
        assert_eq!(
            living_lightning_hit(toggle, false)?,
            (150.0, Some(5.0)),
            "{toggle}"
        );
    }
    Ok(())
}

#[test]
fn global_effect_toggle_disables_an_effect_with_a_global_effect() -> Result<(), String> {
    // `CalcSetup.lua:2268`: the second granted effect has a global effect, so `enableGlobal2`
    // gates it. A disabled summon adds no minions, so the hit has no per-minion bonus.
    // `enableGlobal2` defaults to false in the build XML.
    for toggle in ["", r#" enableGlobal2="false""#] {
        assert_eq!(
            living_lightning_hit(toggle, true)?,
            (100.0, None),
            "{toggle}"
        );
    }
    let enabled = living_lightning_hit(r#" enableGlobal2="true""#, true)?;
    assert_eq!(enabled, (150.0, Some(5.0)));
    Ok(())
}

/// Totem life and gem level of the main skill of `slots`, with `custom` modifiers.
fn totem_outputs(
    skills: &Value,
    gems: &Value,
    slots: &str,
    custom: &str,
) -> Result<(f64, f64), String> {
    let config = format!(r#"<Input name="customMods" string="{custom}"/>"#);
    let out = eval_build_with_gems(skills, gems, &json!([]), "", slots, &config)?;
    Ok((num(&out, "TotemLife")?, num(&out, "GemLevel")?))
}

#[test]
fn skill_in_ancestral_warrior_totem_uses_its_life_multiplier() -> Result<(), String> {
    let mut totem = skill_with_mods(
        "AncestralWarriorTotemPlayer",
        &["SummonsTotem", "Meta"],
        &[],
    );
    totem["skill_totem_id"] = json!(15);
    let slam = skill_with_mods("SlamTest", &["Attack", "Melee", "Area"], &[]);
    let mut warrior_support = support("SupportAncestralWarriorTotemPlayer", &["UsedByTotem"]);
    warrior_support["add_flags"] = json!(["totem"]);
    let skills = json!([slam, totem, warrior_support]);
    let gems = json!([gem(
        "AncestralWarriorTotemPlayer",
        &["SupportAncestralWarriorTotemPlayer"],
        &["totem", "meta"]
    )]);
    let slots = group(&[("SlamTest", ""), ("AncestralWarriorTotemPlayer", "")]);
    // Level 1 ally life is 100, with 20% more for the Ancestral Warrior Totem type.
    assert_eq!(totem_outputs(&skills, &gems, &slots, "")?.0, 120.0);
    Ok(())
}

#[test]
fn spell_totem_takes_spell_skill_levels_from_its_gem_tag() -> Result<(), String> {
    // Spell Totem has no `Spell` skill type, but its gem has the `spell` tag.
    let mut totem = skill_with_mods("SummonSpellTotemTest", &["SummonsTotem", "Meta"], &[]);
    totem["stat_sets"][0]["base_flags"] = json!(["spell", "totem"]);
    totem["levels"] = json!([
        { "stat_interpolation": [], "level": 1, "level_requirement": 1, "cost": {}, "reservation": {} },
        { "stat_interpolation": [], "level": 2, "level_requirement": 1, "cost": {}, "reservation": {} }
    ]);
    totem["stat_sets"][0]["levels"] = json!([
        { "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] },
        { "level": 2, "actor_level": 2.0, "stat_interpolation": [], "values": [] }
    ]);
    let gems = json!([gem(
        "SummonSpellTotemTest",
        &[],
        &["spell", "totem", "meta"]
    )]);
    let slots = group(&[("SummonSpellTotemTest", "")]);
    let skills = json!([totem]);
    assert_eq!(totem_outputs(&skills, &gems, &slots, "")?, (100.0, 1.0));
    let spell_levels = "+1 to Level of all Spell Skills";
    // The second gem level selects the second monster level, which has 200 ally life.
    assert_eq!(
        totem_outputs(&skills, &gems, &slots, spell_levels)?,
        (200.0, 2.0)
    );
    Ok(())
}

/// Channel and hit time of Detonating Arrow with a minimum stage of `minimum`.
fn detonating_arrow_times(minimum: f64) -> Result<(f64, f64), String> {
    let mut arrow = skill_with_mods(
        "DetonatingArrowPlayer",
        &["Channel", "Spell", "Damage"],
        &[
            base_mod("Multiplier:DetonatingArrowMaxStages", "BASE", 5.0),
            base_mod("Multiplier:DetonatingArrowMinimumStage", "BASE", minimum),
        ],
    );
    arrow["name"] = json!("Detonating Arrow");
    arrow["stat_sets"][0]["constant_stats"] =
        json!([{ "key": "min_fire", "value": 10.0 }, { "key": "max_fire", "value": 10.0 }]);
    let out = eval_build(
        &json!([arrow]),
        &json!([]),
        "",
        &gem_slot("DetonatingArrowPlayer", false),
        "",
    )?;
    Ok((num(&out, "ChannelTime")?, num(&out, "HitTime")?))
}

#[test]
fn detonating_arrow_channels_and_hits_once_per_stage() -> Result<(), String> {
    // The one second cast time repeats for each stage, from the minimum stage plus one.
    assert_eq!(detonating_arrow_times(0.0)?, (1.0, 1.0));
    assert_eq!(detonating_arrow_times(2.0)?, (3.0, 3.0));
    assert_eq!(detonating_arrow_times(9.0)?, (5.0, 5.0));
    Ok(())
}

#[test]
fn detonating_arrow_respects_saved_stage_count_and_attack_hit_speed() -> Result<(), String> {
    let mut arrow = skill_with_mods(
        "DetonatingArrowPlayer",
        &["Channel", "Attack", "Projectile", "Damage"],
        &[
            base_mod("Multiplier:DetonatingArrowMaxStages", "BASE", 4.0),
            json!({
                "name": "DamageGainAsFire",
                "mod_type": "BASE",
                "value": 100.0,
                "flags": 0,
                "keyword_flags": 0,
                "tags": [{"type": "Multiplier", "var": "DetonatingArrowStage"}]
            }),
        ],
    );
    arrow["name"] = json!("Detonating Arrow");
    arrow["stat_sets"][0]["base_flags"] = json!(["attack", "projectile", "channelRelease"]);
    arrow["stat_sets"][0]["constant_stats"] = json!([]);
    arrow["levels"][0]["cooldown"] = json!(1.0);
    let bases = json!([weapon_base("Short Bow", "Bow", 100.0, 5.0, 1.0, None)]);
    let items = r#"<Items activeItemSet="1"><Item id="1">
Rarity: NORMAL
Short Bow
Physical Damage: 100-100
Critical Hit Chance: 5.00%
Attacks per Second: 1.00
</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet></Items>"#;
    let config = r#"<Input name="enemyFireResist" number="0"/>
        <Input name="enemyArmour" number="0"/>
        <Input name="enemyEvasion" number="0"/>"#;
    let eval_stage = |attr: &str| -> Result<pob_poe2::calc::CalcOutput, String> {
        let slot = format!(
            r#"<Skill mainActiveSkill="1" enabled="true">
                <Gem nameSpec="DetonatingArrowPlayer" skillId="DetonatingArrowPlayer" level="1" enabled="true"{attr}/>
            </Skill>"#
        );
        eval_build(&json!([arrow]), &bases, items, &slot, config)
    };

    let one = eval_stage("")?;
    let four = eval_stage(r#" skillStageCount="4""#)?;
    let clamped = eval_stage(r#" skillStageCount="9""#)?;
    let time = num(&one, "Time")?;
    let cd = num(&one, "Cooldown")?;
    assert!((num(&one, "ChannelTime")? - time).abs() < 1e-9);
    assert!((num(&one, "HitTime")? - time).abs() < 1e-9);
    assert!((num(&one, "HitSpeed")? - 1.0 / (time + cd)).abs() < 1e-9);
    assert!((num(&four, "ChannelTime")? - 4.0 * time).abs() < 1e-9);
    assert!((num(&four, "HitTime")? - 4.0 * time).abs() < 1e-9);
    // Attack hit speed adds cooldown (`CalcOffence.lua:3260`).
    assert!((num(&four, "HitSpeed")? - 1.0 / (4.0 * time + cd)).abs() < 1e-9);
    // Stage 1: 100 phys + 100 fire = 200; stage 4: 100 phys + 400 fire = 500 (2.5x).
    let one_hit = num(&one, "MainHand.AverageHit")?;
    let four_hit = num(&four, "MainHand.AverageHit")?;
    assert!(
        (four_hit - one_hit * 2.5).abs() < 1e-6,
        "four={four_hit} one={one_hit}"
    );
    assert_eq!(num(&clamped, "HitTime")?, num(&four, "HitTime")?);
    assert_eq!(num(&clamped, "MainHand.AverageHit")?, four_hit);
    Ok(())
}

/// Game data with the spell `Bolt`, and the supports `Aid1` to `Aid6`. `Aid1` is a lineage
/// support.
fn limit_data() -> Value {
    let mut skills = vec![fire_spell("Bolt", 10.0, 10.0)];
    let mut gems = vec![gem("Bolt", &[], &["spell"])];
    for index in 1..=6 {
        let id = format!("Aid{index}");
        skills.push(support(&id, &[]));
        let mut def = gem(&id, &[], &["support"]);
        def["is_support"] = json!(true);
        def["is_lineage"] = json!(index == 1);
        gems.push(def);
    }
    json!({ "skills": skills, "gems": gems, "bases": [] })
}

/// A group with the label `label`, the spell, and the supports `Aid1` to `Aid<supports>`.
fn labeled_group(label: &str, supports: usize) -> String {
    let aids: Vec<String> = (1..=supports).map(|index| format!("Aid{index}")).collect();
    let gems: Vec<(&str, &str)> = std::iter::once("Bolt")
        .chain(aids.iter().map(String::as_str))
        .map(|id| (id, ""))
        .collect();
    group(&gems).replacen("<Skill ", &format!(r#"<Skill label="{label}" "#), 1)
}

#[test]
fn groups_and_gems_over_their_limits_warn() -> Result<(), String> {
    let data = limit_data();
    let warnings = |groups: &str| -> Result<pob_core::CalcWarnings, String> {
        Ok(eval_build_with_data(&data, "", groups, "")?.calc_warnings)
    };
    // Five supports fit in a group (`CalcSetup.lua:2615`).
    let five = warnings(&labeled_group("A", 5))?;
    assert_eq!(five, pob_core::CalcWarnings::default());
    let six = warnings(&labeled_group("A", 6))?;
    assert_eq!(six.socket_limit, ["A"]);

    // One copy of a lineage support (`CalcPerform.lua:3778-3783`).
    let two = [labeled_group("A", 1), labeled_group("B", 1)].concat();
    let lineage = warnings(&two)?.lineage_limit;
    assert_eq!(lineage.len(), 1);
    assert_eq!(
        (lineage[0].gem.as_str(), lineage[0].max, &lineage[0].groups),
        ("Aid1", 1, &vec!["A".to_owned(), "B".to_owned()])
    );

    // Nine skill slots (`CalcSetup.lua:1033`).
    let groups = |count: usize| {
        (0..count)
            .map(|_| labeled_group("G", 0))
            .collect::<String>()
    };
    assert_eq!(warnings(&groups(9))?.gem_groups, None);
    let ten = warnings(&groups(10))?
        .gem_groups
        .ok_or("no gem group warning")?;
    assert_eq!((ten.max, ten.used), (9, 10));
    Ok(())
}
