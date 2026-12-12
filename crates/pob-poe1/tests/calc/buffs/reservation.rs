//! Effects of reserved mana and life.

use pob_data_gen::game_data::GameDataBundle;
use serde_json::json;

use crate::calc::fixtures::{START_NODE, SkillSpec, eval, gem, group, with_skills};
use crate::calc::skill_fixtures::eval_in_plate_vest;
use crate::{Node, TestResult, data};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// Makes a skill reserve `percent` of `pool`.
fn reserve(bundle: &mut GameDataBundle, id: &str, pool: &str, percent: f64) {
    for skill in bundle.skills.iter_mut().filter(|skill| skill.id == id) {
        for level in &mut skill.levels {
            let key = format!("{pool}ReservationPercent");
            level.reservation.insert(key, percent);
        }
    }
}

#[test]
fn reserved_mana_gives_armour() -> TestResult {
    let armour = |lines: &'static [&'static str]| -> Res<f64> {
        let nodes = [START_NODE, Node(2, "Guard", "notable", lines)];
        let out = eval(&data()?, &group(&["Determination"]), &nodes, &[])?;
        Ok(out.stat("Armour"))
    };
    // Determination reserves 24 of 47 mana.
    assert_eq!(
        armour(&["Grants Armour equal to 100% of your Reserved Mana to you and nearby Allies"])?,
        armour(&[])? + 24.0
    );
    Ok(())
}

#[test]
fn a_herald_reads_its_own_reservation() -> TestResult {
    let mut bundle = with_skills(&[SkillSpec {
        types: &["Buff", "Herald", "Spell", "HasReservation"],
        ..SkillSpec::spell("TestHerald", "herald_stat", [1.0, 1.0], "Unused")
    }])?;
    reserve(&mut bundle, "TestHerald", "mana", 25.0);
    let lines: &[&str] =
        &["Herald Skills have 5% more Buff Effect for every 10% of Maximum Mana they Reserve"];
    let nodes = [START_NODE, Node(2, "Herald", "notable", lines)];
    let groups = format!("{}{}", group(&["TestHerald"]), group(&["Determination"]));
    let out = eval(&bundle, &groups, &nodes, &[])?;
    assert_eq!(out.stat("HeraldBuffEffectMod"), 1.1);
    Ok(())
}

#[test]
fn a_second_aura_of_a_name_reads_the_reservation_of_the_first() -> TestResult {
    let lines: &[&str] =
        &["Aura Skills have 1% more Aura Effect per 2% of maximum Mana they Reserve"];
    let nodes = [START_NODE, Node(2, "Supreme Ego", "keystone", lines)];
    let first = group(&["Determination"]);
    let second = group(&["Determination", "TestAuraSupport"]);
    let out = eval(&data()?, &format!("{first}{second}"), &nodes, &[])?;
    // The first reserves 24 of 47 mana (51%), the second 31 (65%). Upstream gives both
    // 25% more effect, and the second 50% increased: 100 * 1.5 * 1.25 = 187 Armour, not 198.
    assert_eq!(out.stat("ManaReserved"), 47.0);
    assert_eq!(out.stat("Armour"), 187.0);
    Ok(())
}

