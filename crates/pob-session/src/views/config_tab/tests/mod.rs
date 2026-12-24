//! Tests of the Configuration tab view models, with the fixtures that they share.

mod catalog;
mod effect;
mod label;
mod options;
mod tooltip;

use pob_build::{ConfigChoiceView, ConfigOptionView, ConfigSectionView};
use pob_data_gen::game_data::{ConfigOptionKind, ConfigOptionValue};

use super::{OptionRow, option_rows};
use crate::BuildView;
use crate::tests::{POE1_XML, test_state};
use crate::views::config_views::{ConfigKind, ConfigView};

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

pub(super) fn option(id: &str, kind: ConfigOptionKind) -> ConfigOptionView {
    ConfigOptionView {
        id: id.to_owned(),
        name: format!("option{id}"),
        label: format!("Option {id}"),
        kind,
        choices: Vec::new(),
        default: None,
        placeholder: None,
        limit: None,
        tooltip: None,
        hide_if_invalid: false,
        show_all_excluded: false,
        compare_show_all_excluded: false,
    }
}

pub(super) fn choice(label: &str, value: ConfigOptionValue) -> ConfigChoiceView {
    ConfigChoiceView {
        label: label.to_owned(),
        value,
        tooltip: None,
        boss_damage_type: None,
    }
}

pub(super) fn text(value: &str) -> ConfigOptionValue {
    ConfigOptionValue::Text(value.to_owned())
}

pub(super) fn section(name: &str, options: Vec<ConfigOptionView>) -> ConfigSectionView {
    ConfigSectionView {
        name: name.to_owned(),
        column: Some(1),
        headings: Vec::new(),
        options,
    }
}

pub(super) fn list_option() -> ConfigOptionView {
    ConfigOptionView {
        name: "resistancePenalty".to_owned(),
        choices: vec![
            choice("None", ConfigOptionValue::Number(0.)),
            choice("Act 10", ConfigOptionValue::Number(-60.)),
            choice("Two lines", text("One\n\tTwo")),
        ],
        default: Some(ConfigOptionValue::Number(-60.)),
        ..option("7", ConfigOptionKind::List)
    }
}

pub(super) fn build() -> Result<BuildView, Box<dyn std::error::Error>> {
    let state = test_state();
    state.import_build(POE1_XML)?;
    let mut build = state.build_view()?.ok_or("missing build view")?;
    build.config.clear();
    build.visible_config_options.clear();
    build.config_placeholders.clear();
    build.config_condition_sources.clear();
    Ok(build)
}

pub(super) fn saved(build: &mut BuildView, name: &str, value: &str) {
    build.config.push(ConfigView {
        name: name.to_owned(),
        kind: ConfigKind::Text,
        value: value.to_owned(),
    });
}

pub(super) fn row<'a>(section: &'a ConfigSectionView, build: &BuildView) -> Option<OptionRow<'a>> {
    option_rows(section, build).into_iter().next()
}

pub(super) fn uses(build: &mut BuildView, ids: &[&str]) {
    build.visible_config_options = ids.iter().map(|id| (*id).to_owned()).collect();
}
