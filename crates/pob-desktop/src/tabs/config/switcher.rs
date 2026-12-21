//! The options of the Configuration tab for the quick switcher, and showing one option alone.

use gpui::{Context, point, px};

use super::ConfigTab;
use super::row::{find_option, section_models};
use crate::dialogs::quick_switcher::ConfigOptionEntry;

impl ConfigTab {
    /// The labelled options of the loaded catalog, in catalog order. Empty before it loads.
    pub(crate) fn option_entries(&self) -> Vec<ConfigOptionEntry> {
        let Some(sections) = self.catalog.sections() else {
            return Vec::new();
        };
        sections
            .iter()
            .flat_map(|section| {
                section
                    .options
                    .iter()
                    .filter(|option| !option.label.is_empty())
                    .map(|option| ConfigOptionEntry {
                        id: option.id.clone(),
                        label: option.label.clone(),
                        section: section.name.clone(),
                    })
            })
            .collect()
    }

    /// Shows option `id` alone: the search gets its `label`, and Show All turns on when the build
    /// does not use the option, so that the option shows.
    pub(crate) fn show_option(&mut self, id: &str, label: &str, cx: &mut Context<Self>) {
        self.search
            .update(cx, |search, cx| search.set_text(label.to_owned(), cx));
        let shown = self
            .catalog
            .sections()
            .zip(self.session.read(cx).build())
            .is_some_and(|(sections, build)| {
                find_option(&section_models(&sections, build, label, false), id).is_some()
            });
        self.show_all = !shown;
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }
}
