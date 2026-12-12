//! Modifiers of the sockets of an item and of the gems in them.

use pob_data_gen::game_data::{GameDataBundle, GemColor};
use pob_poe1::calc::Poe1CalcOutput;

use crate::calc::fixtures::{START_NODE, eval_bundle, gem};
use crate::{Gear, Node, Spec, TestResult, data, item};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// Test data where Determination is red and `TestAuraSupport` is blue.
fn colored_data() -> Res<GameDataBundle> {
    let mut bundle = data()?;
    let colors = [
        ("Determination", "strength", GemColor::Red),
        ("TestAuraSupport", "intelligence", GemColor::Blue),
    ];
    for (name, tag, color) in colors {
        for gem in bundle.gems.iter_mut().filter(|gem| gem.name == name) {
            gem.tags = vec![tag.to_owned()];
        }
        for skill in bundle.skills.iter_mut().filter(|skill| skill.id == name) {
            skill.color = Some(color);
        }
    }
    Ok(bundle)
}

/// A body armour with sockets and one line, and gems in it. Determination is red, and
/// `TestAuraSupport` is blue. Determination gives 100 armour at level 1, and 120 at level 2.
fn body(sockets: &str, line: &str, gems: &[&str]) -> Res<Poe1CalcOutput> {
    let bundle = colored_data()?;
    let gems: String = gems.iter().map(|name| gem(name)).collect();
    let groups = format!(r#"<Skill enabled="true" slot="Body Armour">{gems}</Skill>"#);
    let gear = [Gear {
        slot: "Body Armour",
        text: item("Plate Vest", &[]).replace(
            "Item Level: 80\nImplicits: 0\n",
            &format!("Sockets: {sockets}\nItem Level: 80\nImplicits: 0\n{line}\n"),
        ),
    }];
    let spec = Spec {
        gear: &gear,
        groups: &groups,
        ..Spec::default()
    };
    let keystone = Node(
        2,
        "Vaal Pact",
        "keystone",
        &["+50 to maximum Energy Shield"],
    );
    eval_bundle(&spec, &[START_NODE, keystone], &bundle)
}

#[test]
fn a_red_socket_raises_the_level_of_the_gem_in_it() -> TestResult {
    let armour = |sockets: &str| -> Res<f64> {
        let line = "Gems Socketed in Red Sockets have +1 to Level";
        Ok(body(sockets, line, &["Determination"])?.stat("Armour"))
    };
    assert_eq!(armour("R-B")?, 220.0);
    assert_eq!(armour("B-R")?, 200.0);
    Ok(())
}

#[test]
fn a_gem_color_gives_a_modifier_to_the_character() -> TestResult {
    let resist =
        |line: &str, gems: &[&str]| -> Res<f64> { Ok(body("B-B", line, gems)?.stat("FireResist")) };
    let first = "+30% to Fire Resistance when Socketed with a Red Gem";
    let base = resist("", &["Determination"])?;
    assert_eq!(resist(first, &["Determination"])?, base + 30.0);
    // Only the first socket counts.
    let gems = ["TestAuraSupport", "Determination"];
    assert_eq!(resist(first, &gems)?, base);
    Ok(())
}

#[test]
fn a_keystone_needs_gems_of_one_color() -> TestResult {
    let has_vaal_pact = |gems: &[&str]| -> Res<bool> {
        let line = "You have Vaal Pact while all Socketed Gems are Red";
        Ok(body("R-R", line, gems)?.stat("EnergyShield") > 0.0)
    };
    assert!(has_vaal_pact(&["Determination"])?);
    assert!(!has_vaal_pact(&["Determination", "TestAuraSupport"])?);
    assert!(!has_vaal_pact(&[])?);
    Ok(())
}

#[test]
fn an_item_without_sockets_has_no_matching_socket() -> TestResult {
    let quality =
        |line: &str| -> Res<f64> { Ok(body("R-R", line, &["Determination"])?.stat("GemQuality")) };
    assert_eq!(quality("")?, 10.0);
    for line in ["Has no Sockets", "Has 6 Abyssal Sockets"] {
        assert_eq!(quality(line)?, 0.0, "{line}");
    }
    Ok(())
}

#[test]
fn a_granted_skill_gets_the_quality_of_a_socket_of_its_color() -> TestResult {
    let quality = |sockets: &str| -> Res<f64> {
        let gear = [Gear {
            slot: "Body Armour",
            text: item("Plate Vest", &["Grants Level 1 Determination"]).replace(
                "Item Level: 80\n",
                &format!("Sockets: {sockets}\nItem Level: 80\n"),
            ),
        }];
        let spec = Spec {
            gear: &gear,
            ..Spec::default()
        };
        // As Animate Guardian's Weapon, the granted skill has no gem.
        let mut bundle = colored_data()?;
        bundle.gems.retain(|gem| gem.name != "Determination");
        Ok(eval_bundle(&spec, &[START_NODE], &bundle)?.stat("GemQuality"))
    };
    assert_eq!(quality("R-B")?, 10.0);
    assert_eq!(quality("B-R")?, 0.0);
    Ok(())
}

#[test]
fn socketed_supports_can_have_no_effect() -> TestResult {
    let gems = ["Determination", "TestAuraSupport"];
    assert_eq!(body("R-B", "", &gems)?.stat("Armour"), 250.0);
    let line = "Socketed Support Gems have no effect";
    assert_eq!(body("R-B", line, &gems)?.stat("Armour"), 200.0);
    Ok(())
}

#[test]
fn a_line_can_count_the_socketed_skill_gems() -> TestResult {
    let hit = |line: &str, gems: &[&str]| -> Res<f64> {
        Ok(body("R-R-R", line, gems)?.stat("MainHand.PhysicalHitAverage"))
    };
    let line = "Socketed Gems deal 20% more damage per Socketed Skill Gem";
    let gems = ["TestStrike", "Determination", "Brutality"];
    let base = hit("", &gems)?;
    assert!(base > 0.0);
    // The damage range is rounded.
    assert!((hit(line, &gems)? / base - 1.4).abs() < 0.1);
    Ok(())
}

#[test]
fn more_gems_than_sockets_names_the_slot() -> TestResult {
    // `CalcSetup.lua:1395-1400`: an abyssal socket holds no gem.
    let over = body("R-A", "", &["Determination", "TestAuraSupport"])?;
    assert_eq!(over.calc_warnings.socket_limit, ["Body Armour"]);
    let fits = body("R-B", "", &["Determination", "TestAuraSupport"])?;
    assert_eq!(fits.calc_warnings.socket_limit, [] as [String; 0]);
    Ok(())
}
