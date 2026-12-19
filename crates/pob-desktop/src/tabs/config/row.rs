//! The sections and rows that a frame draws, copied out of the build.

use pob_build::{ConfigChoiceView, ConfigOptionView, ConfigSectionView};
use pob_data_gen::game_data::{ConfigOptionKind, ConfigOptionValue};
use pob_workbench::BuildView;
use pob_workbench::views::config_tab::tooltip::{TooltipLine, locked, preview_value, shown};
use pob_workbench::views::config_tab::visible::{
    CUSTOM_MODIFIERS, CatalogRow, VisibleOption, visible_sections,
};
use pob_workbench::views::config_tab::{
    OptionRow, OptionValue, list_choices, selected_boss_preset, value_text,
};

/// An option row with everything that its control and tooltip need.
pub(crate) struct OptionModel {
    pub(crate) option: ConfigOptionView,
    pub(crate) value: OptionValue,
    /// The value that the control shows: the damage type of a boss skill preset replaces the
    /// saved one.
    pub(crate) shown: String,
    /// Whether a boss skill preset locks the list.
    pub(crate) locked: bool,
    /// Whether the build has a changed value but does not use the option.
    pub(crate) invalid: bool,
    /// Whether a source of the build already grants the condition of the option.
    pub(crate) active_source: bool,
    /// The entries of a list.
    pub(crate) choices: Vec<ConfigChoiceView>,
}

impl OptionModel {
    fn new(row: &VisibleOption<'_>, preset: Option<&ConfigChoiceView>, build: &BuildView) -> Self {
        let option = row.row.option;
        let shown = shown(row, preset).to_owned();
        let choices = if option.kind == ConfigOptionKind::List {
            list_choices(option, &shown)
        } else {
            Vec::new()
        };
        Self {
            option: option.clone(),
            value: row.row.value.clone(),
            locked: locked(option, preset),
            invalid: row.invalid,
            active_source: build.config_condition_sources.contains_key(&option.id),
            choices,
            shown,
        }
    }

    /// The model of `row` of `build` without a boss skill preset, as the Compare tab shows it.
    pub(crate) fn plain(row: OptionRow<'_>, build: &BuildView) -> Self {
        Self::new(
            &VisibleOption {
                row,
                invalid: false,
            },
            None,
            build,
        )
    }

    /// The row in the form that the edits take.
    pub(crate) fn row(&self) -> OptionRow<'_> {
        OptionRow {
            option: &self.option,
            value: self.value.clone(),
        }
    }

    /// The index of the shown entry of a list.
    pub(crate) fn selected_choice(&self) -> Option<usize> {
        self.choices
            .iter()
            .position(|choice| value_text(&choice.value) == self.shown)
    }

    /// The help of the list entry under the pointer, or else of the shown entry.
    pub(super) fn help_choice(&self, pointed: Option<usize>) -> Option<&ConfigChoiceView> {
        pointed
            .and_then(|index| self.choices.get(index))
            .or_else(|| {
                self.option
                    .choices
                    .iter()
                    .find(|choice| value_text(&choice.value) == self.shown)
            })
    }

    /// The value that a click sets: the other state of a check box, or the pointed list entry.
    pub(super) fn preview_value(&self, pointed: Option<usize>) -> Option<ConfigOptionValue> {
        let visible = VisibleOption {
            row: self.row(),
            invalid: self.invalid,
        };
        let pointed = pointed.and_then(|index| self.choices.get(index));
        preview_value(&visible, &self.shown, pointed)
    }

    /// The heading of the stat change in the tooltip.
    pub(super) fn diff_heading(&self) -> &'static str {
        if self.option.kind == ConfigOptionKind::Check {
            "Toggling this option will give you"
        } else {
            "Selecting this option will give you"
        }
    }
}

/// A row of a section.
pub(super) enum RowModel {
    /// A label above related options.
    Heading(String),
    Option(Box<OptionModel>),
}

/// A section of the catalog.
pub(super) struct SectionModel {
    pub(super) name: String,
    /// Preferred column, numbered from one.
    pub(super) column: Option<u8>,
    pub(super) rows: Vec<RowModel>,
}

impl SectionModel {
    /// Whether the section holds the custom modifiers.
    pub(super) fn is_custom(&self) -> bool {
        self.name == CUSTOM_MODIFIERS
    }
}

/// The sections that show for `query` and Show All.
pub(super) fn section_models(
    sections: &[ConfigSectionView],
    build: &BuildView,
    query: &str,
    show_all: bool,
) -> Vec<SectionModel> {
    let preset = selected_boss_preset(sections, build);
    visible_sections(sections, build, query, show_all)
        .into_iter()
        .map(|section| SectionModel {
            name: section.name.to_owned(),
            column: section.column,
            rows: section
                .rows
                .iter()
                .map(|row| match row {
                    CatalogRow::Heading(heading) => RowModel::Heading(heading.label.clone()),
                    CatalogRow::Option(option) => {
                        RowModel::Option(Box::new(OptionModel::new(option, preset, build)))
                    }
                })
                .collect(),
        })
        .collect()
}

/// The option with `id` in `sections`.
pub(super) fn find_option<'a>(sections: &'a [SectionModel], id: &str) -> Option<&'a OptionModel> {
    sections
        .iter()
        .flat_map(|section| &section.rows)
        .find_map(|row| match row {
            RowModel::Option(option) if option.option.id == id => Some(option.as_ref()),
            _ => None,
        })
}

/// The tooltip lines of `option`, with the help of the list entry under the pointer.
pub(crate) fn tooltip_lines(
    option: &OptionModel,
    pointed: Option<usize>,
    build: &BuildView,
) -> Vec<TooltipLine> {
    pob_workbench::views::config_tab::tooltip::tooltip_lines(
        &option.option,
        option.invalid,
        build,
        option.help_choice(pointed),
    )
}
