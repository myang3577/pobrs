//! Rendering of a [`TextArea`]: its box or line, viewport, scrollbars, and context menu.

use gpui::{
    Context, CursorStyle, Div, IntoElement, MouseButton, Pixels, Render, Role, Stateful, Window,
    div, prelude::*, px, relative,
};

use super::element::text_area_element;
use super::{FieldLook, FontFamilyKind, TextArea};
use crate::Theme;
use crate::controls::text::a11y::accessible_text;
use crate::controls::text::control::{shared_context_menu, stop_selecting};
use crate::controls::text::field_line::{LineState, field_line};
use crate::controls::text::primary;
use crate::controls::{ContextMenu, ScrollArea, ScrollAxes, Scrollbar};

impl TextArea {
    /// Horizontal and vertical padding around the text.
    pub(super) fn padding(&self, theme: &Theme) -> (Pixels, Pixels) {
        match self.look {
            FieldLook::Boxed => (theme.space.md, theme.space.md),
            FieldLook::Lined => (theme.space.input_x, theme.space.input_y),
        }
    }

    /// The border width of the box. A lined area draws its line as a shadow instead.
    fn box_border(&self, theme: &Theme) -> Pixels {
        match self.look {
            FieldLook::Boxed => theme.border.width,
            FieldLook::Lined => px(0.),
        }
    }

    /// Outer height of an area that shows `rows` text rows.
    pub(super) fn rows_height(&self, rows: usize, theme: &Theme) -> Pixels {
        #[expect(
            clippy::cast_precision_loss,
            reason = "A visible row count fits in f32 for the area height."
        )]
        let text_height = self.resolved_line_height(theme) * rows as f32;
        let (_, pad_y) = self.padding(theme);
        // Layout rounds the viewport to whole pixels. Round up so the rows never overflow it.
        (text_height + pad_y * 2.).ceil() + self.box_border(theme) * 2.
    }

    /// The outer element with the box or line, the font, and the hover state.
    fn frame(&self, focused: bool, theme: &Theme) -> Stateful<Div> {
        let colors = match self.look {
            FieldLook::Boxed => theme.controls.text_area,
            FieldLook::Lined => theme.controls.input,
        };
        let font_family = match self.font_kind {
            FontFamilyKind::Sans => theme.text.family.clone(),
            FontFamilyKind::Mono => theme.text.mono_family.clone(),
        };
        let border_color = match (self.invalid, focused) {
            (true, _) => theme.colors.danger,
            (false, true) => colors.border.active,
            (false, false) if self.core.access.disabled => colors.border.disabled,
            (false, false) => colors.border.normal,
        };
        let label = if self.aria_label.is_empty() {
            self.placeholder.clone()
        } else {
            self.aria_label.clone()
        };
        let hoverable = !focused && !self.invalid && !self.core.access.disabled;
        let frame = accessible_text(div().id("text-area"), &self.core.buffer)
            .role(Role::TextInput)
            .when(!label.is_empty(), |el| el.aria_label(label))
            .flex()
            .size_full()
            .min_w_0()
            .min_h_0()
            .bg(colors.bg.normal)
            .border(self.box_border(theme))
            .border_color(border_color)
            .font_family(font_family)
            .text_size(self.resolved_text_size(theme))
            .line_height(relative(self.line_height_multiplier(theme)))
            .text_color(colors.text.normal);
        match self.look {
            FieldLook::Boxed => {
                let hover_border = colors.border.hover;
                frame.when(hoverable, |el| {
                    el.hover(move |style| style.border_color(hover_border))
                })
            }
            FieldLook::Lined => {
                let hover_line = field_line(theme, LineState::Hovered);
                let state = LineState::of(self.invalid, focused, self.core.access.disabled);
                frame
                    .shadow(field_line(theme, state))
                    .when(hoverable, |el| {
                        el.hover(move |style| style.shadow(hover_line))
                    })
            }
        }
    }

    /// The scrolled viewport that holds the text element.
    fn viewport(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let axes = if self.soft_wrap {
            ScrollAxes::Vertical
        } else {
            ScrollAxes::Both
        };
        let viewport = div()
            .scroll_area("text-area-viewport", axes, &self.scroll_handle)
            .flex_1()
            .h_full()
            .min_w_0()
            .min_h_0()
            .child(text_area_element(cx.entity()));
        if self.core.access.disabled {
            return viewport;
        }
        viewport
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(stop_selecting))
            .on_mouse_up_out(MouseButton::Left, cx.listener(stop_selecting))
            .when(primary::SUPPORTED && self.core.editable(), |viewport| {
                viewport.on_mouse_down(MouseButton::Middle, cx.listener(Self::on_middle_mouse_down))
            })
    }

    /// The viewport with its scrollbars.
    fn scrolled(
        &self,
        frame: Stateful<Div>,
        viewport: Stateful<Div>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let scrollbar_id = ("text-area-scrollbar", cx.entity_id());
        let body = if self.soft_wrap {
            frame.child(viewport)
        } else {
            // The horizontal bar floats over the bottom padding so a one-row area keeps its height.
            let h_scrollbar_id = ("text-area-h-scrollbar", cx.entity_id());
            frame.child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .min_h_0()
                    .child(viewport)
                    .child(
                        Scrollbar::horizontal(h_scrollbar_id, &self.scroll_handle)
                            .overlay()
                            .auto_hide(),
                    ),
            )
        };
        body.child(Scrollbar::vertical(scrollbar_id, &self.scroll_handle))
    }
}

impl Render for TextArea {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let focused = self.core.focus_handle.is_focused(window);
        let height = self.rows.map(|rows| self.rows_height(rows, theme));
        let frame = self.frame(focused, theme);
        let frame = if self.core.access.disabled {
            frame
                .opacity(theme.controls.disabled_opacity)
                .cursor(CursorStyle::OperationNotAllowed)
        } else {
            self.attach_handlers(frame, focused, cx)
        };
        let viewport = self.viewport(cx);
        let body = self.scrolled(frame, viewport, cx);

        let entity = cx.weak_entity();
        let menu = ContextMenu::new("text-area-context-menu", body, move |window, cx| {
            shared_context_menu(&entity, window, cx)
        })
        .disabled(self.core.access.disabled);
        match height {
            Some(height) => menu.w_full().h(height),
            None => menu.size_full(),
        }
    }
}
