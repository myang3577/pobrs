//! Scrollable set list and action bar shared by build set managers and shared item sets.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Bounds, Div, ElementId, FocusHandle, KeyDownEvent, MouseButton, ParentElement, Pixels,
    Role, ScrollHandle, SharedString, Stateful, Styled, Window, canvas, div, prelude::*, px,
};
use rubigo::{Button, ContextMenu, ScrollArea, ScrollAxes, Scrollbar, TextTooltip, Theme};

use super::menu::{with_list_keyboard_menu, with_set_menu};
use super::{SetDrag, SetListRow, SetSource};
use crate::actions::in_text_control;
use crate::dialogs::form_helpers::{ListHandles, style_selectable_row};
use crate::widgets::colors;
use crate::widgets::sets::DragGhost;

/// Callback invoked with a set row ID.
pub(crate) type SetIdCallback = Rc<dyn Fn(u32, &mut Window, &mut App)>;

/// Callback invoked with no row argument (e.g. pane rename/delete).
pub(crate) type SetUnitCallback = Rc<dyn Fn(&mut Window, &mut App)>;

/// Callback invoked when a [`SetDrag`] payload is dropped on a row or list background.
pub(crate) type SetDropCallback = Rc<dyn Fn(SetDrag, Option<u32>, &mut Window, &mut App)>;

/// Callbacks invoked by [`render_set_list`] on selection, activation, keyboard actions, and drops.
#[derive(Clone)]
pub(crate) struct SetListHandlers {
    pub(crate) select: SetIdCallback,
    pub(crate) activate: Option<SetIdCallback>,
    pub(crate) rename: SetUnitCallback,
    /// Copies the selected set. `None` for a list without copies.
    pub(crate) copy: Option<SetUnitCallback>,
    pub(crate) delete: SetUnitCallback,
    pub(crate) drop: SetDropCallback,
}

/// Configuration for [`render_set_list`].
pub(crate) struct SetListSpec<'a> {
    pub(crate) id_prefix: &'static str,
    pub(crate) aria_label: &'a str,
    pub(crate) source: SetSource,
    pub(crate) rows: &'a [SetListRow],
    pub(crate) selected: Option<u32>,
    pub(crate) can_delete: bool,
    pub(crate) empty_text: Option<&'a str>,
    pub(crate) handles: &'a ListHandles,
}

fn compact_action_button(
    id: impl Into<ElementId>,
    label: &'static str,
    disabled: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Button {
    Button::new(id, label)
        .compact()
        .text_size(Theme::get(cx).text.compact)
        .disabled(disabled)
        .on_click(move |_, window, cx| on_click(window, cx))
}

fn action_bar_frame() -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .mb(px(4.))
}

/// Action bar layout for a build set pane (`[Copy, Delete]` left, `[New, Rename]` right).
#[expect(
    clippy::too_many_arguments,
    reason = "Build action bar binds Copy, Delete, New, and Rename handlers."
)]
pub(crate) fn render_build_actions(
    id_prefix: &'static str,
    has_selection: bool,
    can_delete: bool,
    on_copy: impl Fn(&mut Window, &mut App) + 'static,
    on_delete: impl Fn(&mut Window, &mut App) + 'static,
    on_new: impl Fn(&mut Window, &mut App) + 'static,
    on_rename: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    action_bar_frame()
        .child(compact_action_button(
            format!("{id_prefix}-copy"),
            "Copy",
            !has_selection,
            on_copy,
            cx,
        ))
        .child(compact_action_button(
            format!("{id_prefix}-delete"),
            "Delete",
            !has_selection || !can_delete,
            on_delete,
            cx,
        ))
        .child(div().flex_1())
        .child(compact_action_button(
            format!("{id_prefix}-new"),
            "New",
            false,
            on_new,
            cx,
        ))
        .child(compact_action_button(
            format!("{id_prefix}-rename"),
            "Rename",
            !has_selection,
            on_rename,
            cx,
        ))
}

/// Action bar layout for the shared item sets pane (`[Delete]` left, `[Rename]` right).
pub(crate) fn render_shared_actions(
    has_selection: bool,
    on_delete: impl Fn(&mut Window, &mut App) + 'static,
    on_rename: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    action_bar_frame()
        .child(compact_action_button(
            "shared-set-delete",
            "Delete",
            !has_selection,
            on_delete,
            cx,
        ))
        .child(div().flex_1())
        .child(compact_action_button(
            "shared-set-rename",
            "Rename",
            !has_selection,
            on_rename,
            cx,
        ))
}

