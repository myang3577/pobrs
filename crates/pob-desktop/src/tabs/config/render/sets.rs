//! The config sets: the list of them, and the menu that adds and manages them.

use gpui::{Context, Div, ParentElement, Styled, WeakEntity, div, prelude::*, px};
use pob_build::SetKind;
use rubigo::{IconName, Menu, MenuItem};

use super::super::ConfigTab;
use crate::widgets::context_menu::view_entry;
use crate::widgets::sets::BuildSetSelector;

/// Least width of the list of the config sets.
const SELECT_WIDTH: f32 = 160.;

impl ConfigTab {
    /// The list of the config sets. A build with one set has nothing to choose.
    pub(super) fn render_set_select(&self, cx: &Context<Self>) -> Option<Div> {
        let build = self.session.read(cx).build()?;
        (build.sets.config_sets.len() > 1).then(|| {
            div()
                .debug_selector(|| "config-set-select".to_owned())
                .min_w(px(SELECT_WIDTH))
                .child(self.selector.read(cx).select().clone())
        })
    }

    /// The entries of the menu of the page.
    pub(in crate::tabs::config) fn more_entries(tab: &WeakEntity<Self>) -> Vec<MenuItem> {
        vec![
            view_entry(
                "New config set",
                IconName::Plus,
                tab,
                |tab: &mut Self, _, cx| tab.add_set(cx),
            ),
            view_entry(
                "Manage config sets…",
                IconName::ListTree,
                tab,
                |tab: &mut Self, _, cx| {
                    tab.selector.update(cx, BuildSetSelector::open_manager);
                },
            ),
        ]
    }

    pub(super) fn render_more_menu(cx: &Context<Self>) -> Div {
        let tab = cx.weak_entity();
        let menu = Menu::new("config-more", "More config actions", move |_, _| {
            Self::more_entries(&tab)
        })
        .icon_only(IconName::Ellipsis);
        div()
            .debug_selector(|| "config-more".to_owned())
            .flex_none()
            .child(menu)
    }

    /// Adds an empty config set to the build and selects it.
    fn add_set(&self, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.run_edit(
                |session| session.create_set(SetKind::ConfigSet, None, true),
                cx,
            );
        });
    }
}
