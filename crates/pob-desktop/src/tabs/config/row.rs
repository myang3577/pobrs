//! An option with everything that its control and tooltip need, copied out of the build.

use pob_build::{ConfigChoiceView, ConfigOptionView};
use pob_data_gen::game_data::{ConfigOptionKind, ConfigOptionValue};
use pob_session::BuildView;
use pob_session::views::config_tab::label::{blank_text, short_label};
use pob_session::views::config_tab::maximum::{maximum, maximum_text};
use pob_session::views::config_tab::tooltip::{TooltipLine, locked, preview_value, shown};
use pob_session::views::config_tab::{OptionRow, OptionValue, list_choices, value_text};

/// An option row with everything that its control and tooltip need.
pub(crate) struct OptionModel {
    pub(crate) option: ConfigOptionView,
    /// The short name of the option.
    pub(super) name: String,
    pub(crate) value: OptionValue,
    /// The largest value in the build, when it is known.
    maximum: Option<String>,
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
    pub(super) fn new(
        row: OptionRow<'_>,
        invalid: bool,
        preset: Option<&ConfigChoiceView>,
        build: &BuildView,
    ) -> Self {
        let option = row.option;
        let shown = shown(&row, preset).to_owned();
        let choices = if option.kind == ConfigOptionKind::List {
            list_choices(option, &shown)
        } else {
            Vec::new()
        };
        Self {
            option: option.clone(),
            name: short_label(&option.label),
            value: row.value,
            maximum: maximum(option, build).map(maximum_text),
            locked: locked(option, preset),
            invalid,
            active_source: build.config_condition_sources.contains_key(&option.id),
            choices,
            shown,
        }
    }

    /// The model of `row` of `build` without a boss skill preset, as the Compare tab shows it.
    pub(crate) fn plain(row: OptionRow<'_>, build: &BuildView) -> Self {
        Self::new(row, false, None, build)
    }

    /// The row in the form that the edits take.
    pub(crate) fn row(&self) -> OptionRow<'_> {
        OptionRow {
            option: &self.option,
            value: self.value.clone(),
        }
    }

    /// Whether the option is a check box that is on.
    pub(super) fn is_on(&self) -> bool {
        self.option.kind == ConfigOptionKind::Check && self.shown == "true"
    }

    /// Whether a reset changes the option: it has a changed value that no preset locks.
    pub(super) const fn is_resettable(&self) -> bool {
        self.value.changed && !self.locked
    }

    /// The index of the shown entry of a list.
    pub(crate) fn selected_choice(&self) -> Option<usize> {
        self.choices
            .iter()
            .position(|choice| value_text(&choice.value) == self.shown)
    }

    /// The value as the control shows it: the label of a list entry, or the number.
    pub(super) fn shown_text(&self) -> &str {
        self.selected_choice()
            .and_then(|index| self.choices.get(index))
            .map_or(self.shown.as_str(), |choice| choice.label.as_str())
    }

    /// The text of an empty number field: the derived value, or the value that the label names.
    pub(super) fn placeholder(&self) -> String {
        if self.value.placeholder.is_empty() {
            blank_text(
                &self.option.name,
                &self.option.label,
                self.maximum.as_deref(),
            )
            .unwrap_or_default()
        } else {
            self.value.placeholder.clone()
        }
    }

    /// The maximum to show beside the number. An empty field can name it already.
    pub(super) fn maximum_note(&self) -> Option<&str> {
        let maximum = self.maximum.as_deref()?;
        let named = self.shown.is_empty() && self.placeholder() == format!("Max {maximum}");
        (!named).then_some(maximum)
    }

    /// The help of the list entry under the pointer, or else of the shown entry.
    fn help_choice(&self, pointed: Option<usize>) -> Option<&ConfigChoiceView> {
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
        let pointed = pointed.and_then(|index| self.choices.get(index));
        preview_value(&self.option, self.invalid, &self.shown, pointed)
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

/// The tooltip lines of `option`, with the help of the list entry under the pointer.
pub(crate) fn tooltip_lines(
    option: &OptionModel,
    pointed: Option<usize>,
    build: &BuildView,
) -> Vec<TooltipLine> {
    pob_session::views::config_tab::tooltip::tooltip_lines(
        &option.option,
        option.invalid,
        build,
        option.help_choice(pointed),
    )
}
