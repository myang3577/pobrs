//! Root GPUI `Render` implementation and stage/drawer/modal composition for [`TreeTab`].

use gpui::{
    AnyElement, Context, IntoElement, ModifiersChangedEvent, ParentElement, Render, Styled, Window,
    canvas, div, prelude::*,
};
use pob_core::Game;
use pob_tree_model::search::MatchStep;
use rubigo::Theme;

use super::alloc_mode_band::render_alloc_mode_band;
use super::mastery::effects_of_other_masteries;
use crate::tabs::tree::choices::{ChoiceModalAccess, ModalContext};
use crate::tabs::tree::interaction::keys::{NextSpec, PrevSpec, TREE_CONTEXT, TREE_TAB_CONTEXT};
use crate::tabs::tree::toolbar::power::render_power_report_toast;
use crate::tabs::tree::toolbar::{ToolbarControls, render_diffs_hidden_chip, render_toolbar};
use crate::tabs::tree::{EMPTY_TEXT, TreeTab, frame};

impl TreeTab {
    fn render_modals(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        let build = self.store.read(cx).build();
        let game = self.store.read(cx).active_game();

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
                self.diff.show_diffs(),
                ModalContext {
                    store: &self.store,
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
        if let Some(modal) = self.choices.render(build, &self.store, &choice_access, cx) {
            out.push(modal);
        }
        if let Some(modal) =
            self.reset
                .render_modal(game, self.store.clone(), |t: &mut Self| &mut t.reset, cx)
        {
            out.push(modal);
        }
        if let Some(modal) =
            self.version
                .render_modals(&self.store, |t: &mut Self| &mut t.version, cx)
        {
            out.push(modal);
        }
        if let Some(modal) = self.timeless.render(|t: &mut Self| &mut t.timeless, cx) {
            out.push(modal);
        }
        out
    }

    fn render_toolbar_bar(
        &self,
        game: Game,
        has_build: bool,
        has_tree: bool,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let window_handle = window.window_handle();
        render_toolbar(
            &ToolbarControls {
                game,
                has_build,
                has_tree,
                specs: &self.specs,
                compare: &self.compare,
                version: &self.version,
                search_input: &self.search_input,
                power: &self.power,
            },
            |t: &mut Self| &mut t.reset,
            |t: &mut Self, checked, cx| {
                t.compare.set_comparing(checked);
                t.on_compare_changed(cx);
            },
            |t: &mut Self, cx| t.step_search(MatchStep::Previous, cx),
            move |t: &mut Self, cx| {
                let store = t.store.clone();
                let entity = cx.entity().downgrade();
                let _ = window_handle.update(cx, |_, window, cx| {
                    let _ = entity.update(cx, |tab, cx| {
                        tab.timeless.open(store, window, cx);
                        cx.notify();
                    });
                });
            },
            |t: &mut Self, checked, cx| t.set_power_shown(checked, cx),
            Self::toggle_power_report,
            cx,
        )
    }

    fn toggle_power_report(&mut self, cx: &mut Context<Self>) {
        self.power.toggle_report();
        self.power_report.sync(
            self.store.read(cx).build_generation(),
            self.power.metric(),
            self.power.report_open(),
            |id| {
                self.store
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
        let socket_popover = self.store.read(cx).build().and_then(|build| {
            self.socket_popover.render(
                build,
                ModalContext {
                    store: &self.store,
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
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .on_action(cx.listener(Self::zoom_in))
            .on_action(cx.listener(Self::zoom_out))
            .on_action(cx.listener(Self::reset_view))
            .on_action(cx.listener(Self::pan_left))
            .on_action(cx.listener(Self::pan_right))
            .on_action(cx.listener(Self::clear_pointer))
            .child(
                canvas(
                    move |bounds, window, cx| {
                        this.update(cx, |tab, cx| tab.prepare_frame(bounds, window, cx))
                    },
                    move |bounds, frame, window, cx| {
                        frame::paint(&paint_this, bounds, frame, window, cx);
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
        let has_tree = self.tree.is_some();
        let tooltip = if has_tree {
            self.render_tooltip(cx)
        } else {
            None
        };
        let game = self.store.read(cx).active_game();
        let has_build = self.store.read(cx).build().is_some();
        let toolbar_el = self.render_toolbar_bar(game, has_build, has_tree, window, cx);
        let convert_bar = has_tree
            .then(|| {
                self.version.render_convert_bar(
                    self.store.clone(),
                    |t: &mut Self| &mut t.version,
                    cx,
                )
            })
            .flatten();
        let report_drawer = self.render_report_drawer(game, cx);
        let stage = self.render_stage(has_tree, tooltip, cx);
        let toast = render_power_report_toast(game, self.power.loading(), cx);
        let diffs_chip = render_diffs_hidden_chip(
            self.diff.show_diffs(),
            self.store.clone(),
            |t: &mut Self, store, cx| {
                t.diff.toggle_show_diffs(store, cx);
                t.refresh_hover(cx);
                cx.notify();
            },
            cx,
        );
        let modals = self.render_modals(cx);

        div()
            .id("tree-tab")
            .key_context(TREE_TAB_CONTEXT)
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .on_modifiers_changed(cx.listener(|this, event: &ModifiersChangedEvent, _, cx| {
                this.update_modifiers(event.modifiers, cx);
            }))
            .on_key_down(cx.listener(Self::on_tab_key_down))
            .on_key_up(cx.listener(Self::on_tab_key_up))
            .on_action(cx.listener(Self::focus_search))
            .on_action(cx.listener(Self::toggle_power_key))
            .on_action(cx.listener(|this, _: &PrevSpec, _, cx| this.step_spec(-1, cx)))
            .on_action(cx.listener(|this, _: &NextSpec, _, cx| this.step_spec(1, cx)))
            .on_action(cx.listener(Self::copy_hovered_node))
            .on_action(cx.listener(Self::toggle_diffs_key))
            .child(stage)
            .children(convert_bar)
            .child(toolbar_el)
            .children(report_drawer)
            .children(toast)
            .children(diffs_chip)
            .children(modals)
            .into_any_element()
    }
}
