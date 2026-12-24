//! The header of the Tree view: the name, the tree set, and the tree version of each build, the
//! copies of the compared tree, and the overlay of both builds on a row of its own
//! (`CompareTab.lua` tree header).

use gpui::{AnyElement, Context, Div, Entity, IntoElement, div, prelude::*, px};
use rubigo::{Button, Checkbox, Select, Theme};

use super::{CompareTree, SpecSelect};
use crate::tabs::compare::bars::probe;
use crate::tabs::compare::layout::build_names;
use crate::tabs::tree::toolbar::version::TreeVersionState;

/// The width of the tree version drop-down, as the bar under the tree has it.
const VERSION_WIDTH: f32 = 74.;
/// The least width of the check box beside the copies.
const OVERLAY_MIN_WIDTH: f32 = 230.;
/// The least width of a tree set drop-down.
const SPEC_MIN_WIDTH: f32 = 140.;

fn side(name: Div, controls: Div) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(px(6.))
        .child(name)
        .child(controls)
}

/// The tree set and the tree version of one build. `side` names their test selectors.
fn controls(side: &'static str, spec: &SpecSelect, version: &TreeVersionState) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.4))
        .child(
            div()
                .min_w(px(SPEC_MIN_WIDTH))
                .debug_selector(move || format!("compare-tree-{side}-spec"))
                .child(spec.select.clone()),
        )
        .children(version.select().map(|select: &Entity<Select>| {
            div()
                .w(px(VERSION_WIDTH))
                .debug_selector(move || format!("compare-tree-{side}-version"))
                .child(select.clone())
        }))
}

impl CompareTree {
    fn copy_button(
        &self,
        id: &'static str,
        label: &'static str,
        activate: bool,
        cx: &Context<Self>,
    ) -> Div {
        let model = self.model.read(cx);
        let index = model.active();
        let has_spec = model.compared().is_some_and(|build| {
            build
                .sets
                .tree_specs
                .iter()
                .any(|spec| spec.id == build.sets.active_spec)
        });
        let session = self.session.clone();
        div().debug_selector(move || id.to_owned()).child(
            Button::new(id, label)
                .compact()
                .disabled(!has_spec || index.is_none())
                .on_click(move |_, _, cx| {
                    if let Some(index) = index {
                        session.update(cx, |session, cx| {
                            session.run_edit(
                                move |session| session.copy_compared_spec(index, activate),
                                cx,
                            );
                        });
                    }
                }),
        )
    }

    pub(super) fn render_header(&self, cx: &Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let [primary_name, compared_name] = build_names(self.model.read(cx), cx);
        let primary = side(
            primary_name,
            controls("primary", &self.primary_spec, &self.primary_version),
        );
        let compared = side(
            compared_name,
            controls("compared", &self.compared_spec, &self.compared_version),
        );
        div()
            .id("compare-tree-header")
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(12.))
            .rounded(theme.border.panel_radius)
            .border(theme.border.width)
            .border_color(theme.colors.hairline)
            .bg(theme.colors.surface)
            .child(
                div()
                    .flex()
                    .gap_x(px(16.))
                    .gap_y(px(8.))
                    .child(primary)
                    .child(compared),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        probe(
                            "compare-tree-overlay",
                            Checkbox::new(
                                "compare-tree-overlay",
                                "Show both builds on one tree",
                                self.overlay,
                            )
                            .on_change(cx.listener(
                                |view, checked: &bool, _, cx| {
                                    view.set_overlay(*checked, cx);
                                },
                            )),
                        )
                        .flex_1()
                        .min_w(px(OVERLAY_MIN_WIDTH)),
                    )
                    .child(self.copy_button(
                        "compare-copy-tree",
                        "Copy tree to my build",
                        false,
                        cx,
                    ))
                    .child(self.copy_button("compare-copy-and-use", "Copy and use", true, cx)),
            )
            .into_any_element()
    }
}
