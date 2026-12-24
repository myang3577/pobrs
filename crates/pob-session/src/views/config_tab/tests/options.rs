//! Option values, list entries, and the edits that the controls make.

use pob_data_gen::game_data::{ConfigOptionKind, ConfigOptionValue};

use super::{TestResult, build, choice, list_option, option, row, saved, section, text};
use crate::BuildView;
use crate::edit::config::ConfigValue;
use crate::tests::loaded_state;
use crate::views::config_tab::{CharacterChoice, ConfigEdit, NOT_SET, config_edit, list_choices};
use crate::views::config_views::{ConfigKind, ConfigView};
use pob_build::ConfigOptionView;

#[test]
fn marks_a_saved_value_that_differs_from_the_default_as_changed() -> TestResult {
    let count = section("General", vec![option("7", ConfigOptionKind::Count)]);
    let mut build = build()?;
    assert!(!row(&count, &build).ok_or("row")?.value.changed);
    saved(&mut build, "option7", "4");
    let value = row(&count, &build).ok_or("row")?.value;
    assert!(value.changed);
    assert_eq!(value.saved.as_deref(), Some("4"));
    Ok(())
}

#[test]
fn shows_the_default_of_a_list_and_the_choices_of_a_build_file() -> TestResult {
    let list = section("General", vec![list_option()]);
    let mut build = build()?;
    assert_eq!(row(&list, &build).ok_or("row")?.value.shown, "-60");
    saved(&mut build, "resistancePenalty", "0");
    let none = row(&list, &build).ok_or("row")?.value;
    assert_eq!((none.shown.as_str(), none.changed), ("0", true));
    build.config.clear();
    saved(&mut build, "resistancePenalty", "One  Two");
    assert_eq!(row(&list, &build).ok_or("row")?.value.shown, "One\n\tTwo");
    Ok(())
}

#[test]
fn reads_a_number_that_an_older_build_saved_as_a_boolean() -> TestResult {
    let count = section("General", vec![option("7", ConfigOptionKind::Count)]);
    let mut build = build()?;
    saved(&mut build, "option7", "true");
    assert_eq!(row(&count, &build).ok_or("row")?.value.shown, "1");
    Ok(())
}

#[test]
fn takes_the_placeholder_of_the_build_before_the_one_of_the_option() -> TestResult {
    let count = section(
        "General",
        vec![ConfigOptionView {
            placeholder: Some(5.),
            ..option("7", ConfigOptionKind::Count)
        }],
    );
    let mut build = build()?;
    assert_eq!(row(&count, &build).ok_or("row")?.value.placeholder, "5");
    build.config_placeholders.push(ConfigView {
        name: "option7".to_owned(),
        kind: ConfigKind::Number,
        value: "9".to_owned(),
    });
    assert_eq!(row(&count, &build).ok_or("row")?.value.placeholder, "9");
    Ok(())
}

#[test]
fn reads_the_character_choices_of_the_build() -> TestResult {
    let bandit = section(
        "General",
        vec![ConfigOptionView {
            name: "bandit".to_owned(),
            choices: vec![choice("Kill all", text("None")), choice("Oak", text("Oak"))],
            default: Some(text("None")),
            ..option("1", ConfigOptionKind::List)
        }],
    );
    let mut build = build()?;
    build.bandit = Some("Oak".to_owned());
    let value = row(&bandit, &build).ok_or("row")?.value;
    assert_eq!((value.shown.as_str(), value.changed), ("Oak", true));
    Ok(())
}

#[test]
fn lists_not_set_and_an_unknown_saved_value() {
    let free = ConfigOptionView {
        choices: vec![choice("Augyre", text("Augyre"))],
        ..option("4", ConfigOptionKind::List)
    };
    let labels = |shown: &str| -> Vec<String> {
        list_choices(&free, shown)
            .into_iter()
            .map(|choice| choice.label)
            .collect()
    };
    assert_eq!(labels(""), [NOT_SET, "Augyre"]);
    assert_eq!(labels("Other"), [NOT_SET, "Augyre", "Other"]);
    assert_eq!(
        list_choices(&list_option(), "-60").len(),
        list_option().choices.len()
    );
}

