//! The options of the Configuration tab for the quick switcher, and showing one of them.

use gpui::{App, Context, point, px};

use super::ConfigTab;
use super::row::{RowModel, find_option, section_models};
use crate::dialogs::quick_switcher::ConfigOptionEntry;

impl ConfigTab {
    /// The labelled options that the tab can show for the build: the options that it uses and
    /// those that Show All adds, in catalog order. Empty before the catalog loads.
    pub(crate) fn option_entries(&self, cx: &App) -> Vec<ConfigOptionEntry> {
        let (Some(sections), Some(build)) =
            (self.catalog.sections(), self.session.read(cx).build())
        else {
            return Vec::new();
        };
        section_models(&sections, build, "", true)
            .into_iter()
            .flat_map(|section| {
                let name = section.name;
                section.rows.into_iter().filter_map(move |row| match row {
                    RowModel::Option(option) if !option.option.label.is_empty() => {
                        Some(ConfigOptionEntry {
                            id: option.option.id,
                            label: option.option.label,
                            section: name.clone(),
                        })
                    }
                    RowModel::Option(_) | RowModel::Heading(_) => None,
                })
            })
            .collect()
    }

    /// Shows option `id`: the search gets its `label`, which also shows the options whose labels
    /// contain it, and Show All turns on when the build does not use the option.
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

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::super::ConfigTab;
    use super::super::row::find_option;
    use crate::tabs::TabId;
    use crate::tabs::test_shell::open_test_shell;

    /// Each option that the switcher lists shows in the tab after its row runs, with Show All on
    /// only for the options that the build does not use.
    #[gpui::test]
    fn each_listed_option_shows_in_the_tab(cx: &mut TestAppContext) {
        let Some(shell) = open_test_shell("config_switcher_options", (1512., 827.), cx) else {
            return;
        };
        shell
            .app
            .update(shell.cx, |app, cx| app.select_tab(TabId::Configuration, cx));
        shell.cx.run_until_parked();
        let tab = shell
            .app
            .read_with(shell.cx, |app, _| app.config_tab().clone());
        let entries = tab.read_with(shell.cx, ConfigTab::option_entries);
        assert!(!entries.is_empty(), "the catalog has options");
        let mut used_shown = false;
        for entry in entries {
            tab.update(shell.cx, |tab, cx| {
                tab.show_option(&entry.id, &entry.label, cx);
            });
            shell.cx.update(|window, _| window.refresh());
            shell.cx.run_until_parked();
            let (shown, show_all) = tab.read_with(shell.cx, |tab, _| {
                (find_option(&tab.frame, &entry.id).is_some(), tab.show_all)
            });
            assert!(shown, "{} ({}) shows", entry.label, entry.id);
            used_shown |= !show_all;
        }
        assert!(
            used_shown,
            "an option that the build uses shows without Show All"
        );
    }
}
