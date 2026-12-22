//! The modifiers of the selected pantheon gods come from the pantheon table of the game data.

use pob_data_gen::game_data::{GameDataBundle, PantheonSoulDef};

use crate::{Spec, TestResult, data, run_with_bundle};

/// Gives the pantheon god `id` the souls with these lines.
fn set_souls(bundle: &mut GameDataBundle, id: &str, souls: &[&[&str]]) -> TestResult {
    let god = bundle
        .pantheons
        .iter_mut()
        .find(|god| god.id == id)
        .ok_or("missing god")?;
    god.souls = souls
        .iter()
        .enumerate()
        .map(|(index, lines)| PantheonSoulDef {
            name: format!("Soul {index}"),
            lines: lines.iter().map(|&line| line.to_owned()).collect(),
        })
        .collect();
    Ok(())
}

/// The life of the build with these config inputs.
fn life(bundle: &GameDataBundle, config: &[&str]) -> Result<f64, Box<dyn std::error::Error>> {
    let spec = Spec {
        config,
        ..Spec::default()
    };
    Ok(run_with_bundle(&spec, bundle)?.stat("Life"))
}

#[test]
fn every_soul_of_the_selected_gods_applies_its_data_lines() -> TestResult {
    let mut bundle = data()?;
    set_souls(
        &mut bundle,
        "Lunaris",
        &[&["+10 to maximum Life"], &["+5 to maximum Life"]],
    )?;
    set_souls(&mut bundle, "Yugul", &[&["+1 to maximum Life"]])?;
    let major = r#"<Input name="pantheonMajorGod" string="Lunaris"/>"#;
    let minor = r#"<Input name="pantheonMinorGod" string="Yugul"/>"#;
    let none = life(&bundle, &[])?;
    let cleared = r#"<Input name="pantheonMajorGod" string="None"/>"#;
    assert_eq!(life(&bundle, &[cleared])?, none);
    assert_eq!(life(&bundle, &[major])?, none + 15.0);
    assert_eq!(life(&bundle, &[major, minor])?, none + 16.0);

    set_souls(&mut bundle, "Lunaris", &[&["+20 to maximum Life"]])?;
    assert_eq!(life(&bundle, &[major])?, none + 20.0, "the data changed");
    Ok(())
}

#[test]
fn a_god_that_the_data_does_not_have_adds_nothing() -> TestResult {
    let mut bundle = data()?;
    set_souls(&mut bundle, "Lunaris", &[&["+10 to maximum Life"]])?;
    let none = life(&bundle, &[])?;
    bundle.pantheons.retain(|god| god.id != "Lunaris");
    let major = r#"<Input name="pantheonMajorGod" string="Lunaris"/>"#;
    assert_eq!(life(&bundle, &[major])?, none);
    Ok(())
}
