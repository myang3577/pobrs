use gpui::{
    Anchor, AnyElement, App, BoxShadow, Context, CursorStyle, Div, Hsla, IntoElement, KeyDownEvent,
    MouseButton, ObjectFit, PathBuilder, Pixels, Render, Resource, Role, SharedString, Stateful,
    StyledImage, Window, anchored, canvas, deferred, div, img, point, prelude::*, px, relative,
};

use super::entries::{SelectEntry, SelectPlacement};
use super::keys;
use super::{ClosedTooltip, Select, SelectEvent};
use crate::controls::{handle_tab_focus, track_bounds};
use crate::{Theme, layers};

/// Width of the drop-down arrow.
pub(super) const CHEVRON_WIDTH: Pixels = px(10.);
/// Size of the icon of an option.
pub(super) const OPTION_ICON_PX: f32 = 18.;

impl Select {
    pub(super) fn selected_icon(&self) -> Option<&SharedString> {
        self.selected
            .and_then(|ix| self.entries.get(ix))
            .and_then(SelectEntry::option_icon)
    }

    pub(super) fn render_option_icon(
        &self,
        path: &SharedString,
        size_px: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        if let Some(cache) = &self.image_cache {
            let image = cache
                .load(&Resource::Embedded(path.clone()), window, cx)?
                .ok()?;
            return Some(
                img(image)
                    .size(px(size_px))
                    .flex_none()
                    .object_fit(ObjectFit::Contain)
                    .into_any_element(),
            );
        }
        Some(
            img(path.clone())
                .size(px(size_px))
                .flex_none()
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
        )
    }

    /// A typed letter on the closed trigger chooses the next option that starts with the typed
    /// text, as a native select does.
    fn on_trigger_key_down(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.open || self.disabled {
            return;
        }
        let matched = self.typed_match(event, false, self.selected);
        let Some(ix) = matched else {
            return;
        };
        cx.stop_propagation();
        if self.selected != Some(ix) {
            self.selected = Some(ix);
            cx.emit(SelectEvent::Change(ix));
            cx.notify();
        }
    }

    fn line_shadow(&self, theme: &Theme, focused: bool) -> Vec<BoxShadow> {
        let line = theme.controls.select.border;
        let (color, width) = if self.disabled && self.dim_when_disabled {
            (line.disabled, theme.border.width)
        } else if self.disabled {
            (line.normal, theme.border.width)
        } else if focused || self.open {
            (line.active, theme.border.selection_width)
        } else {
            (line.normal, theme.border.width)
        };
        vec![BoxShadow::new(px(0.), -width, color).inset()]
    }

    fn trigger_opacity(&self, theme: &Theme) -> f32 {
        if self.disabled && self.dim_when_disabled {
            theme.controls.disabled_opacity
        } else {
            1.0
        }
    }

    fn set_closed_hover(&mut self, hovered: bool, cx: &mut Context<Self>) {
        if self.closed_tooltip == ClosedTooltip::Off {
            return;
        }
        let next = if hovered {
            ClosedTooltip::Hovered
        } else {
            ClosedTooltip::Idle
        };
        if self.closed_tooltip != next {
            self.closed_tooltip = next;
            if !self.open {
                cx.notify();
            }
        }
    }

    fn toggle_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            self.close(window, cx);
        } else {
            self.open(window, cx);
        }
    }

    fn bind_trigger(
        &self,
        trigger: Stateful<Div>,
        focused: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let theme = Theme::get(cx);
        if self.disabled {
            let cursor = if self.dim_when_disabled {
                CursorStyle::OperationNotAllowed
            } else {
                CursorStyle::Arrow
            };
            return trigger.opacity(self.trigger_opacity(theme)).cursor(cursor);
        }
        let hover_line = vec![
            BoxShadow::new(
                px(0.),
                -theme.border.width,
                theme.controls.select.border.hover,
            )
            .inset(),
        ];
        handle_tab_focus(
            trigger
                // The open popover is a child of the trigger, so its keys (such as Space in the
                // filter field) must not reach the trigger bindings.
                .when(!self.open, |el| el.key_context(keys::TRIGGER_CONTEXT))
                .track_focus(&self.trigger_focus)
                .cursor_pointer()
                .when(!focused && !self.open, |el| {
                    el.hover(|style| style.shadow(hover_line))
                })
                .on_hover(cx.listener(|this, hovered, _, cx| {
                    this.set_closed_hover(*hovered, cx);
                }))
                .on_action(cx.listener(|this, _: &keys::Open, window, cx| {
                    this.open(window, cx);
                }))
                .on_key_down(cx.listener(Self::on_trigger_key_down))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.toggle_open(window, cx);
                    }),
                ),
        )
    }

    fn closed_tooltip_overlay(&self, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        if self.open || self.disabled || self.closed_tooltip != ClosedTooltip::Hovered {
            return None;
        }
        let tip = self
            .selected
            .and_then(|ix| self.tooltip_for_entry(ix, window, cx))?;
        let (target_corner, anchor) = match self.placement {
            SelectPlacement::Below => (Anchor::BottomLeft, Anchor::TopLeft),
            SelectPlacement::Above => (Anchor::TopLeft, Anchor::BottomLeft),
        };
        Some(
            deferred(
                anchored()
                    .attach(self.trigger_bounds.get(), target_corner)
                    .anchor(anchor)
                    .snap_to_window_with_margin(px(4.))
                    .child(tip),
            )
            .with_priority(layers::TOOLTIP)
            .into_any_element(),
        )
    }
}

