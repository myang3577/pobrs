//! Root GPUI `Render` implementation of [`TreeTab`]: the stage, drawer, and toolbar, and the
//! dialogs that the shell mounts over the whole window.

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, Render, Role, Stateful, Styled, Window,
    canvas, div, prelude::*,
};
use pob_build::PowerMetric;
use pob_core::Game;
use pob_tree_model::search::MatchStep;
use rubigo::Theme;

use super::alloc_mode_band::render_alloc_mode_band;
use super::mastery::effects_of_other_masteries;
use crate::tabs::tree::choices::{ChoiceModalAccess, ModalContext};
use crate::tabs::tree::interaction::keys::{TREE_CONTEXT, TREE_KEY_HELP};
use crate::tabs::tree::overlay::tooltip::NodeTooltip;
use crate::tabs::tree::toolbar::{ToolbarControls, render_search_footer, render_toolbar};
use crate::tabs::tree::{EMPTY_TEXT, TreeTab, canvas as tree_canvas};
use crate::widgets::context_menu::object_menu;

impl TreeTab {
    /// The open Tree dialogs. The shell mounts them over the whole window, so their backdrop
    /// blocks the header and the sidebar too.
    pub(crate) fn render_dialogs(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        let build = self.shown_build(cx);
        let game = self.session.read(cx).active_game();

        if let Some(target) = self.mastery.target()
            && let Some(tree) = &self.tree
            && let Some((node, _)) = tree.build.effective_node(&tree.data, target.node_id)
        {
            let active_effect = build.and_then(|b| b.mastery_effects.get(&node.id).copied());
            let taken =
                build.map_or_default(|b| effects_of_other_masteries(node.id, &b.mastery_effects));
            if let Some(modal) = self.mastery.render(
                &node,
                active_effect,
                &taken,
                self.role.shows_active(),
                ModalContext {
                    session: &self.session,
                    access: |t: &mut Self| &mut t.mastery,
                    cx,
                },
            ) {
                out.push(modal);
            }
        }

        let choice_access = ChoiceModalAccess {
            attribute: |t: &mut Self| &mut t.choices.attribute,
            variant: |t: &mut Self| &mut t.choices.variant,
            tattoo: |t: &mut Self| &mut t.choices.tattoo,
            note: |t: &mut Self| &mut t.choices.note,
        };
        if let Some(modal) = self
            .choices
            .render(build, &self.session, &choice_access, cx)
        {
            out.push(modal);
        }
        if let Some(modal) =
            self.reset
                .render_modal(game, self.session.clone(), |t: &mut Self| &mut t.reset, cx)
        {
            out.push(modal);
        }
        if let Some(modal) =
            self.version
                .render_modals(&self.session, |t: &mut Self| &mut t.version, cx)
        {
            out.push(modal);
        }
        if let Some(modal) = self.timeless.render(|t: &mut Self| &mut t.timeless, cx) {
            out.push(modal);
        }
        if let Some((modal, _)) = &self.spec_manager {
            out.push(modal.clone().into_any_element());
        }
        out
    }

    fn render_toolbar_bar(
        &self,
        game: Game,
        has_build: bool,
        has_tree: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        render_toolbar(
            &ToolbarControls {
                game,
                has_build,
                has_tree,
                specs: &self.specs,
                compare: &self.compare,
                version: &self.version,
                search_input: &self.search_input,
                alloc_mode: &self.alloc_mode_select,
                power: &self.power,
            },
            |t: &mut Self| &mut t.reset,
            |t: &mut Self, checked, cx| {
                t.compare.set_comparing(checked);
                t.on_compare_changed(cx);
            },
            |t: &mut Self, cx| t.step_search(MatchStep::Previous, cx),
            |t: &mut Self, window, cx| {
                let tree = cx.entity();
                t.timeless.open(t.session.clone(), tree, window, cx);
                cx.notify();
            },
            |t: &mut Self, checked, cx| t.set_power_shown(checked, cx),
            Self::toggle_power_report,
            cx,
        )
    }

    fn toggle_power_report(&mut self, cx: &mut Context<Self>) {
        self.power.toggle_report();
        self.power_report.sync(
            self.session.read(cx).build_generation(),
            self.power.metric(),
            self.power.report_open(),
            |id| {
                self.session
                    .read(cx)
                    .build()
                    .is_some_and(|b| b.allocated_nodes.contains(&id))
            },
        );
        self.refresh_overlay_marks();
        cx.notify();
    }

    fn render_report_drawer(&self, game: Game, cx: &Context<Self>) -> Option<AnyElement> {
        if !self.power.report_open() {
            return None;
        }
        let tree = self.tree.as_ref()?;
        Some(self.power_report.render(
            game,
            self.power.metric(),
            self.power.loading(),
            self.power.error(),
            self.power.result(),
            &tree.data.nodes,
            &tree.build.cluster_nodes,
            |t: &mut Self| &mut t.power_report,
            Self::focus_power_report_node,
            Self::hover_power_report_node,
            cx,
        ))
    }

