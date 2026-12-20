//! Context menus of set manager rows, for right-click and `Shift+F10` / Menu key.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{App, Bounds, Div, Pixels, Stateful, Styled, Window};
use rubigo::{ContextMenu, IconName, MenuItem};

use super::SetListRow;
use super::list::{SetListHandlers, SetListSpec, SetUnitCallback};
use crate::widgets::context_menu::{delete_key, join_groups, object_menu};

/// Builds the context menu entries of `row`. Each entry selects the row first, as the buttons act
/// on the selected set.
pub(super) fn set_row_menu(
    row_id: u32,
    current: bool,
    can_delete: bool,
    handlers: &SetListHandlers,
) -> Vec<MenuItem> {
    let select = Rc::clone(&handlers.select);
    let on_selected = |run: &SetUnitCallback| {
        let (select, run) = (Rc::clone(&select), Rc::clone(run));
        move |window: &mut Window, cx: &mut App| {
            select(row_id, window, cx);
            run(window, cx);
        }
    };
    let activate = handlers.activate.clone().map(|activate| {
        MenuItem::action("Set active", move |window, cx| activate(row_id, window, cx))
            .icon(IconName::CircleCheck)
            .checked(current)
    });
    let rename = MenuItem::action("Rename", on_selected(&handlers.rename))
        .icon(IconName::Pencil)
        .shortcut("F2");
    let copy = handlers
        .copy
        .as_ref()
        .map(|copy| MenuItem::action("Duplicate", on_selected(copy)).icon(IconName::CopyPlus));
    let delete = MenuItem::action("Delete", on_selected(&handlers.delete))
        .icon(IconName::Trash2)
        .shortcut(delete_key())
        .danger()
        .disabled(!can_delete);
    join_groups([
        activate.into_iter().collect(),
        [Some(rename), copy].into_iter().flatten().collect(),
        vec![delete],
    ])
}

/// Wraps a set row so right-clicking it opens its menu.
pub(super) fn with_set_menu(
    spec: &SetListSpec<'_>,
    row: &SetListRow,
    el: Stateful<Div>,
    handlers: &SetListHandlers,
) -> ContextMenu {
    let (row_id, current, can_delete) = (row.id, row.current, spec.can_delete);
    let handlers = handlers.clone();
    let id = format!("{}-menu-{row_id}", spec.id_prefix);
    object_menu(id, el, move |_, _| {
        set_row_menu(row_id, current, can_delete, &handlers)
    })
    .w_full()
}

/// Wraps the focused set list container so `Shift+F10` / Menu key opens the selected row's menu
/// at that row's bounds.
pub(super) fn with_list_keyboard_menu(
    spec: &SetListSpec<'_>,
    list: Stateful<Div>,
    selected_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    handlers: &SetListHandlers,
) -> ContextMenu {
    let selected = spec
        .selected
        .and_then(|id| spec.rows.iter().find(|row| row.id == id))
        .map(|row| (row.id, row.current));
    let can_delete = spec.can_delete;
    let handlers = handlers.clone();
    let id = format!("{}-list-menu", spec.id_prefix);
    object_menu(id, list, |_, _| Vec::new()).on_keyboard(move |_, _| {
        let items = selected.map_or_default(|(row_id, current)| {
            set_row_menu(row_id, current, can_delete, &handlers)
        });
        (selected_bounds.get(), items)
    })
}