/// Handles pane-level keyboard shortcuts (`F2`, `Delete`, `Backspace`) targeting `selected`.
pub(crate) fn handle_pane_key(
    event: &KeyDownEvent,
    has_selection: bool,
    can_delete: bool,
    on_rename: &dyn Fn(&mut Window, &mut App),
    on_delete: &dyn Fn(&mut Window, &mut App),
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if !has_selection || has_modifiers(event) || in_text_control(window) {
        return false;
    }
    match event.keystroke.key.as_str() {
        "f2" => {
            on_rename(window, cx);
            true
        }
        "delete" | "backspace" if can_delete => {
            on_delete(window, cx);
            true
        }
        _ => false,
    }
}

/// Renders the scrollable set list with keyboard navigation, double-click activation, row
/// tooltips, and drag-and-drop support. The list is at most half as high as the window.
pub(crate) fn render_set_list(
    spec: &SetListSpec<'_>,
    handlers: &SetListHandlers,
    window: &Window,
    cx: &App,
) -> Div {
    let scrollbar_id = ElementId::Name(format!("{}-scrollbar", spec.id_prefix).into());
    div()
        .flex()
        .child(
            render_set_rows(spec, handlers, window, cx)
                .flex_1()
                .min_w_0(),
        )
        .child(Scrollbar::vertical(scrollbar_id, &spec.handles.scroll))
}

fn render_set_rows(
    spec: &SetListSpec<'_>,
    handlers: &SetListHandlers,
    window: &Window,
    cx: &App,
) -> ContextMenu {
    let theme = Theme::get(cx);
    let keys = ListKeys {
        ids: spec.rows.iter().map(|row| row.id).collect(),
        selected: spec.selected,
        can_delete: spec.can_delete,
        select: Rc::clone(&handlers.select),
        activate: handlers.activate.clone(),
        rename: Rc::clone(&handlers.rename),
        delete: Rc::clone(&handlers.delete),
        scroll: spec.handles.scroll.clone(),
    };
    let bg_drop = Rc::clone(&handlers.drop);
    let selected_bounds = Rc::new(Cell::new(None));

    let mut list = div()
        .scroll_area(
            ElementId::Name(format!("{}-list", spec.id_prefix).into()),
            ScrollAxes::Vertical,
            &spec.handles.scroll,
        )
        .role(Role::ListBox)
        .aria_label(SharedString::from(spec.aria_label.to_owned()))
        .track_focus(&spec.handles.focus)
        .w_full()
        .flex()
        .flex_col()
        .min_h(px(168.))
        .max_h(window.viewport_size().height / 2.)
        .border_1()
        .border_color(colors::border())
        .bg(theme.colors.background)
        .can_drop(|dragged, _, _| dragged.is::<SetDrag>())
        .on_drop(move |drag: &SetDrag, window, cx| bg_drop(*drag, None, window, cx))
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            if keys.handle(event, window, cx) {
                cx.stop_propagation();
            }
        });

    if spec.rows.is_empty() {
        if let Some(empty) = spec.empty_text {
            list = list.child(
                div()
                    .px(px(6.))
                    .py(px(6.))
                    .text_size(theme.text.compact)
                    .text_color(theme.colors.text_muted)
                    .child(empty.to_owned()),
            );
        }
        return with_list_keyboard_menu(spec, list, selected_bounds, handlers);
    }

    for row in spec.rows {
        let is_selected = spec.selected == Some(row.id);
        let row_bounds = is_selected.then(|| Rc::clone(&selected_bounds));
        let el = render_set_row(
            spec.id_prefix,
            spec.source,
            row,
            is_selected,
            row_bounds,
            spec.handles.focus.clone(),
            handlers,
            cx,
        );
        list = list.child(with_set_menu(spec, row, el, handlers));
    }
    with_list_keyboard_menu(spec, list, selected_bounds, handlers)
}