    fn sync_power_report_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result = self
            .tree
            .as_ref()
            .filter(|_| self.power.report_open())
            .and_then(|tree| Some((self.power.result()?, &tree.data.nodes)))
            .filter(|(result, _)| !matches!(result.request.metric, PowerMetric::OffenseDefense));
        self.power_report.sync_row_focus(
            result,
            |t: &mut Self| &mut t.power_report,
            Self::hover_power_report_node,
            window,
            cx,
        );
    }

    fn focus_power_report_node(&mut self, node_id: u32, allocated: bool, cx: &mut Context<Self>) {
        self.power_report.set_focused(node_id, allocated);
        self.center_on_node(node_id, cx);
    }

    fn hover_power_report_node(&mut self, hovered: Option<u32>, cx: &mut Context<Self>) {
        if self.power_report.hovered_node() != hovered {
            self.power_report.set_hovered(hovered);
            self.refresh_hover(cx);
        }
    }

    fn render_stage(
        &self,
        has_tree: bool,
        tooltip: Option<AnyElement>,
        cx: &Context<Self>,
    ) -> AnyElement {
        if !has_tree {
            let theme = Theme::get(cx);
            let text = if self.loading.is_some() {
                ""
            } else {
                EMPTY_TEXT
            };
            return div()
                .id("tree-empty")
                .flex()
                .flex_1()
                .min_h_0()
                .items_center()
                .justify_center()
                .p(theme.space.md)
                .text_color(theme.colors.text_muted)
                .child(text)
                .into_any_element();
        }
        let this = cx.entity();
        let paint_this = this.clone();
        let menu_this = this.clone();
        let editable = self
            .role
            .shows_active()
            .then(|| self.session.read(cx).build());
        let socket_popover = editable.flatten().and_then(|build| {
            self.socket_popover.render(
                build,
                ModalContext {
                    session: &self.session,
                    access: |t: &mut Self| &mut t.socket_popover,
                    cx,
                },
            )
        });
        let alloc_band = render_alloc_mode_band(self.alloc_mode, cx);
        div()
            .id("tree-stage")
            .key_context(TREE_CONTEXT)
            .track_focus(&self.focus_handle)
            .role(Role::Canvas)
            .aria_label("Passive tree")
            .aria_description(TREE_KEY_HELP)
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .on_action(cx.listener(Self::zoom_in))
            .on_action(cx.listener(Self::zoom_in_fast))
            .on_action(cx.listener(Self::zoom_out))
            .on_action(cx.listener(Self::zoom_out_fast))
            .on_action(cx.listener(Self::reset_view))
            .on_action(cx.listener(Self::pan_left))
            .on_action(cx.listener(Self::pan_right))
            .on_action(cx.listener(Self::clear_pointer))
            .child(
                object_menu(
                    "tree-node-menu",
                    canvas(
                        move |bounds, window, cx| {
                            this.update(cx, |tab, cx| tab.prepare_frame(bounds, window, cx))
                        },
                        move |bounds, frame, window, cx| {
                            tree_canvas::paint(&paint_this, bounds, frame, window, cx);
                        },
                    )
                    .size_full(),
                    move |window, cx| {
                        let position = window.mouse_position();
                        menu_this.update(cx, |tab, cx| tab.node_menu_at(position, cx))
                    },
                )
                .size_full(),
            )
            .children(tooltip)
            .children(socket_popover)
            .children(alloc_band)
            .into_any_element()
    }
}

impl Render for TreeTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_power_report_focus(window, cx);
        let has_tree = self.tree.is_some();
        let tooltip = if has_tree {
            self.render_tooltip(window, cx)
        } else {
            self.tooltip_lock.clear();
            None
        };
        if !self.role.is_tab() {
            let stage = self.render_stage(has_tree, tooltip, cx);
            let footer = has_tree.then(|| {
                render_search_footer(
                    &self.search_input,
                    |t: &mut Self, cx| t.step_search(MatchStep::Previous, cx),
                    cx,
                )
            });
            return tab_frame().child(stage).children(footer).into_any_element();
        }
        let game = self.session.read(cx).active_game();
        let has_build = self.session.read(cx).build().is_some();
        let toolbar_el = self.render_toolbar_bar(game, has_build, has_tree, cx);
        let convert_bar = has_tree
            .then(|| {
                self.version.render_convert_bar(
                    self.session.clone(),
                    |t: &mut Self| &mut t.version,
                    cx,
                )
            })
            .flatten();
        let report_drawer = self.render_report_drawer(game, cx);
        let stage = self.render_stage(has_tree, tooltip, cx);

        tab_frame()
            .child(stage)
            .children(convert_bar)
            .child(toolbar_el)
            .children(report_drawer)
            .into_any_element()
    }
}

/// The frame of the stage and the bars under it.
fn tab_frame() -> Stateful<Div> {
    div()
        .id("tree-tab")
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .size_full()
        .min_h_0()
        .overflow_hidden()
}
