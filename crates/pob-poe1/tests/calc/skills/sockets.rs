//! Modifiers of the sockets of an item and of the gems in them.

use pob_poe1::calc::Poe1CalcOutput;

use crate::calc::fixtures::{START_NODE, eval_bundle, gem};
use crate::{Gear, Node, Spec, TestResult, data, item};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// A body armour with sockets and one line, and gems in it. Determination is red, and
/// `TestAuraSupport` is blue. Determination gives 100 armour at level 1, and 120 at level 2.
fn body(sockets: &str, line: &str, gems: &[&str]) -> Res<Poe1CalcOutput> {
    let mut bundle = data()?;
    for gem in &mut bundle.gems {
        let color = match gem.name.as_str() {
            "Determination" => "strength",
            "TestAuraSupport" => "intelligence",
            _ => continue,
        };
        gem.tags = vec![color.to_owned()];
    }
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