#[test]
fn saves_only_values_that_are_not_the_default() -> TestResult {
    let check = section(
        "Quests",
        vec![ConfigOptionView {
            default: Some(ConfigOptionValue::Bool(true)),
            ..option("5", ConfigOptionKind::Check)
        }],
    );
    let mut build = build()?;
    let unsaved = row(&check, &build).ok_or("row")?;
    assert_eq!(
        config_edit(&unsaved, Some(&ConfigOptionValue::Bool(false))),
        Some(ConfigEdit::Set {
            name: "option5".to_owned(),
            value: ConfigValue::Bool { value: false }
        })
    );
    assert_eq!(
        config_edit(&unsaved, Some(&ConfigOptionValue::Bool(true))),
        None
    );
    assert_eq!(config_edit(&unsaved, None), None);
    saved(&mut build, "option5", "false");
    let changed = row(&check, &build).ok_or("row")?;
    let remove = Some(ConfigEdit::Remove {
        name: "option5".to_owned(),
    });
    assert_eq!(
        config_edit(&changed, Some(&ConfigOptionValue::Bool(true))),
        remove
    );
    assert_eq!(config_edit(&changed, None), remove);
    Ok(())
}

#[test]
fn sets_character_choices_outside_the_config_set() -> TestResult {
    let gods = section(
        "General",
        vec![ConfigOptionView {
            name: "pantheonMajorGod".to_owned(),
            default: Some(text("None")),
            ..option("2", ConfigOptionKind::List)
        }],
    );
    let build = build()?;
    assert_eq!(
        config_edit(&row(&gods, &build).ok_or("row")?, Some(&text("Lunaris"))),
        Some(ConfigEdit::Character {
            choice: CharacterChoice::PantheonMajor,
            value: "Lunaris".to_owned()
        })
    );
    Ok(())
}

#[test]
fn a_reset_of_a_character_choice_sets_its_default() -> TestResult {
    let gods = section(
        "General",
        vec![ConfigOptionView {
            name: "bandit".to_owned(),
            default: Some(text("None")),
            ..option("1", ConfigOptionKind::List)
        }],
    );
    let mut build = build()?;
    build.bandit = None;
    assert_eq!(config_edit(&row(&gods, &build).ok_or("row")?, None), None);
    build.bandit = Some("Oak".to_owned());
    assert_eq!(
        config_edit(&row(&gods, &build).ok_or("row")?, None),
        Some(ConfigEdit::Character {
            choice: CharacterChoice::Bandit,
            value: "None".to_owned()
        })
    );
    Ok(())
}

#[test]
fn applies_and_clears_config_edits_in_the_build() -> TestResult {
    let state = loaded_state()?;
    let set = |name: &str| ConfigEdit::Set {
        name: name.to_owned(),
        value: ConfigValue::Number { value: 30. },
    };
    let remove = |name: &str| ConfigEdit::Remove {
        name: name.to_owned(),
    };
    let bandit = |value: &str| ConfigEdit::Character {
        choice: CharacterChoice::Bandit,
        value: value.to_owned(),
    };
    let changed = |build: &BuildView| build.config.len();
    let edited =
        state.apply_config_edits(vec![set("multiplierRage"), set("multiplierDefiance")])?;
    assert!(
        edited
            .config
            .iter()
            .any(|input| input.name == "multiplierRage" && input.value == "30")
    );
    let count = changed(&edited);
    let cleared =
        state.apply_config_edits(vec![remove("multiplierRage"), remove("multiplierDefiance")])?;
    assert_eq!(changed(&cleared), count - 2);
    assert_eq!(
        changed(&state.undo_build()?),
        count,
        "two edits are one undo step"
    );

    let oak = state.apply_config_edits(vec![bandit("Oak")])?;
    assert_eq!(oak.bandit.as_deref(), Some("Oak"));
    assert!(
        state
            .apply_config_edits(vec![remove("multiplierRage"), bandit("Bob")])
            .is_err()
    );
    let after = state.build_view()?.ok_or("no build")?;
    assert_eq!(changed(&after), count, "a failed batch changes nothing");
    Ok(())
}