#[test]
fn blood_sacrament_reserves_life_for_each_stage() -> TestResult {
    let mut bundle = with_skills(&[SkillSpec {
        types: &["Spell", "Channel", "HasReservation"],
        ..SkillSpec::spell(
            "Sacrament",
            "max_stages",
            [10.0, 10.0],
            "Multiplier:BloodSacramentMaxStages",
        )
    }])?;
    reserve(&mut bundle, "Sacrament", "life", 2.0);
    for skill in bundle.skills.iter_mut().filter(|s| s.id == "Sacrament") {
        "Blood Sacrament".clone_into(&mut skill.name);
    }
    let reserved = |attrs: &str| -> Res<f64> {
        let gem = gem("Sacrament").replace("<Gem ", &format!("<Gem {attrs} "));
        let groups = format!(r#"<Skill enabled="true" slot="">{gem}</Skill>"#);
        let out = eval(&bundle, &groups, &[START_NODE], &[])?;
        Ok((out.stat("LifeReserved") / out.stat("Life") * 10.0).round() * 10.0)
    };
    assert_eq!(reserved("")?, 20.0);
    assert_eq!(reserved(r#"skillStageCount="5""#)?, 10.0);
    Ok(())
}

#[test]
fn a_socketed_gem_has_the_reservation_efficiency_of_its_kind() -> TestResult {
    let mut bundle = data()?;
    for gem in bundle.gems.iter_mut().filter(|g| g.name == "Determination") {
        gem.tags = vec!["curse".to_owned()];
    }
    let reserved = |line: &str| -> Res<f64> {
        Ok(eval_in_plate_vest(&bundle, "Determination", line)?.stat("ManaReserved"))
    };
    assert_eq!(reserved("")?, 24.0);
    let curses = "Socketed Curse Gems have 100% increased Reservation Efficiency";
    assert_eq!(reserved(curses)?, 12.0);
    let golems = "Socketed Golem Gems have 100% increased Reservation Efficiency";
    assert_eq!(reserved(golems)?, 24.0);
    Ok(())
}

#[test]
fn a_buff_can_let_wither_affect_the_player() -> TestResult {
    let bundle = with_skills(&[SkillSpec {
        types: &["Buff", "Spell"],
        mod_type: "FLAG",
        mod_val: json!(true),
        tags: json!([{"type": "GlobalEffect", "effectType": "Buff"}]),
        ..SkillSpec::spell("Aspect", "wither", [1.0, 1.0], "Condition:CanBeWithered")
    }])?;
    let taken = |groups: &str| -> Res<f64> {
        let out = eval(&bundle, groups, &[START_NODE], &[])?;
        Ok(out.stat("ChaosTakenReflect"))
    };
    assert_eq!(taken("")?, 1.0);
    // The player has 15 stacks of 6 percent by default.
    assert_eq!(taken(&group(&["Aspect"]))?, 1.9);
    Ok(())
}

#[test]
fn modifiers_read_negative_unreserved_mana_as_zero() -> TestResult {
    let mut bundle = data()?;
    reserve(&mut bundle, "Determination", "mana", 150.0);
    let line = &["+1 to Armour per 1 Unreserved Maximum Mana"];
    let nodes = [START_NODE, Node(2, "Unreserved", "notable", line)];
    let out = eval(&bundle, &group(&["Determination"]), &nodes, &[])?;
    // Determination reserves 71 of 47 mana.
    assert_eq!(out.stat("ManaUnreserved"), -24.0);
    assert_eq!(out.stat("Armour"), 100.0);
    Ok(())
}

#[test]
fn blood_sacrament_scales_with_the_life_that_it_reserves() -> TestResult {
    let min_base = |percent: f64| -> Res<f64> {
        let mut bundle = with_skills(&[SkillSpec {
            types: &["Spell", "Damage", "Channel", "HasReservation"],
            tags: json!([{"type": "Multiplier", "var": "ChannelledLifeReservedPercentPerStage"}]),
            ..SkillSpec::spell(
                "BloodSacramentUnique",
                "spell_minimum_base_physical_damage",
                [1.0, 1.0],
                "PhysicalMin",
            )
        }])?;
        reserve(&mut bundle, "BloodSacramentUnique", "life", percent);
        for skill in bundle
            .skills
            .iter_mut()
            .filter(|s| s.id == "BloodSacramentUnique")
        {
            "Blood Sacrament".clone_into(&mut skill.name);
        }
        let out = eval(
            &bundle,
            &group(&["BloodSacramentUnique"]),
            &[START_NODE],
            &[],
        )?;
        Ok(out.stat("PhysicalMinBase"))
    };
    assert_eq!(min_base(2.0)?, 2.0);
    // Without a reservation, the skill counts 3% of life for each stage.
    assert_eq!(min_base(0.0)?, 3.0);
    Ok(())
}
