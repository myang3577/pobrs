//! Root GPUI `Render` implementation of [`TreeTab`]: the stage with its floating tools, the panel,
//! and the dialogs that the shell mounts over the whole window.

use gpui::{
    AnyElement, Context, IntoElement, ParentElement, Render, Role, Styled, Window, canvas, div,
    prelude::*, px,
};
use rubigo::Theme;

use super::mastery::effects_of_other_masteries;
use crate::tabs::tree::choices::{ChoiceModalAccess, ModalContext};
use crate::tabs::tree::interaction::keys::{TREE_CONTEXT, TREE_KEY_HELP};
use crate::tabs::tree::overlay::tooltip::NodeTooltip;
use crate::tabs::tree::toolbar::panel::search_field;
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

    /// The tree, or why there is none.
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
                .size_full()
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
        div()
            .id("tree-stage")
            .key_context(TREE_CONTEXT)
            .track_focus(&self.focus_handle)
            .role(Role::Canvas)
            .aria_label("Passive tree")
            .aria_description(TREE_KEY_HELP)
            .relative()
            .size_full()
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
            .into_any_element()
    }
}

impl Render for TreeTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_tree = self.tree.is_some();
        let tooltip = if has_tree {
            self.render_tooltip(window, cx)
        } else {
            self.tooltip_lock.clear();
            None
        };
        let stage = self.render_stage(has_tree, tooltip, cx);
        let page = div()
            .id("tree-tab")
            .flex()
            .flex_1()
            .size_full()
            .min_h_0()
            .overflow_hidden();
        if !self.role.is_tab() {
            return page
                .flex_col()
                .child(div().flex_1().min_h_0().child(stage))
                .when(has_tree, |page| page.child(self.render_search_footer(cx)));
        }
        let panel = self.render_side_panel(window, cx);
        page.child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(stage)
                .child(self.render_tools(cx))
                .when(has_tree, |canvas| canvas.child(self.render_status(cx))),
        )
        .children(panel)
    }
}

impl TreeTab {
    /// The search under a tree of the Compare tab, which has no panel.
    fn render_search_footer(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        div()
            .id("compare-tree-footer")
            .flex()
            .items_center()
            .px(px(8.))
            .py(px(5.))
            .bg(theme.colors.surface)
            .border_t_1()
            .border_color(theme.colors.hairline)
            .text_size(theme.text.compact)
            .child(
                search_field(
                    &self.search_input,
                    |tab: &mut Self, step, cx| tab.step_search(step, cx),
                    cx,
                )
                .flex_1(),
            )
    }
}
