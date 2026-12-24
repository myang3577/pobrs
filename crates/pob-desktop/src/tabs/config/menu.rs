//! The context menu of a configuration option.

use gpui::Context;
use rubigo::{IconName, MenuItem};

use super::ConfigTab;
use crate::widgets::context_menu::view_entry;

impl ConfigTab {
    /// The menu of the option with `id`: "Reset to default", while the option or the count in its
    /// tile has a changed value that no boss skill preset locks.
    #[must_use]
    pub fn option_menu(&self, id: &str, cx: &Context<Self>) -> Vec<MenuItem> {
        let Some(ids) = self.resettable(id) else {
            return Vec::new();
        };
        let unchanged = ids.is_empty();
        let tab = cx.entity().downgrade();
        vec![
            view_entry(
                "Reset to default",
                IconName::RotateCcw,
                &tab,
                move |tab, _, cx| {
                    tab.reset(&ids, cx);
                },
            )
            .disabled(unchanged),
        ]
    }
}
