mod keys;
mod navigation;
mod type_ahead;

use std::ops::Range;

use gpui::{
    AnyElement, App, Context, CursorStyle, Div, ElementId, EventEmitter, FocusHandle, Focusable,
    IntoElement, MouseButton, MouseDownEvent, Pixels, Render, Role, ScrollStrategy, SharedString,
    Stateful, UniformListScrollHandle, Window, div, prelude::*, relative, uniform_list,
};

use super::scroll::Scrollbar;
use super::{focus_ring, handle_tab_focus};
use crate::Theme;

pub(super) use keys::bind_keys;
pub(in crate::controls) use navigation::next_enabled_row;
pub(in crate::controls) use type_ahead::TypeAhead;

/// State passed to the caller's row renderer for each visible row of a [`List`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListRowState {
    /// Whether this row is currently selected.
    pub selected: bool,
    /// Whether the list currently holds keyboard focus.
    pub focused: bool,
    /// Whether this row is disabled and cannot be selected.
    pub disabled: bool,
}

/// A user action on a [`List`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListEvent {
    /// The selected row changed.
    Select(Option<usize>),
    /// The user activated the row via Enter or double-click.
    Activate(usize),
}

type RowRenderer = Box<dyn Fn(usize, ListRowState, &mut Window, &mut App) -> AnyElement>;
type LabelFn = Box<dyn Fn(usize, &App) -> SharedString>;
type DisabledFn = Box<dyn Fn(usize, &App) -> bool>;

/// A virtual scrolling list with keyboard navigation, hover/selection styling, double-click and
/// Enter activation, optional type-to-find, and a themed scrollbar.
///
/// Create it with `cx.new(|cx| List::new(id, count, render_row, cx))` and render the entity inside
/// a container with a bounded height.
pub struct List {
    id: ElementId,
    focus_handle: FocusHandle,
    scroll_handle: UniformListScrollHandle,
    count: usize,
    selected: Option<usize>,
    row_height: Pixels,
    render_row: RowRenderer,
    label_for_row: Option<LabelFn>,
    is_row_disabled: Option<DisabledFn>,
    is_header: Option<DisabledFn>,
    type_ahead: TypeAhead,
    empty_text: Option<SharedString>,
    aria_label: SharedString,
    disabled: bool,
    outline_selected: bool,
}

impl EventEmitter<ListEvent> for List {}

impl List {
    /// Create a virtual list with `count` fixed-height rows rendered by `render_row`.
    pub fn new(
        id: impl Into<ElementId>,
        count: usize,
        render_row: impl Fn(usize, ListRowState, &mut Window, &mut App) -> AnyElement + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let row_height = Theme::get(cx).space.row_height;
        Self {
            id: id.into(),
            focus_handle: cx.focus_handle().tab_stop(true),
            scroll_handle: UniformListScrollHandle::new(),
            count,
            selected: None,
            row_height,
            render_row: Box::new(render_row),
            label_for_row: None,
            is_row_disabled: None,
            is_header: None,
            type_ahead: TypeAhead::default(),
            empty_text: None,
            aria_label: SharedString::default(),
            disabled: false,
            outline_selected: false,
        }
    }

    /// Set the fixed height of every row. Defaults to [`crate::theme::Space::row_height`].
    #[must_use]
    pub fn row_height(mut self, height: Pixels) -> Self {
        self.row_height = height;
        self
    }

    /// Set the initially selected row index.
    #[must_use]
    pub fn selected(mut self, index: Option<usize>) -> Self {
        self.selected = index.filter(|&ix| ix < self.count);
        self
    }

    /// Show muted placeholder text when the list has zero rows.
    #[must_use]
    pub fn empty_text(mut self, text: impl Into<SharedString>) -> Self {
        self.empty_text = Some(text.into());
        self
    }

