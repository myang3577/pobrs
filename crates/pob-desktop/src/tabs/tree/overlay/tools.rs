//! The toolbar at the top of the tree page: the points, the search, the node power, and a menu
//! with the other tools.

use gpui::{Context, Div, IntoElement, ParentElement, Styled, Window, div, prelude::*, px};
use pob_build::SetKind;
use pob_core::Game;
use pob_session::BuildView;
use rubigo::{Button, IconName, Menu, Theme};

use crate::tabs::tree::TreeTab;
use crate::tabs::tree::interaction::keys::{
    CompareTrees, FindTimelessJewel, ManageTrees, ResetTree, ResetView, ToggleNodePower,
};
use crate::tabs::tree::toolbar::panel::{Matches, search_field, search_steps};
use crate::tabs::tree::toolbar::points::render_points;
use crate::tabs::tree::toolbar::spec_select::MANAGE_TREES_LABEL;
use crate::widgets::context_menu::{join_groups, view_entry};

/// The least and the greatest width of the search field.
const SEARCH_WIDTH: (f32, f32) = (110., 230.);

impl TreeTab {
    /// The toolbar, while the page shows the tree of a build.
    pub(super) fn render_toolbar(&self, cx: &Context<Self>) -> Option<Div> {
        self.tree.as_ref()?;
        let build = self.session.read(cx).build()?;
        let theme = Theme::get(cx);
        let counts = build.allocation_counts.as_ref();
        let shows_sets = build.game == Game::Poe2;
        Some(
            div()
                .debug_selector(|| "tree-toolbar".to_owned())
                .flex()
                .flex_none()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .px(px(12.))
                .py(px(8.))
                .bg(theme.colors.surface)
                .border_b_1()
                .border_color(theme.colors.hairline)
                .text_size(theme.text.compact)
                .text_color(theme.colors.text)
                .children(self.specs.select().map(|select| {
                    div()
                        .debug_selector(|| "tree-spec-select".to_owned())
                        .flex_none()
                        .child(select)
                }))
                .children(counts.map(|counts| render_points(counts, build.game, cx)))
                .children(
                    counts
                        .filter(|_| shows_sets)
                        .map(|counts| self.render_alloc_mode(counts, cx)),
                )
                .children(Self::render_update_button(build, cx))
                .children(self.compare.render(Self::end_compare, cx))
                .child(self.render_end(build, cx)),
        )
    }

    /// The search, the node power, and the menu, which stay in one line.
    fn render_end(&self, build: &BuildView, cx: &Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_1()
            .items_center()
            .gap(px(8.))
            .child(self.render_search(cx))
            .child(
                Button::new("tree-node-power", "Node power")
                    .icon(IconName::Zap)
                    .flex_none()
                    .pressed(self.power.shown())
                    .tooltip("Show what each passive adds to your build")
                    .on_click(cx.listener(|tab, _, window, cx| {
                        tab.toggle_node_power(&ToggleNodePower, window, cx);
                    })),
            )
            .child(
                div()
                    .debug_selector(|| "tree-more".to_owned())
                    .flex_none()
                    .child(self.render_more_menu(build, cx)),
            )
    }

    /// The search at the right end of the toolbar, with the matches of its query.
    fn render_search(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let on_step = |tab: &mut Self, step, cx: &mut Context<Self>| tab.step_search(step, cx);
        let matches = Matches {
            ids: self.search.matches(),
            current: self.search.current(),
        };
        let (least, greatest) = SEARCH_WIDTH;
        div()
            .flex()
            .flex_1()
            .items_center()
            .justify_end()
            .gap(px(8.))
            .children(search_steps(&self.search_input, &matches, on_step, cx))
            .child(
                search_field(&self.search_input, on_step, cx)
                    .flex_1()
                    .min_w(px(least))
                    .max_w(px(greatest)),
            )
    }

    /// The menu of the tools that have no button.
    fn render_more_menu(&self, build: &BuildView, cx: &Context<Self>) -> impl IntoElement + use<> {
        let tab = cx.entity().downgrade();
        let game = build.game;
        let has_another = self.compare.has_another();
        let is_comparing = self.compare.is_comparing();
        Menu::new("tree-more", "More tools for the tree", move |_, _| {
            let new = view_entry("New tree", IconName::Plus, &tab, |tab: &mut Self, _, cx| {
                tab.add_tree(cx);
            });
            let manage = view_entry(
                MANAGE_TREES_LABEL,
                IconName::ListTree,
                &tab,
                |tab: &mut Self, _, cx| tab.open_spec_manager(cx),
            );
            let compare = view_entry(
                "Compare with another tree",
                IconName::GitCompare,
                &tab,
                |tab: &mut Self, window, cx| tab.compare_trees(&CompareTrees, window, cx),
            )
            .checked(is_comparing);
            let timeless = (game == Game::Poe1).then(|| {
                view_entry(
                    "Find a timeless jewel",
                    IconName::Gem,
                    &tab,
                    |tab: &mut Self, window, cx| {
                        tab.find_timeless_jewel(&FindTimelessJewel, window, cx);
                    },
                )
            });
            let show_all = view_entry(
                "Show the whole tree",
                IconName::Maximize2,
                &tab,
                |tab: &mut Self, window, cx| tab.reset_view(&ResetView, window, cx),
            )
            .shortcut("0");
            let reset = view_entry(
                match game {
                    Game::Poe1 => "Reset the tree or the tattoos…",
                    Game::Poe2 => "Reset this tree…",
                },
                IconName::RotateCcw,
                &tab,
                |tab: &mut Self, window, cx| tab.reset_tree(&ResetTree, window, cx),
            )
            .danger();
            join_groups([
                vec![new, manage],
                has_another
                    .then_some(compare)
                    .into_iter()
                    .chain(timeless)
                    .chain([show_all])
                    .collect(),
                vec![reset],
            ])
        })
        .icon_only(IconName::Ellipsis)
    }

    /// Adds an empty tree to the build and shows it.
    fn add_tree(&self, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.run_edit(
                |session| session.create_set(SetKind::TreeSpec, None, true),
                cx,
            );
        });
    }

    fn end_compare(&mut self, cx: &mut Context<Self>) {
        self.compare.set_comparing(false);
        self.on_compare_changed(cx);
    }

    /// Shows or hides the differences from another tree of the build.
    pub(crate) fn compare_trees(
        &mut self,
        _: &CompareTrees,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.compare.is_comparing() {
            self.end_compare(cx);
            return;
        }
        let active = self.session.read(cx).build().map(|b| b.sets.active_spec);
        if let Some(active) = active.filter(|_| self.compare.has_another()) {
            self.compare.compare_with_another(active);
            self.on_compare_changed(cx);
        }
    }

    pub(crate) fn manage_trees(&mut self, _: &ManageTrees, _: &mut Window, cx: &mut Context<Self>) {
        self.open_spec_manager(cx);
    }

    pub(crate) fn reset_tree(&mut self, _: &ResetTree, _: &mut Window, cx: &mut Context<Self>) {
        self.reset.open();
        cx.notify();
    }

    pub(crate) fn find_timeless_jewel(
        &mut self,
        _: &FindTimelessJewel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tree = cx.entity();
        self.timeless.open(self.session.clone(), tree, window, cx);
        cx.notify();
    }

    pub(crate) fn toggle_node_power(
        &mut self,
        _: &ToggleNodePower,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = !self.power.shown();
        self.set_power_shown(shown, cx);
        // The focus can be in the closed panel.
        if !shown {
            window.focus(&self.focus_handle, cx);
        }
    }
}
