//! Drawing of the custom modifier groups: `[X] [Title] [Add Mod] [Check box]` above a resizable
//! editor, as upstream `CustomModBlockControl` draws them.

use std::cell::Cell;

use gpui::{
    Context, CursorStyle, Div, DragMoveEvent, EmptyView, IntoElement, ParentElement, Pixels,
    Render, SharedString, Styled, Window, deferred, div, prelude::*, px, relative,
};
use rubigo::{Button, Checkbox, Theme};

use super::{Block, CustomMods};
use crate::widgets::resize_grip::resize_grip_lines;

/// The drag of the corner grip of an editor.
struct EditorResize {
    key: usize,
    start: Cell<Pixels>,
    initial: Cell<Option<Pixels>>,
}

/// The name of a group: its title, or its number without one.
fn group_label(block: &Block, index: usize) -> String {
    let title = block.view.title.trim();
    if title.is_empty() {
        format!("Group {}", index + 1)
    } else {
        title.to_owned()
    }
}

impl CustomMods {
    fn render_enable(&self, block: &Block, index: usize, cx: &Context<Self>) -> impl IntoElement {
        let key = block.key;
        let enabled = block.view.enabled;
        let tab = cx.weak_entity();
        let diff = (self.hovered == Some(index))
            .then(|| {
                let heading = if enabled {
                    "Disabling this group will give you"
                } else {
                    "Enabling this group will give you"
                };
                self.preview.read(cx).diff(heading, cx)
            })
            .flatten();
        let theme = Theme::get(cx);
        div()
            .id(("custom-mod-enable", key))
            .debug_selector(move || format!("custom-mod-enable-{index}"))
            .relative()
            .flex()
            .items_center()
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                this.set_hovered(key, *hovered, cx);
            }))
            .child(
                Checkbox::new(
                    SharedString::from(format!("custom-mod-enable-{index}")),
                    SharedString::default(),
                    enabled,
                )
                .aria_label(format!("Enable {}", group_label(block, index)))
                .on_change(move |enabled, _, cx| {
                    let _ = tab.update(cx, |this, cx| this.set_enabled(key, *enabled, cx));
                }),
            )
            .when_some(diff, |el, diff| {
                el.child(
                    deferred(
                        div()
                            .debug_selector(|| "custom-mod-tooltip".to_owned())
                            .absolute()
                            .top_full()
                            .right_0()
                            .min_w(px(super::super::render::TOOLTIP_MIN_WIDTH))
                            .px(px(9.6))
                            .py(px(6.4))
                            .bg(theme.colors.surface)
                            .border_1()
                            .border_color(theme.colors.border_strong)
                            .text_size(px(super::super::render::TOOLTIP_TEXT_SIZE))
                            .child(diff),
                    )
                    .with_priority(5),
                )
            })
    }

    fn render_editor(block: &Block, index: usize, cx: &Context<Self>) -> impl IntoElement {
        let key = block.key;
        let theme = Theme::get(cx);
        div()
            .id(("custom-mod-editor", key))
            .debug_selector(move || format!("custom-mod-editor-{index}"))
            .relative()
            .h(block.height)
            .on_drag_move(
                cx.listener(move |this, event: &DragMoveEvent<EditorResize>, _, cx| {
                    let drag = event.drag(cx);
                    if drag.key != key {
                        return;
                    }
                    let initial = drag.initial.get().unwrap_or(event.bounds.size.height);
                    drag.initial.set(Some(initial));
                    let height = initial + event.event.position.y - drag.start.get();
                    this.resize(key, height, cx);
                }),
            )
            .child(block.area.clone())
            .child(
                div()
                    .id(("custom-mod-editor-resize", key))
                    .absolute()
                    .bottom_0()
                    .right_0()
                    .size(px(14.))
                    .cursor(CursorStyle::ResizeUpDown)
                    .on_drag(
                        EditorResize {
                            key,
                            start: Cell::default(),
                            initial: Cell::default(),
                        },
                        |drag, _, window, cx| {
                            drag.start.set(window.mouse_position().y);
                            drag.initial.set(None);
                            cx.new(|_| EmptyView)
                        },
                    )
                    .child(resize_grip_lines(theme.colors.text_muted)),
            )
    }

    fn render_block(&self, block: &Block, index: usize, cx: &Context<Self>) -> Div {
        let key = block.key;
        div()
            .debug_selector(|| format!("custom-mod-block-{index}"))
            .flex()
            .flex_col()
            .gap(px(4.))
            .mt(px(6.4))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.6))
                    .child(
                        div()
                            .debug_selector(move || format!("custom-mod-delete-{index}"))
                            .child(
                                Button::new(("custom-mod-delete", key), "X")
                                    .danger()
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.remove_group(key, window, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .debug_selector(move || format!("custom-mod-title-{index}"))
                            .flex_1()
                            .min_w_0()
                            .child(block.title.clone()),
                    )
                    .child(
                        div()
                            .debug_selector(move || format!("custom-mod-add-{index}"))
                            .child(Button::new(("custom-mod-add", key), "Add Mod").on_click(
                                cx.listener(move |this, _, window, cx| {
                                    this.open_browser(key, window, cx);
                                }),
                            )),
                    )
                    .child(self.render_enable(block, index, cx)),
            )
            .child(Self::render_editor(block, index, cx))
    }
}

impl Render for CustomMods {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        div()
            .flex()
            .flex_col()
            .line_height(relative(theme.text.line_height))
            .child(
                // The margin below collapses into the margin above the first group.
                div()
                    .debug_selector(|| "custom-mod-add-group".to_owned())
                    .self_start()
                    .mt(px(6.4))
                    .child(
                        Button::new("custom-mod-add-group", "Add Mod Group").on_click(
                            cx.listener(|this, _, window, cx| this.add_group(window, cx)),
                        ),
                    ),
            )
            .children(
                self.blocks
                    .iter()
                    .enumerate()
                    .map(|(index, block)| self.render_block(block, index, cx)),
            )
    }
}
