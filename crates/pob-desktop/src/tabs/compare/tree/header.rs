//! The header of the Tree view: the name, the tree set, and the tree version of each build, the
//! copies of the compared tree, and `Overlay comparison` on a row of its own
//! (`CompareTab.lua` tree header).

use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, Hsla, IntoElement, SharedString, div, prelude::*,
    px,
};
use pob_session::views::compare::primary_label;
use rubigo::{Button, Checkbox, Select, Theme};

use super::{CompareTree, SpecSelect};
use crate::tabs::compare::bars::field_checkbox;
use crate::tabs::tree::toolbar::version::TreeVersionState;
use crate::widgets::colors;

/// The width of the tree version drop-down, as the bar under the tree has it.
const VERSION_WIDTH: f32 = 74.;
/// The least width of a tree set drop-down.
const SPEC_MIN_WIDTH: f32 = 140.;

fn side(name: SharedString, color: Hsla, controls: Div) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(px(4.))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color)
                .child(name),
        )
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
        let primary_name: SharedString = self
            .session
            .read(cx)
            .build()
            .map_or_default(primary_label)
            .into();
        let compared_name: SharedString = self
            .model
            .read(cx)
            .active_label()
            .unwrap_or_default()
            .to_owned()
            .into();
        let primary = side(
            primary_name,
            colors::ok(),
            controls("primary", &self.primary_spec, &self.primary_version),
        );
        let compared = side(
            compared_name,
            theme.colors.accent,
            controls("compared", &self.compared_spec, &self.compared_version)
                .child(self.copy_button("compare-copy-tree", "Copy tree", false, cx))
                .child(self.copy_button("compare-copy-and-use", "Copy and use", true, cx)),
        );
        div()
            .id("compare-tree-header")
            .flex()
            .flex_col()
            .gap(px(5.6))
            .pb(px(6.4))
            .border_b_1()
            .border_color(theme.colors.hairline)
            .text_size(theme.text.compact)
            .child(
                div()
                    .flex()
                    .gap_x(px(16.))
                    .gap_y(px(8.))
                    .child(primary)
                    .child(compared),
            )
            .child(
                div().flex().items_center().child(
                    div()
                        .flex_none()
                        .debug_selector(|| "compare-tree-overlay".to_owned())
                        .child(field_checkbox(
                            Checkbox::new(
                                "compare-tree-overlay",
                                "Overlay comparison",
                                self.overlay,
                            )
                            .label_before()
                            .on_change(cx.listener(
                                |view, checked: &bool, _, cx| {
                                    view.set_overlay(*checked, cx);
                                },
                            )),
                            cx,
                        )),
                ),
            )
            .into_any_element()
    }
}
