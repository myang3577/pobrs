use std::ops::Range;

use gpui::{
    Anchor, AnyElement, App, Context, CursorStyle, Div, ElementId, FontWeight, IntoElement,
    MouseButton, MouseDownEvent, ParentElement, Pixels, Role, Window, anchored, deferred, div,
    prelude::*, px, uniform_list,
};

use super::Select;
use super::entries::{SelectEntry, SelectPlacement};
use super::keys::{self, Close, Confirm, First, Last, Next, PageDown, PageUp, Previous};
use super::trigger::OPTION_ICON_PX;
use crate::controls::{FocusNext, FocusPrevious, Scrollbar, Tooltip, style_overlay_surface};
use crate::{Theme, layers};

impl Select {
    pub(super) fn render_popover(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let tooltip = self.active_tooltip(window, cx);
        let body = self.render_popover_body(cx);
        let theme = Theme::get(cx);
        let bounds = self.trigger_bounds.get();
        let min_width = bounds.size.width.max(px(120.));
        let (target_corner, popup_anchor) = match self.placement {
            SelectPlacement::Below => (Anchor::BottomLeft, Anchor::TopLeft),
            SelectPlacement::Above => (Anchor::TopLeft, Anchor::BottomLeft),
        };

        let mut panel = style_overlay_surface(
            div()
                .id(ElementId::Name(format!("{}-popup", self.id).into()))
                .role(Role::ListBox)
                .when(!self.aria_label.is_empty(), |el| {
                    el.aria_label(self.aria_label.clone())
                })
                .key_context(if self.filter_input.is_some() {
                    keys::FILTER_POPUP_CONTEXT
                } else {
                    keys::POPUP_CONTEXT
                })
                .track_focus(&self.popup_focus)
                .occlude()
                .flex()
                .flex_col()
                .min_w(min_width),
            theme,
        )
        .on_action(cx.listener(|this, _: &Previous, _, cx| this.step(-1, cx)))
        .on_action(cx.listener(|this, _: &Next, _, cx| this.step(1, cx)))
        .on_action(cx.listener(|this, _: &First, _, cx| this.jump_first(cx)))
        .on_action(cx.listener(|this, _: &Last, _, cx| this.jump_last(cx)))
        .on_action(cx.listener(|this, _: &PageUp, _, cx| this.page(-1, cx)))
        .on_action(cx.listener(|this, _: &PageDown, _, cx| this.page(1, cx)))
        .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
        .on_action(cx.listener(|this, _: &Close, window, cx| this.close(window, cx)))
        // Capture runs before the filter field moves the focus itself.
        .capture_action(cx.listener(|this, _: &FocusNext, window, cx| {
            cx.stop_propagation();
            this.close(window, cx);
            window.dispatch_action(Box::new(FocusNext), cx);
        }))
        .capture_action(cx.listener(|this, _: &FocusPrevious, window, cx| {
            cx.stop_propagation();
            this.close(window, cx);
            window.dispatch_action(Box::new(FocusPrevious), cx);
        }))
        .on_key_down(cx.listener(Self::on_popup_key_down))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, window, cx| {
            if this.trigger_bounds.get().contains(&event.position) {
                return;
            }
            this.close(window, cx);
        }));

        if let Some((filter, _)) = &self.filter_input {
            panel = panel.child(
                div()
                    .p(theme.space.xs)
                    .border_b(theme.border.width)
                    .border_color(theme.colors.hairline)
                    .child(filter.clone()),
            );
        }

        let content = div()
            .flex()
            .items_start()
            .gap(theme.space.md)
            .child(panel.child(body))
            .when_some(tooltip, ParentElement::child);

        deferred(
            anchored()
                .attach(bounds, target_corner)
                .anchor(popup_anchor)
                .snap_to_window_with_margin(px(4.))
                .child(content),
        )
        .with_priority(layers::POPOVER)
    }

    fn render_popover_body(&self, cx: &mut Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let row_height = theme.space.row_height;
        let visible_count = self.visible.len();
        if visible_count == 0 {
            return div()
                .h(row_height)
                .px(theme.space.md)
                .flex()
                .items_center()
                .text_color(theme.colors.text_muted)
                .child("No matches");
        }

        let total_height = row_height * visible_count;
        let scrollable = total_height > self.max_height;
        let list_height = total_height.min(self.max_height);
        let list_id = ElementId::Name(format!("{}-options", self.id).into());
        let scrollbar_id = ElementId::Name(format!("{}-scrollbar", self.id).into());
        let list = uniform_list(
            list_id,
            visible_count,
            cx.processor(move |this, range: Range<usize>, window, cx| {
                range
                    .map(|vis_ix| this.render_option_row(vis_ix, row_height, window, cx))
                    .collect()
            }),
        )
        .track_scroll(&self.scroll_handle)
        .flex_1()
        .h(list_height)
        .min_w_0();

        div()
            .flex()
            .h(list_height)
            .w_full()
            .child(list)
            .when(scrollable, |el| {
                el.child(Scrollbar::vertical(scrollbar_id, &self.scroll_handle))
            })
    }

    fn render_option_row(
        &self,
        vis_ix: usize,
        row_height: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let entry_ix = self.visible[vis_ix];
        let option_icon = match &self.entries[entry_ix] {
            SelectEntry::Option(option) => option
                .icon
                .as_ref()
                .and_then(|icon| self.render_option_icon(icon, OPTION_ICON_PX, window, cx)),
            SelectEntry::Separator | SelectEntry::Heading(_) => None,
        };
        let theme = Theme::get(cx);
        match &self.entries[entry_ix] {
            SelectEntry::Separator => render_separator_row(entry_ix, row_height, theme),
            SelectEntry::Heading(heading) => {
                render_heading_row(entry_ix, heading, row_height, theme)
            }
            SelectEntry::Option(option) => {
                self.render_selectable_row(vis_ix, entry_ix, option, option_icon, row_height, cx)
            }
        }
    }

    fn render_selectable_row(
        &self,
        vis_ix: usize,
        entry_ix: usize,
        option: &super::entries::SelectOption,
        option_icon: Option<AnyElement>,
        row_height: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = Theme::get(cx);
        let colors = theme.controls.list_row;
        let icon_gap = theme.space.sm;
        let icon = option_icon.map(|el| div().flex_none().mr(icon_gap).child(el));
        let row = div()
            .id(("select-opt", entry_ix))
            .role(Role::ListBoxOption)
            .aria_selected(self.selected == Some(entry_ix))
            .aria_label(option.detail.as_ref().map_or_else(
                || option.label.clone(),
                |detail| format!("{} {detail}", option.label).into(),
            ))
            .h(row_height)
            .w_full()
            .flex()
            .items_center()
            .px(theme.space.md)
            .whitespace_nowrap()
            .overflow_hidden()
            .children(icon)
            .child(div().min_w_0().truncate().child(option.label.clone()))
            .when_some(option.detail.clone(), |row, detail| {
                row.child(
                    div()
                        .ml(theme.space.sm)
                        .flex_none()
                        .text_color(theme.colors.text_muted)
                        .child(detail),
                )
            });

        if option.disabled {
            return row
                .bg(colors.bg.disabled)
                .text_color(colors.text.disabled)
                .opacity(theme.controls.disabled_opacity)
                .cursor(CursorStyle::OperationNotAllowed)
                .into_any_element();
        }

        let active = self.highlighted == Some(vis_ix) || self.selected == Some(entry_ix);
        row.cursor_pointer()
            .bg(if active {
                colors.bg.selected
            } else {
                colors.bg.normal
            })
            .text_color(if active {
                colors.text.selected
            } else {
                colors.text.normal
            })
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                this.set_highlighted(Some(vis_ix), false, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.pick_entry(entry_ix, window, cx);
                }),
            )
            .into_any_element()
    }

    pub(super) fn tooltip_for_entry(
        &self,
        entry_ix: usize,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        if let Some(builder) = &self.option_tooltip
            && let Some(element) = builder(entry_ix, window, cx)
        {
            return Some(element);
        }
        if let Some(SelectEntry::Option(option)) = self.entries.get(entry_ix)
            && let Some(text) = &option.tooltip
        {
            return Some(Tooltip::new().child(text.clone()).into_any_element());
        }
        None
    }

    fn active_tooltip(&self, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let vis_ix = self.highlighted?;
        let entry_ix = *self.visible.get(vis_ix)?;
        self.tooltip_for_entry(entry_ix, window, cx)
    }
}

fn render_separator_row(entry_ix: usize, row_height: Pixels, theme: &Theme) -> AnyElement {
    div()
        .id(("select-sep", entry_ix))
        .h(row_height)
        .w_full()
        .flex()
        .items_center()
        .px(theme.space.md)
        .child(
            div()
                .h(theme.border.width)
                .w_full()
                .bg(theme.colors.hairline),
        )
        .into_any_element()
}

fn render_heading_row(
    entry_ix: usize,
    heading: &gpui::SharedString,
    row_height: Pixels,
    theme: &Theme,
) -> AnyElement {
    div()
        .id(("select-head", entry_ix))
        .h(row_height)
        .w_full()
        .flex()
        .items_center()
        .px(theme.space.md)
        .text_size(theme.text.section)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.colors.text_dim)
        .whitespace_nowrap()
        .child(heading.clone())
        .into_any_element()
}