    /// Set the accessible label announced for the list.
    #[must_use]
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = label.into();
        self
    }

    /// Enable prefix type-to-find using `label_for_row` to read each row's searchable text.
    #[must_use]
    pub fn type_to_find(
        mut self,
        label_for_row: impl Fn(usize, &App) -> SharedString + 'static,
    ) -> Self {
        self.label_for_row = Some(Box::new(label_for_row));
        self
    }

    /// Mark specific rows as disabled (non-selectable and skipped during keyboard navigation).
    #[must_use]
    pub fn row_disabled(mut self, is_disabled: impl Fn(usize, &App) -> bool + 'static) -> Self {
        self.is_row_disabled = Some(Box::new(is_disabled));
        self
    }

    /// Mark rows as group headers: they are not selectable, the keys skip them, and they have no
    /// hover or disabled style.
    #[must_use]
    pub fn header_rows(mut self, is_header: impl Fn(usize, &App) -> bool + 'static) -> Self {
        self.is_header = Some(Box::new(is_header));
        self
    }

    /// Frame the selected row with a line of the accent color, so that it stands apart from the
    /// hovered row.
    #[must_use]
    pub fn outline_selected(mut self) -> Self {
        self.outline_selected = true;
        self
    }

    /// Set whether the entire list accepts input.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self.focus_handle = self.focus_handle.tab_stop(!disabled);
        self
    }

    /// The number of rows in the list.
    #[must_use]
    pub fn count(&self) -> usize {
        self.count
    }

    /// The currently selected row index, if any.
    #[must_use]
    pub fn selected_index(&self) -> Option<usize> {
        self.selected
    }

    /// Access the underlying scroll handle.
    #[must_use]
    pub fn scroll_handle(&self) -> &UniformListScrollHandle {
        &self.scroll_handle
    }

    /// Update the row count, clamping or clearing the selection if it falls out of range.
    pub fn set_count(&mut self, count: usize, cx: &mut Context<Self>) {
        self.count = count;
        if let Some(selected) = self.selected
            && selected >= count
        {
            self.selected = count.checked_sub(1);
        }
        self.type_ahead.clear();
        cx.notify();
    }

    /// Replace the selected row and scroll it into view. Sends no event.
    pub fn set_selected(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        let next = index.filter(|&ix| ix < self.count);
        if next != self.selected {
            self.selected = next;
            if let Some(ix) = next {
                self.scroll_handle
                    .scroll_to_item(ix, ScrollStrategy::Nearest);
            }
            cx.notify();
        }
    }

    /// Set whether the list accepts input after creation.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            self.focus_handle = self.focus_handle.clone().tab_stop(!disabled);
            cx.notify();
        }
    }

    /// Show `count` new rows with the first selectable row selected and the top in view. Sends no
    /// event.
    pub fn reset(&mut self, count: usize, cx: &mut Context<Self>) {
        self.set_count(count, cx);
        let first = (0..count).find(|&ix| !self.row_is_disabled(ix, cx));
        self.set_selected(first, cx);
        self.scroll_to_item(0, ScrollStrategy::Top);
    }

    /// Move the selection by `delta` enabled rows as the arrow keys do, for a list that a search
    /// field drives while the field keeps the focus. Sends [`ListEvent::Select`].
    pub fn select_by(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.type_ahead.clear();
        self.step(delta, cx);
    }

    /// Scroll so row `index` is positioned according to `strategy`.
    pub fn scroll_to_item(&self, index: usize, strategy: ScrollStrategy) {
        if index < self.count {
            self.scroll_handle.scroll_to_item(index, strategy);
        }
    }

    /// Whether row `ix` is disabled or a header, which nothing selects.
    fn row_is_disabled(&self, ix: usize, cx: &App) -> bool {
        self.row_is_header(ix, cx)
            || self
                .is_row_disabled
                .as_ref()
                .is_some_and(|check| check(ix, cx))
    }

    fn row_is_header(&self, ix: usize, cx: &App) -> bool {
        self.is_header.as_ref().is_some_and(|check| check(ix, cx))
    }

    fn select_index(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.count || self.row_is_disabled(index, cx) {
            return;
        }
        // Going up to the first row of a group shows its header too.
        let header_above = index > 0
            && self.selected.is_some_and(|selected| index < selected)
            && self.row_is_header(index - 1, cx);
        let shown = if header_above { index - 1 } else { index };
        self.scroll_handle
            .scroll_to_item(shown, ScrollStrategy::Nearest);
        if self.selected != Some(index) {
            self.selected = Some(index);
            cx.emit(ListEvent::Select(Some(index)));
            cx.notify();
        }
    }
}

