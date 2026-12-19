//! Scrollable set list and action bar shared by build set managers and shared item sets.

use std::rc::Rc;

use gpui::{
    App, Context, Div, ElementId, FocusHandle, KeyDownEvent, ParentElement, Role, ScrollHandle,
    SharedString, Stateful, Styled, Window, div, prelude::*, px,
};
use rubigo::{Button, ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::{SetDrag, SetListRow, SetSource};
use crate::actions::in_text_control;
use crate::dialogs::form_helpers::style_selectable_row;
use crate::widgets::colors;
use crate::widgets::sets::DragGhost;
use rubigo::TextTooltip;

/// Callback invoked with a set row ID.
pub(crate) type SetIdCallback = Rc<dyn Fn(u32, &mut Window, &mut App)>;

/// Callback invoked with no row argument (e.g. pane rename/delete).
pub(crate) type SetUnitCallback = Rc<dyn Fn(&mut Window, &mut App)>;

/// Callback invoked when a [`SetDrag`] payload is dropped on a row or list background.
pub(crate) type SetDropCallback = Rc<dyn Fn(SetDrag, Option<u32>, &mut Window, &mut App)>;

/// Callbacks invoked by [`render_set_list`] on selection, activation, keyboard actions, and drops.
pub(crate) struct SetListHandlers {
    pub(crate) select: SetIdCallback,
    pub(crate) activate: Option<SetIdCallback>,
    pub(crate) rename: SetUnitCallback,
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
    pub(crate) focus_handle: &'a FocusHandle,
    pub(crate) scroll: &'a ScrollHandle,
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
/// tooltips, and drag-and-drop support.
pub(crate) fn render_set_list(spec: &SetListSpec<'_>, handlers: &SetListHandlers, cx: &App) -> Div {
    let scrollbar_id = ElementId::Name(format!("{}-scrollbar", spec.id_prefix).into());
    div()
        .flex()
        .child(render_set_rows(spec, handlers, cx).flex_1().min_w_0())
        .child(Scrollbar::vertical(scrollbar_id, spec.scroll))
}

fn render_set_rows(spec: &SetListSpec<'_>, handlers: &SetListHandlers, cx: &App) -> Stateful<Div> {
    let theme = Theme::get(cx);
    let ids: Rc<Vec<u32>> = Rc::new(spec.rows.iter().map(|row| row.id).collect());
    let selected = spec.selected;
    let can_delete = spec.can_delete;
    let key_select = Rc::clone(&handlers.select);
    let key_activate = handlers.activate.clone();
    let key_rename = Rc::clone(&handlers.rename);
    let key_delete = Rc::clone(&handlers.delete);
    let bg_drop = Rc::clone(&handlers.drop);

    let mut list = div()
        .scroll_area(
            ElementId::Name(format!("{}-list", spec.id_prefix).into()),
            ScrollAxes::Vertical,
            spec.scroll,
        )
        .role(Role::ListBox)
        .aria_label(SharedString::from(spec.aria_label.to_owned()))
        .track_focus(spec.focus_handle)
        .flex()
        .flex_col()
        .min_h(px(168.))
        .max_h(px(360.))
        .border_1()
        .border_color(colors::border())
        .bg(theme.colors.background)
        .can_drop(|dragged, _, _| dragged.is::<SetDrag>())
        .on_drop(move |drag: &SetDrag, window, cx| bg_drop(*drag, None, window, cx))
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            if handle_list_key(
                event,
                &ids,
                selected,
                can_delete,
                &key_select,
                key_activate.as_ref(),
                &key_rename,
                &key_delete,
                window,
                cx,
            ) {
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
        return list;
    }

    for row in spec.rows {
        list = list.child(render_set_row(
            spec.id_prefix,
            spec.source,
            row,
            selected == Some(row.id),
            spec.focus_handle.clone(),
            handlers,
            cx,
        ));
    }
    list
}

fn render_set_row(
    id_prefix: &'static str,
    source: SetSource,
    row: &SetListRow,
    is_selected: bool,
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

    let mut el = style_selectable_row(
        div()
            .id(ElementId::Name(format!("{id_prefix}-row-{row_id}").into()))
            .role(Role::ListBoxOption)
            .w_full()
            .px(px(6.))
            .py(px(3.))
            .text_size(theme.text.compact)
            .cursor_pointer(),
        is_selected,
        cx,
    )
    .on_click(move |event, window, cx| {
        window.focus(&list_focus, cx);
        on_select(row_id, window, cx);
        if event.click_count() == 2
            && let Some(activate) = &on_activate
        {
            activate(row_id, window, cx);
        }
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

#[expect(
    clippy::too_many_arguments,
    reason = "Keyboard dispatch coordinates navigation, activation, rename, and delete callbacks."
)]
fn handle_list_key(
    event: &KeyDownEvent,
    ids: &[u32],
    selected: Option<u32>,
    can_delete: bool,
    on_select: &SetIdCallback,
    on_activate: Option<&SetIdCallback>,
    on_rename: &SetUnitCallback,
    on_delete: &SetUnitCallback,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if has_modifiers(event) || in_text_control(window) {
        return false;
    }
    match event.keystroke.key.as_str() {
        "down" => select_step(ids, selected, 1, on_select, window, cx),
        "up" => select_step(ids, selected, -1, on_select, window, cx),
        "home" => ids.first().is_some_and(|&id| {
            on_select(id, window, cx);
            true
        }),
        "end" => ids.last().is_some_and(|&id| {
            on_select(id, window, cx);
            true
        }),
        "enter" => {
            if let (Some(id), Some(activate)) = (selected, on_activate) {
                activate(id, window, cx);
                true
            } else {
                false
            }
        }
        _ => handle_pane_key(
            event,
            selected.is_some(),
            can_delete,
            on_rename.as_ref(),
            on_delete.as_ref(),
            window,
            cx,
        ),
    }
}

fn select_step(
    ids: &[u32],
    selected: Option<u32>,
    delta: isize,
    on_select: &SetIdCallback,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if ids.is_empty() {
        return false;
    }
    let next_index = match selected.and_then(|id| ids.iter().position(|&item| item == id)) {
        Some(index) => {
            let len = ids.len();
            if delta >= 0 {
                (index + 1) % len
            } else {
                (index + len - 1) % len
            }
        }
        None => {
            if delta >= 0 {
                0
            } else {
                ids.len() - 1
            }
        }
    };
    on_select(ids[next_index], window, cx);
    true
}

const fn has_modifiers(event: &KeyDownEvent) -> bool {
    let mods = event.keystroke.modifiers;
    mods.control || mods.platform || mods.alt || mods.shift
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

/// Helper to create a focused list handle for a set pane.
pub(crate) fn list_focus_handle<V: 'static>(cx: &mut Context<V>) -> FocusHandle {
    cx.focus_handle().tab_stop(true)
}
