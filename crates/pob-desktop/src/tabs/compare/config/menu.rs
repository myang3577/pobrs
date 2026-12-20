//! The context menu of an option of the Configuration view, which copies the value of the compared
//! build to the active build.

use gpui::Context;
use pob_data_gen::game_data::{ConfigOptionKind, ConfigOptionValue};
use pob_session::views::config_tab::value_text;
use rubigo::{IconName, MenuItem};

use super::CompareConfig;
use super::frame::{Side, find_row};
use crate::tabs::config::row::OptionModel;
use crate::widgets::context_menu::view_entry;

impl CompareConfig {
    /// The menu of option `id`: "Copy to my build" while the builds differ.
    #[must_use]
    pub(crate) fn option_menu(&self, id: &str, cx: &Context<Self>) -> Vec<MenuItem> {
        let Some(row) = find_row(&self.frame, id) else {
            return Vec::new();
        };
        let value = compared_value(&row.compared);
        let id = id.to_owned();
        let view = cx.entity().downgrade();
        vec![
            view_entry(
                "Copy to my build",
                IconName::Import,
                &view,
                move |view, _, cx| {
                    view.apply(Side::Primary, &id, value.as_ref(), cx);
                },
            )
            .disabled(!row.differs),
        ]
    }
}

/// The value of the compared build: `None` for the default.
fn compared_value(option: &OptionModel) -> Option<ConfigOptionValue> {
    if !option.value.changed {
        return None;
    }
    let shown = &option.shown;
    match option.option.kind {
        ConfigOptionKind::Check => Some(ConfigOptionValue::Bool(shown == "true")),
        ConfigOptionKind::List => option
            .choices
            .iter()
            .find(|choice| value_text(&choice.value) == *shown)
            .map(|choice| choice.value.clone()),
        ConfigOptionKind::Count
        | ConfigOptionKind::Integer
        | ConfigOptionKind::CountAllowZero
        | ConfigOptionKind::Float => shown.parse().ok().map(ConfigOptionValue::Number),
    }
}