impl Focusable for List {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl List {
    fn render_row_element(
        &self,
        ix: usize,
        focused: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let selected = self.selected == Some(ix);
        let header = self.row_is_header(ix, cx);
        // A header is not selectable, but it is not disabled either.
        let row_disabled = self.disabled || (!header && self.row_is_disabled(ix, cx));
        let state = ListRowState {
            selected,
            focused,
            disabled: row_disabled,
        };
        let content = (self.render_row)(ix, state, window, cx);
        let theme = Theme::get(cx);
        let colors = theme.controls.list_row;
        let row = div()
            .id(("row", ix))
            .role(if header {
                Role::Heading
            } else {
                Role::ListBoxOption
            })
            .when(!header, |row| row.aria_selected(selected))
            .flex()
            .items_center()
            .w_full()
            .h(self.row_height)
            .px(theme.space.md)
            .overflow_hidden()
            .font_family(theme.text.family.clone())
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height))
            .child(content);

        if header {
            return row;
        }
        if row_disabled {
            return row
                .bg(colors.bg.disabled)
                .text_color(colors.text.disabled)
                .opacity(theme.controls.disabled_opacity)
                .cursor(CursorStyle::OperationNotAllowed);
        }

        let interactive = if selected {
            row.bg(colors.bg.selected)
                .text_color(colors.text.selected)
                .when(self.outline_selected, |row| {
                    row.relative().child(
                        div()
                            .debug_selector(|| "list-selected-outline".to_owned())
                            .absolute()
                            .inset_0()
                            .border(theme.border.width)
                            .border_color(theme.colors.accent),
                    )
                })
        } else {
            row.bg(colors.bg.normal)
                .text_color(colors.text.normal)
                .hover(move |style| style.bg(colors.bg.hover).text_color(colors.text.hover))
        };
        interactive.cursor_pointer().on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.type_ahead.clear();
                window.focus(&this.focus_handle, cx);
                this.select_index(ix, cx);
                if event.click_count >= 2 {
                    cx.emit(ListEvent::Activate(ix));
                }
            }),
        )
    }

    fn render_empty(&self, container: Stateful<Div>, cx: &App) -> Stateful<Div> {
        let Some(empty) = self.empty_text.clone() else {
            return container;
        };
        let theme = Theme::get(cx);
        container.child(
            div()
                .flex_1()
                .p(theme.space.md)
                .font_family(theme.text.family.clone())
                .text_size(theme.text.size)
                .line_height(relative(theme.text.line_height))
                .text_color(theme.colors.text_muted)
                .child(empty),
        )
    }
}

impl Render for List {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let focused = self.focus_handle.is_focused(window);
        let list_id = self.id.clone();

        let mut container = div()
            .id(list_id.clone())
            .role(Role::ListBox)
            .when(!self.aria_label.is_empty(), |el| {
                el.aria_label(self.aria_label.clone())
            })
            .flex()
            .w_full()
            .h_full()
            .min_w_0()
            .min_h_0()
            .bg(theme.colors.surface)
            .border(theme.border.width)
            .border_color(theme.colors.hairline);

        if self.disabled {
            container = container
                .opacity(theme.controls.disabled_opacity)
                .cursor(CursorStyle::OperationNotAllowed);
        } else {
            container = handle_tab_focus(
                container
                    .key_context(keys::CONTEXT)
                    .track_focus(&self.focus_handle)
                    .focus_visible(|style| focus_ring(style, theme))
                    .on_action(cx.listener(Self::on_select_prev))
                    .on_action(cx.listener(Self::on_select_next))
                    .on_action(cx.listener(Self::on_select_first))
                    .on_action(cx.listener(Self::on_select_last))
                    .on_action(cx.listener(Self::on_page_up))
                    .on_action(cx.listener(Self::on_page_down))
                    .on_action(cx.listener(Self::on_activate))
                    .on_key_down(cx.listener(Self::on_key_down)),
            );
        }

        if self.count == 0 {
            return self.render_empty(container, cx);
        }

        let uniform_id = ElementId::Name(format!("{list_id}-rows").into());
        let scrollbar_id = ElementId::Name(format!("{list_id}-scrollbar").into());
        let rows = uniform_list(
            uniform_id,
            self.count,
            cx.processor(move |this, range: Range<usize>, window, cx| {
                range
                    .map(|ix| this.render_row_element(ix, focused, window, cx))
                    .collect()
            }),
        )
        .track_scroll(&self.scroll_handle)
        .flex_1()
        .h_full()
        .min_w_0();

        container
            .child(rows)
            .child(Scrollbar::vertical(scrollbar_id, &self.scroll_handle))
    }
}