#[expect(
    clippy::too_many_arguments,
    reason = "Set row rendering binds identity, source, selection, bounds probe, focus, and callbacks."
)]
fn render_set_row(
    id_prefix: &'static str,
    source: SetSource,
    row: &SetListRow,
    is_selected: bool,
    selected_bounds: Option<Rc<Cell<Option<Bounds<Pixels>>>>>,
    list_focus: FocusHandle,
    handlers: &SetListHandlers,
    cx: &App,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    let row_id = row.id;
    let display = if row.current {
        format!("{} (Current)", row.label)
    } else {
        row.label.clone()
    };
    let drag_label: SharedString = row.label.clone().into();
    let on_select = Rc::clone(&handlers.select);
    let on_activate = handlers.activate.clone();
    let on_drop = Rc::clone(&handlers.drop);
    let tooltip_text = row.tooltip.clone();
    let right_focus = list_focus.clone();

    let mut el = style_selectable_row(
        div()
            .id(ElementId::Name(format!("{id_prefix}-row-{row_id}").into()))
            .debug_selector(move || format!("{id_prefix}-row-{row_id}"))
            .relative()
            .role(Role::ListBoxOption)
            .w_full()
            .px(px(6.))
            .py(px(3.))
            .text_size(theme.text.compact)
            .cursor_pointer(),
        is_selected,
        cx,
    )
    .when_some(selected_bounds, |el, probe| {
        el.child(
            canvas(
                move |bounds, _, _| probe.set(Some(bounds)),
                |_, (), _, _| {},
            )
            .absolute()
            .inset_0(),
        )
    })
    .on_click(move |event, window, cx| {
        window.focus(&list_focus, cx);
        on_select(row_id, window, cx);
        if event.click_count() == 2
            && let Some(activate) = &on_activate
        {
            activate(row_id, window, cx);
        }
    })
    .on_mouse_down(MouseButton::Right, move |_, window, cx| {
        window.focus(&right_focus, cx);
    })
    .on_drag(SetDrag { source, id: row_id }, move |_, _, _, cx| {
        let text = drag_label.clone();
        cx.new(|_| DragGhost(text))
    })
    .can_drop(|dragged, _, _| dragged.is::<SetDrag>())
    .on_drop(move |drag: &SetDrag, window, cx| {
        cx.stop_propagation();
        on_drop(*drag, Some(row_id), window, cx);
    })
    .child(display);

    if let Some(tip) = tooltip_text {
        let tip: SharedString = tip.into();
        el = el.tooltip(move |_, cx| {
            let text = tip.clone();
            cx.new(|_| TextTooltip(text)).into()
        });
    }
    el
}

/// The keys of a set list: Up, Down, Home, and End select a row, Enter activates it, and F2,
/// Delete, and Backspace act on it.
struct ListKeys {
    ids: Vec<u32>,
    selected: Option<u32>,
    can_delete: bool,
    select: SetIdCallback,
    activate: Option<SetIdCallback>,
    rename: SetUnitCallback,
    delete: SetUnitCallback,
    /// Scrolls the row that the keys select into view.
    scroll: ScrollHandle,
}

impl ListKeys {
    fn handle(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
        if has_modifiers(event) || in_text_control(window) {
            return false;
        }
        let last = self.ids.len().checked_sub(1);
        let target = match event.keystroke.key.as_str() {
            "down" => self.step(1),
            "up" => self.step(-1),
            "home" => last.map(|_| 0),
            "end" => last,
            "enter" => {
                return match (self.selected, &self.activate) {
                    (Some(id), Some(activate)) => {
                        activate(id, window, cx);
                        true
                    }
                    _ => false,
                };
            }
            _ => {
                return handle_pane_key(
                    event,
                    self.selected.is_some(),
                    self.can_delete,
                    self.rename.as_ref(),
                    self.delete.as_ref(),
                    window,
                    cx,
                );
            }
        };
        let Some(index) = target else {
            return false;
        };
        (self.select)(self.ids[index], window, cx);
        self.scroll.scroll_to_item(index);
        true
    }

    /// The index of the row `delta` rows from the selected one, wrapping around the ends.
    fn step(&self, delta: isize) -> Option<usize> {
        let len = self.ids.len();
        if len == 0 {
            return None;
        }
        let current = self
            .selected
            .and_then(|id| self.ids.iter().position(|&item| item == id));
        Some(match current {
            Some(index) if delta >= 0 => (index + 1) % len,
            Some(index) => (index + len - 1) % len,
            None if delta >= 0 => 0,
            None => len - 1,
        })
    }
}

/// Whether a modifier other than Cmd is down. The keys also work with Cmd, so Cmd+Backspace
/// deletes as in the lists of macOS.
const fn has_modifiers(event: &KeyDownEvent) -> bool {
    let mods = event.keystroke.modifiers;
    mods.control || mods.alt || mods.shift
}

/// Renders an inline error alert inside a set pane or prompt.
pub(crate) fn render_inline_error(error: &str, cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .px(px(8.))
        .py(px(5.))
        .border_1()
        .border_color(theme.colors.danger)
        .text_size(theme.text.compact)
        .text_color(theme.colors.danger)
        .child(error.to_owned())
}
