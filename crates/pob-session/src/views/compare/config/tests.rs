//! Tests of the rows of the config comparison.

use pob_build::{ConfigOptionView, ConfigSectionView};
use pob_data_gen::game_data::ConfigOptionKind;

use super::{CompareConfigSection, compare_config_sections};
use crate::BuildView;
use crate::edit::config::ConfigValue;
use crate::edit::sets::compare::ComparedEdit;
use crate::tests::{POE1_XML, test_state};
use crate::views::config_tab::{CharacterChoice, ConfigEdit};
use crate::views::config_views::{ConfigKind, ConfigView};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// An option. `excluded` leaves it hidden in the comparison with Show All.
fn option(name: &str, kind: ConfigOptionKind, excluded: bool) -> ConfigOptionView {
    ConfigOptionView {
        id: name.to_owned(),
        name: name.to_owned(),
        label: format!("{name}:"),
        kind,
        choices: Vec::new(),
        default: None,
        placeholder: None,
        limit: None,
        tooltip: None,
        hide_if_invalid: false,
        show_all_excluded: false,
        compare_show_all_excluded: excluded,
    }
}

fn section(name: &str, options: Vec<ConfigOptionView>) -> ConfigSectionView {
    ConfigSectionView {
        name: name.to_owned(),
        column: Some(1),
        headings: Vec::new(),
        options,
    }
}

fn sections() -> Vec<ConfigSectionView> {
    vec![
        section(
            "Combat",
            vec![
                option("power", ConfigOptionKind::Check, false),
                option("level", ConfigOptionKind::Count, false),
                option("hidden", ConfigOptionKind::Check, true),
            ],
        ),
        section(
            "Custom Modifiers",
            vec![option("custom", ConfigOptionKind::Check, false)],
        ),
    ]
}

/// The build of `POE1_XML` with the inputs `config` and the used options `used`.
fn build(
    config: &[(&str, ConfigKind, &str)],
    used: &[&str],
) -> Result<BuildView, Box<dyn std::error::Error>> {
    let state = test_state();
    state.import_build(POE1_XML)?;
    let mut build = state.build_view()?.ok_or("missing build view")?;
    build.config = config
        .iter()
        .map(|(name, kind, value)| ConfigView {
            name: (*name).to_owned(),
            kind: *kind,
            value: (*value).to_owned(),
        })
        .collect();
    build.visible_config_options = used.iter().map(|id| (*id).to_owned()).collect();
    build.bandit = None;
    build.pantheon_major = None;
    build.pantheon_minor = None;
    Ok(build)
}

fn rows(sections: &[CompareConfigSection<'_>]) -> Vec<(String, bool)> {
    sections
        .iter()
        .flat_map(|section| &section.rows)
        .map(|row| (row.option.name.clone(), row.differs))
        .collect()
}

#[test]
fn lists_the_differing_options_first_and_equal_no_input_values_do_not_differ() -> TestResult {
    let catalog = sections();
    let primary = build(&[("level", ConfigKind::Number, "0")], &["power", "level"])?;
    let compared = build(&[("power", ConfigKind::Bool, "true")], &[])?;
    let shown = compare_config_sections(&catalog, &primary, &compared, "", false);
    assert_eq!(
        rows(&shown),
        [("power".to_owned(), true), ("level".to_owned(), false)]
    );
    assert_eq!(shown[0].title(), "Combat (1 different)");
    Ok(())
}

#[test]
fn shows_all_options_but_the_excluded_ones_and_the_skipped_sections_with_show_all() -> TestResult {
    let catalog = sections();
    let primary = build(&[], &[])?;
    let shown = compare_config_sections(&catalog, &primary, &primary, "", true);
    assert_eq!(
        rows(&shown),
        [("power".to_owned(), false), ("level".to_owned(), false)]
    );
    assert_eq!(shown[0].title(), "Combat");
    let searched = compare_config_sections(&catalog, &primary, &primary, "lev", true);
    assert_eq!(rows(&searched), [("level".to_owned(), false)]);
    let grouped = compare_config_sections(&catalog, &primary, &primary, "(pow|lev) -lev", true);
    assert_eq!(rows(&grouped), [("power".to_owned(), false)]);
    Ok(())
}

#[test]
fn an_edit_of_an_option_is_the_same_edit_of_the_compared_build() {
    let name = || "usePowerCharges".to_owned();
    let set = ConfigEdit::Set {
        name: name(),
        value: ConfigValue::Bool { value: true },
    };
    assert_eq!(
        ComparedEdit::from(set),
        ComparedEdit::Config {
            name: name(),
            value: ConfigValue::Bool { value: true }
        }
    );
    assert_eq!(
        ComparedEdit::from(ConfigEdit::Remove { name: name() }),
        ComparedEdit::RemoveConfig { name: name() }
    );
    let bandit = ConfigEdit::Character {
        choice: CharacterChoice::Bandit,
        value: "Oak".to_owned(),
    };
    assert_eq!(
        ComparedEdit::from(bandit),
        ComparedEdit::CharacterChoices {
            bandit: Some("Oak".to_owned()),
            pantheon_major: None,
            pantheon_minor: None
        }
    );
}
