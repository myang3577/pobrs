//! The rows of the config comparison of upstream `CompareTab:LayoutConfigView`.

use std::collections::{HashMap, HashSet};

use pob_build::{ConfigOptionView, ConfigSectionView};
use pob_data_gen::game_data::ConfigOptionKind;
use pob_format::search::SearchQuery;

use crate::BuildView;
use crate::edit::sets::compare::ComparedEdit;
use crate::views::config_tab::{CharacterChoice, ConfigEdit, OptionRow, OptionValue, option_rows};

/// Sections that the comparison leaves out, as upstream does.
const SKIPPED_SECTIONS: [&str; 2] = ["Custom Modifiers", "Map Modifiers and Player Debuffs"];

/// Width of a section box of the comparison (`LAYOUT.configSectionWidth`).
pub const SECTION_WIDTH: f32 = 560.;
/// Gap between the section boxes of the comparison.
pub const SECTION_GAP: f32 = 24.;

/// An option with its value in both builds.
#[derive(Debug, Clone, PartialEq)]
pub struct CompareConfigRow<'a> {
    /// The option.
    pub option: &'a ConfigOptionView,
    /// Its value in the active build.
    pub primary: OptionValue,
    /// Its value in the compared build.
    pub compared: OptionValue,
    /// Whether the builds set the option to values that differ.
    pub differs: bool,
}

/// A section of the comparison.
#[derive(Debug, Clone, PartialEq)]
pub struct CompareConfigSection<'a> {
    /// Section heading.
    pub name: &'a str,
    /// Preferred column, numbered from one.
    pub column: Option<u8>,
    /// The rows that differ first, then the others.
    pub rows: Vec<CompareConfigRow<'a>>,
}

impl CompareConfigSection<'_> {
    /// The title of the box: the name, with the count of the rows that differ.
    #[must_use]
    pub fn title(&self) -> String {
        match self.rows.iter().filter(|row| row.differs).count() {
            0 => self.name.to_owned(),
            diffs => format!("{} ({diffs} different)", self.name),
        }
    }
}

impl From<ConfigEdit> for ComparedEdit {
    /// The same edit of the compared build. A character choice keeps the other choices.
    fn from(edit: ConfigEdit) -> Self {
        match edit {
            ConfigEdit::Set { name, value } => Self::Config { name, value },
            ConfigEdit::Remove { name } => Self::RemoveConfig { name },
            ConfigEdit::Character { choice, value } => {
                let of = |kind: CharacterChoice| (choice == kind).then(|| value.clone());
                Self::CharacterChoices {
                    bandit: of(CharacterChoice::Bandit),
                    pantheon_major: of(CharacterChoice::PantheonMajor),
                    pantheon_minor: of(CharacterChoice::PantheonMinor),
                }
            }
        }
    }
}

/// The saved value, with the value of no input for none, as `NormalizeConfigVals` has it.
fn normalized(option: &ConfigOptionView, value: &OptionValue) -> String {
    let saved = value.saved.as_deref();
    match option.kind {
        ConfigOptionKind::Check => (saved == Some("true")).to_string(),
        ConfigOptionKind::List => saved.unwrap_or_default().to_owned(),
        _ => {
            let text = saved.unwrap_or_default().trim();
            let number = if text.is_empty() {
                Some(0.)
            } else {
                text.parse::<f64>().ok()
            };
            number.map_or_else(|| "NaN".to_owned(), |number| (number + 0.).to_string())
        }
    }
}

/// Whether the section name, the option name, its label, and the labels of its choices match
/// `search`.
fn matches(section: &ConfigSectionView, option: &ConfigOptionView, search: &SearchQuery) -> bool {
    let lines: Vec<&str> = [&section.name, &option.name, &option.label]
        .into_iter()
        .chain(option.choices.iter().map(|choice| &choice.label))
        .map(String::as_str)
        .collect();
    search.matches_text(&lines)
}

/// The rows of `section` in `build` that match the search.
fn section_rows<'a>(
    section: &'a ConfigSectionView,
    build: &BuildView,
    search: &SearchQuery,
) -> Vec<OptionRow<'a>> {
    option_rows(section, build)
        .into_iter()
        .filter(|row| matches(section, row.option, search))
        .collect()
}

/// The sections of the comparison: in each, the options whose values differ, then the options
/// that either build uses, or all options with "Show All Configurations". `query` filters them.
#[must_use]
pub fn compare_config_sections<'a>(
    sections: &'a [ConfigSectionView],
    primary: &BuildView,
    compared: &BuildView,
    query: &str,
    show_all: bool,
) -> Vec<CompareConfigSection<'a>> {
    let search = SearchQuery::parse(query);
    let kept: Vec<&ConfigSectionView> = sections
        .iter()
        .filter(|section| !SKIPPED_SECTIONS.contains(&section.name.as_str()))
        .collect();
    let compared_rows: HashMap<&str, OptionValue> = kept
        .iter()
        .flat_map(|section| section_rows(section, compared, &search))
        .map(|row| (row.option.id.as_str(), row.value))
        .collect();
    let used: HashSet<&str> = primary
        .visible_config_options
        .iter()
        .chain(&compared.visible_config_options)
        .map(String::as_str)
        .collect();
    kept.into_iter()
        .filter_map(|section| {
            let merged: Vec<CompareConfigRow<'a>> = section_rows(section, primary, &search)
                .into_iter()
                .filter_map(|row| {
                    let compared = compared_rows.get(row.option.id.as_str())?.clone();
                    let differs =
                        normalized(row.option, &row.value) != normalized(row.option, &compared);
                    Some(CompareConfigRow {
                        option: row.option,
                        primary: row.value,
                        compared,
                        differs,
                    })
                })
                .collect();
            let (differing, common): (Vec<_>, Vec<_>) =
                merged.into_iter().partition(|row| row.differs);
            let shown = |row: &CompareConfigRow<'_>| {
                used.contains(row.option.id.as_str())
                    || (show_all && !row.option.compare_show_all_excluded)
            };
            let rows: Vec<_> = differing
                .into_iter()
                .chain(common.into_iter().filter(shown))
                .collect();
            (!rows.is_empty()).then_some(CompareConfigSection {
                name: &section.name,
                column: section.column,
                rows,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
