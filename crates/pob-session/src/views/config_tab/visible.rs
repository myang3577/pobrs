//! Filtering and ordering of the configuration options.

use std::collections::HashSet;

use pob_build::{ConfigHeadingView, ConfigSectionView};
use pob_format::search::SearchQuery;

use super::label::short_label;
use super::{OptionRow, option_rows};
use crate::BuildView;

/// One visible option and its eligibility in the active build.
pub struct VisibleOption<'a> {
    /// The upstream section of the option.
    pub section: &'a str,
    /// The label above the related options that this option is one of.
    pub heading: Option<&'a str>,
    /// The option with its saved and displayed values.
    pub row: OptionRow<'a>,
    /// The build has a changed value but cannot use this option.
    pub invalid: bool,
}

struct Filter<'a> {
    used: HashSet<&'a str>,
    query: SearchQuery,
    show_all: bool,
}

impl Filter<'_> {
    fn eligible(&self, id: &str, excluded: bool) -> bool {
        self.used.contains(id) || (self.show_all && !excluded)
    }

    fn options<'a>(
        &self,
        section: &'a ConfigSectionView,
        build: &BuildView,
    ) -> Vec<VisibleOption<'a>> {
        let mut headings = section.headings.iter().peekable();
        let mut heading: Option<&ConfigHeadingView> = None;
        let mut visible = Vec::new();
        for (index, row) in option_rows(section, build).into_iter().enumerate() {
            while let Some(next) = headings.next_if(|heading| heading.before <= index) {
                heading = Some(next);
            }
            let heading = heading
                .filter(|heading| self.eligible(&heading.id, heading.show_all_excluded))
                .map(|heading| heading.label.as_str());
            let option = row.option;
            let invalid = !self.eligible(&option.id, option.show_all_excluded);
            if invalid && (option.hide_if_invalid || !row.value.changed) {
                continue;
            }
            let name = short_label(&option.label);
            if self
                .query
                .matches_text(&[&option.label, name.as_str(), heading.unwrap_or_default()])
            {
                visible.push(VisibleOption {
                    section: &section.name,
                    heading,
                    row,
                    invalid,
                });
            }
        }
        visible
    }
}

/// The options that show, in catalog order: those that the build uses, those that Show All adds,
/// and the changed ones that the build cannot use. A search finds an option by its label, its
/// short label, and its heading.
#[must_use]
pub fn visible_options<'a>(
    sections: &'a [ConfigSectionView],
    build: &BuildView,
    query: &str,
    show_all: bool,
) -> Vec<VisibleOption<'a>> {
    let filter = Filter {
        used: build
            .visible_config_options
            .iter()
            .map(String::as_str)
            .collect(),
        query: SearchQuery::parse(query),
        show_all,
    };
    sections
        .iter()
        .flat_map(|section| filter.options(section, build))
        .collect()
}
