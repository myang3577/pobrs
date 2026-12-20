//! The context menu of a configuration option.

use gpui::Context;
use rubigo::{IconName, MenuItem};

use super::ConfigTab;
use super::row::find_option;
use crate::widgets::context_menu::view_entry;

impl ConfigTab {
    /// The menu of the option with `id`: "Reset to default", while the option has a changed value
    /// that no boss skill preset locks.
    #[must_use]
    pub fn option_menu(&self, id: &str, cx: &Context<Self>) -> Vec<MenuItem> {
        let Some(option) = find_option(&self.frame, id) else {
            return Vec::new();
        };
        let resettable = option.value.changed && !option.locked;
        let id = id.to_owned();
        let tab = cx.entity().downgrade();
        vec![
            view_entry(
                "Reset to default",
                IconName::RotateCcw,
                &tab,
                move |tab, _, cx| {
                    tab.apply(&id, None, cx);
                },
            )
            .disabled(!resettable),
        ]
    }
}