impl Render for Select {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.disabled && self.trigger_focus.is_focused(window) {
            window.blur(cx);
        }
        let closed_tip = self.closed_tooltip_overlay(window, cx);
        let min_width = self.fit_min_width(window, cx);
        let icon = self
            .selected_icon()
            .cloned()
            .and_then(|path| self.render_option_icon(&path, OPTION_ICON_PX, window, cx));
        let theme = Theme::get(cx);
        let focused = self.trigger_focus.is_focused(window);
        let (display, muted) = match self.selected_label() {
            Some(label) => (SharedString::from(label.to_owned()), false),
            None => (self.placeholder.clone(), true),
        };
        let text_color = if muted {
            theme.colors.text_muted
        } else {
            theme.controls.select.text.normal
        };

        let (pad_x, pad_y, text_size) = self.size.field_metrics(theme);

        let base = div()
            .id(self.id.clone())
            .role(Role::ComboBox)
            .when(!self.aria_label.is_empty(), |el| {
                el.aria_label(self.aria_label.clone())
            })
            .relative()
            .flex()
            .items_center()
            .justify_between()
            .gap(theme.space.sm)
            .w_full()
            .when_some(min_width, Styled::min_w)
            .px(pad_x)
            .py(pad_y)
            .bg(theme.controls.select.bg.normal)
            .font_family(theme.text.family.clone())
            .text_size(text_size)
            .line_height(relative(theme.text.line_height))
            .text_color(text_color)
            .shadow(self.line_shadow(theme, focused))
            .child(track_bounds(self.trigger_bounds.clone()))
            .children(icon)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(display),
            )
            .child(chevron_down(theme.colors.text_muted));

        let trigger = self.bind_trigger(base, focused, cx);
        if self.open {
            trigger.child(self.render_popover(window, cx))
        } else if let Some(tip) = closed_tip {
            trigger.child(tip)
        } else {
            trigger
        }
    }
}

fn chevron_down(color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let center = bounds.center();
            let half_w = px(3.5);
            let half_h = px(2.0);
            let mut path = PathBuilder::stroke(px(1.25));
            path.move_to(point(center.x - half_w, center.y - half_h));
            path.line_to(point(center.x, center.y + half_h));
            path.line_to(point(center.x + half_w, center.y - half_h));
            if let Ok(built) = path.build() {
                window.paint_path(built, color);
            }
        },
    )
    .flex_none()
    .w(CHEVRON_WIDTH)
    .h(px(10.))
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext, CursorStyle, Entity, InteractiveElement, TestAppContext, div};

    use crate::{Select, SelectEntry, Theme};

    fn select(cx: &mut TestAppContext, disabled: bool, dim: bool) -> Entity<Select> {
        cx.new(|cx| {
            Select::new("select", vec![SelectEntry::option("Value")], cx)
                .selected(Some(0))
                .disabled(disabled)
                .dim_when_disabled(dim)
        })
    }

    #[gpui::test]
    fn a_disabled_select_that_does_not_dim_looks_enabled(cx: &mut TestAppContext) {
        assert!(cx.update(crate::init).is_ok());
        let enabled = select(cx, false, true);
        let dimmed = select(cx, true, true);
        let undimmed = select(cx, true, false);
        let look = |select: &Entity<Select>, cx: &mut TestAppContext| {
            select.read_with(cx, |select, cx| {
                let theme = Theme::get(cx);
                (
                    select.trigger_opacity(theme),
                    select.line_shadow(theme, false),
                )
            })
        };
        let enabled = look(&enabled, cx);
        assert_eq!(look(&undimmed, cx), enabled);
        assert_ne!(look(&dimmed, cx), enabled);

        let cursor = |select: &Entity<Select>, cx: &mut TestAppContext| {
            select.update(cx, |select, cx| {
                select
                    .bind_trigger(div().id("trigger"), false, cx)
                    .interactivity()
                    .base_style
                    .mouse_cursor
            })
        };
        assert_eq!(cursor(&undimmed, cx), Some(CursorStyle::Arrow));
        assert_eq!(cursor(&dimmed, cx), Some(CursorStyle::OperationNotAllowed));
    }
}
