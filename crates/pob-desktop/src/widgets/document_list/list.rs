//! Folder breadcrumb path and document list rendering with keyboard navigation and drag-and-drop.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Bounds, Div, ElementId, FocusHandle, FontWeight, KeyDownEvent, MouseButton, ParentElement,
    Pixels, Role, ScrollHandle, SharedString, Stateful, Styled, Window, div, prelude::*, px, rgb,
    white,
};
use rubigo::{Button, Theme};

use super::cells::{render_badge_cell, render_column_header};
use super::menu::{DocumentListMenus, wrap_list_menu, wrap_row_menu};
use super::rules::{breadcrumbs, can_move_to, join_path};
use super::{DocumentListLabels, DocumentRow, EntryId, EntryKind, ListColumn};
use crate::actions::in_text_control;
use crate::dialogs::form_helpers::{ListHandles, style_selectable_row, track_selected_bounds};
use crate::widgets::colors;
use crate::widgets::sets::DragGhost;

/// Text color of a row marked for Cut (`Ctrl/Cmd+X`), matching `[data-cut="true"]` (`#c0b0b0`).
const CUT_TEXT_COLOR: u32 = 0x00c0_b0b0;

/// Drag payload for moving a document or folder onto a folder row or breadcrumb.
#[derive(Debug, Clone)]
pub(crate) struct DocumentDrag(pub(crate) EntryId);

/// Callback invoked for a single [`EntryId`].
pub(crate) type DocumentRowCallback = Rc<dyn Fn(EntryId, &mut Window, &mut App)>;

/// Callback invoked when an [`EntryId`] is dropped onto a target folder path.
pub(crate) type DocumentDropCallback = Rc<dyn Fn(EntryId, String, &mut Window, &mut App)>;

/// Vertical sizing mode of the document listbox.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ListHeight {
    /// Expands to fill remaining height inside a full-page layout.
    Fill,
    /// Caps height to `Pixels` inside a dialog or popover.
    Max(Pixels),
}

/// Callbacks for interactions inside a document list.
pub(crate) struct DocumentListHandlers {
    pub(crate) select: DocumentRowCallback,
    pub(crate) open: DocumentRowCallback,
    /// Mutations of list entries. `None` for read-only pickers.
    pub(crate) edits: Option<DocumentListEdits>,
    /// Context menus for rows and empty space. `None` for read-only pickers.
    pub(crate) menus: Option<DocumentListMenus>,
}

/// Callbacks that modify list entries: rename, delete, clipboard, and drag-and-drop moves.
pub(crate) struct DocumentListEdits {
    pub(crate) rename: DocumentRowCallback,
    pub(crate) delete: DocumentRowCallback,
    pub(crate) copy_clip: DocumentRowCallback,
    pub(crate) cut_clip: DocumentRowCallback,
    pub(crate) drop_to_folder: DocumentDropCallback,
}

/// Renders the clickable breadcrumb bar (e.g. `Builds / Boss / Old`). With `on_drop`, each folder
/// is a drop target.
pub(crate) fn render_folder_path(
    folder: &str,
    labels: DocumentListLabels,
    on_navigate: impl Fn(String, &mut Window, &mut App) + 'static,
    on_drop: Option<&DocumentDropCallback>,
    cx: &App,
) -> Div {
    let theme = Theme::get(cx);
    let crumbs = breadcrumbs(labels.root_name, folder);
    let on_navigate = Rc::new(on_navigate);
    let prefix = labels.id_prefix;

    let mut bar = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(4.))
        .text_size(theme.text.compact);

    for (index, (label, path)) in crumbs.into_iter().enumerate() {
        if index > 0 {
            bar = bar.child(div().text_color(theme.colors.text_muted).child("/"));
        }
        let is_current = path == folder;
        let click_path = path.clone();
        let nav = Rc::clone(&on_navigate);

        let mut btn = Button::new(
            ElementId::Name(format!("{prefix}-crumb-{index}").into()),
            label,
        )
        .compact()
        .text_size(theme.text.compact)
        .on_click(move |_, window, cx| nav(click_path.clone(), window, cx));
        if is_current {
            btn = btn.font_weight(FontWeight::BOLD).text_color(white());
        }

        let crumb = div().id(ElementId::Name(
            format!("{prefix}-crumb-drop-{index}").into(),
        ));
        let crumb = match on_drop {
            Some(on_drop) => {
                let drop_check_path = path.clone();
                let drop_path = path.clone();
                let drop_cb = Rc::clone(on_drop);
                crumb
                    .can_drop(move |dragged, _, _| {
                        dragged
                            .downcast_ref::<DocumentDrag>()
                            .is_some_and(|drag| can_move_to(&drag.0, &drop_check_path))
                    })
                    .on_drop(move |drag: &DocumentDrag, window, cx| {
                        drop_cb(drag.0.clone(), drop_path.clone(), window, cx);
                    })
            }
            None => crumb,
        };
        bar = bar.child(crumb.child(btn));
    }
    bar
}

/// Renders the two-column document/folder listbox or `labels.empty_text` when empty.
#[expect(
    clippy::too_many_arguments,
    reason = "Document list rendering takes folder, rows, selection, cut marker, labels, height, handles, and callbacks."
)]
pub(crate) fn render_document_list(
    folder: &str,
    rows: &[DocumentRow],
    selected: Option<&EntryId>,
    cut_entry: Option<&EntryId>,
    labels: DocumentListLabels,
    height: ListHeight,
    list_handles: &ListHandles,
    handlers: &DocumentListHandlers,
    cx: &App,
) -> Div {
    let theme = Theme::get(cx);
    let prefix = labels.id_prefix;
    let row_selections: Rc<Vec<EntryId>> = Rc::new(rows.iter().map(DocumentRow::id).collect());
    let selected_clone = selected.cloned();
    let selected_in_rows = selected.filter(|sel| row_selections.contains(sel)).cloned();
    let selected_bounds = Rc::new(Cell::new(None));
    let bg_focus = list_handles.focus.clone();
    let key_handlers = build_key_handlers(list_handles, handlers);

    let list_id = format!("{prefix}-list");
    let selector = list_id.clone();
    let mut list = div()
        .id(ElementId::Name(list_id.into()))
        .debug_selector(move || selector.clone())
        .role(Role::ListBox)
        .aria_label(labels.list_aria_label)
        .track_focus(&list_handles.focus)
        .w_full()
        .flex()
        .flex_col()
        .min_h(px(168.))
        .overflow_y_scroll()
        .track_scroll(&list_handles.scroll)
        .border_1()
        .border_color(colors::border())
        .bg(theme.colors.background)
        .on_mouse_down(MouseButton::Right, move |_, window, cx| {
            window.focus(&bg_focus, cx);
        })
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            if handle_document_list_key(
                event,
                &row_selections,
                selected_clone.as_ref(),
                &key_handlers,
                window,
                cx,
            ) {
                cx.stop_propagation();
            }
        });

    let fill_height = match height {
        ListHeight::Fill => {
            list = list.flex_1().min_h_0();
            true
        }
        ListHeight::Max(max) => {
            list = list.max_h(max);
            false
        }
    };

    list = populate_list_rows(
        list,
        folder,
        rows,
        selected,
        cut_entry,
        labels,
        &selected_bounds,
        list_handles,
        handlers,
        cx,
    );

    let wrapped = wrap_list_menu(
        prefix,
        list,
        selected_in_rows,
        selected_bounds,
        fill_height,
        handlers.menus.as_ref(),
    );
    div()
        .when(fill_height, |el| el.flex().flex_col().flex_1().min_h_0())
        .when(
            labels.badge_column.is_some() || !labels.columns.is_empty(),
            |el| el.child(render_column_header(labels, cx)),
        )
        .child(wrapped)
}

fn build_key_handlers(
    list_handles: &ListHandles,
    handlers: &DocumentListHandlers,
) -> ListKeyHandlers {
    ListKeyHandlers {
        scroll: list_handles.scroll.clone(),
        select: Rc::clone(&handlers.select),
        open: Rc::clone(&handlers.open),
        edits: handlers.edits.as_ref().map(|edits| ListKeyEdits {
            rename: Rc::clone(&edits.rename),
            delete: Rc::clone(&edits.delete),
            copy_clip: Rc::clone(&edits.copy_clip),
            cut_clip: Rc::clone(&edits.cut_clip),
        }),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Populating rows requires list container, folder, rows, selection, cut marker, labels, bounds probe, handles, and callbacks."
)]
fn populate_list_rows(
    mut list: Stateful<Div>,
    folder: &str,
    rows: &[DocumentRow],
    selected: Option<&EntryId>,
    cut_entry: Option<&EntryId>,
    labels: DocumentListLabels,
    selected_bounds: &Rc<Cell<Option<Bounds<Pixels>>>>,
    list_handles: &ListHandles,
    handlers: &DocumentListHandlers,
    cx: &App,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    if rows.is_empty() {
        return list.child(
            div()
                .px(px(6.))
                .py(px(6.))
                .text_size(theme.text.compact)
                .text_color(theme.colors.text_muted)
                .child(labels.empty_text),
        );
    }
    let prefix_len = join_path(folder, "").len();
    for (index, row) in rows.iter().enumerate() {
        let sel = row.id();
        let is_selected = selected == Some(&sel);
        let is_cut = cut_entry == Some(&sel);
        let row_bounds = is_selected.then(|| Rc::clone(selected_bounds));
        let row_el = render_document_row(
            (labels.id_prefix, labels.badge_column, labels.columns),
            index,
            row,
            prefix_len,
            is_selected,
            is_cut,
            row_bounds,
            list_handles.focus.clone(),
            handlers,
            cx,
        );
        list = list.child(wrap_row_menu(
            labels.id_prefix,
            index,
            sel,
            row_el,
            handlers.menus.as_ref(),
        ));
    }
    list
}

#[expect(
    clippy::too_many_arguments,
    reason = "Row rendering needs id prefix, index, row, prefix length, visual flags, bounds probe, focus, and callbacks."
)]
fn render_document_row(
    (id_prefix, badge_column, columns): (&'static str, Option<ListColumn>, &'static [ListColumn]),
    index: usize,
    row: &DocumentRow,
    prefix_len: usize,
    is_selected: bool,
    is_cut: bool,
    selected_bounds: Option<Rc<Cell<Option<Bounds<Pixels>>>>>,
    list_focus: FocusHandle,
    handlers: &DocumentListHandlers,
    cx: &App,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    let shown_path = row.path.get(prefix_len..).unwrap_or(&row.path);
    let primary_text = match row.kind {
        EntryKind::Folder => format!(">> {shown_path}"),
        EntryKind::Document => shown_path.to_owned(),
    };

    let sel = row.id();
    let click_sel = sel.clone();
    let dbl_sel = sel.clone();
    let right_sel = sel.clone();
    let drag_sel = sel;
    let drag_label: SharedString = primary_text.clone().into();
    let on_select = Rc::clone(&handlers.select);
    let right_select = Rc::clone(&handlers.select);
    let on_open = Rc::clone(&handlers.open);
    let right_focus = list_focus.clone();

    let el = track_selected_bounds(
        style_selectable_row(
            div()
                .id(ElementId::Name(format!("{id_prefix}-row-{index}").into()))
                .debug_selector(move || format!("{id_prefix}-row-{index}"))
                .relative()
                .role(Role::ListBoxOption)
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(6.))
                .py(px(3.))
                .border_b_1()
                .border_color(colors::border())
                .text_size(theme.text.compact)
                .cursor_default(),
            is_selected,
            cx,
        ),
        selected_bounds,
    )
    .on_click(move |event, window, cx| {
        window.focus(&list_focus, cx);
        on_select(click_sel.clone(), window, cx);
        if event.click_count() == 2 {
            on_open(dbl_sel.clone(), window, cx);
        }
    })
    .on_mouse_down(MouseButton::Right, move |event, window, cx| {
        window.focus(&right_focus, cx);
        let event = crate::widgets::input::pointer::pressed(event, cx);
        if event.button == MouseButton::Left {
            cx.stop_propagation();
            right_select(right_sel.clone(), window, cx);
        }
    })
    .child(
        div()
            .flex_1()
            .min_w_0()
            .when(is_cut, |el| el.text_color(rgb(CUT_TEXT_COLOR)))
            .child(primary_text),
    )
    .children(render_badge_cell(
        badge_column,
        row.badge.clone(),
        is_selected,
        cx,
    ))
    .children(row.details.iter().enumerate().map(|(index, detail)| {
        div()
            .flex_none()
            .when_some(columns.get(index), |cell, column| cell.w(px(column.width)))
            .text_color(if is_selected {
                white()
            } else {
                theme.colors.text_muted
            })
            .child(detail.clone())
    }));

    let Some(edits) = &handlers.edits else {
        return el;
    };
    attach_row_drag_drop(el, row, drag_sel, drag_label, edits)
}

fn attach_row_drag_drop(
    mut el: Stateful<Div>,
    row: &DocumentRow,
    drag_sel: EntryId,
    drag_label: SharedString,
    edits: &DocumentListEdits,
) -> Stateful<Div> {
    el = el.on_drag(DocumentDrag(drag_sel), move |_, _, _, cx| {
        let text = drag_label.clone();
        cx.new(|_| DragGhost(text))
    });
    if row.kind == EntryKind::Folder {
        let target_check = row.path.clone();
        let target_drop = row.path.clone();
        let on_drop = Rc::clone(&edits.drop_to_folder);
        el = el
            .can_drop(move |dragged, _, _| {
                dragged
                    .downcast_ref::<DocumentDrag>()
                    .is_some_and(|drag| can_move_to(&drag.0, &target_check))
            })
            .on_drop(move |drag: &DocumentDrag, window, cx| {
                cx.stop_propagation();
                on_drop(drag.0.clone(), target_drop.clone(), window, cx);
            });
    }
    el
}

/// Row callbacks invoked by keyboard shortcuts in the listbox.
struct ListKeyHandlers {
    /// Scrolls the row selected by keyboard navigation into view.
    scroll: ScrollHandle,
    select: DocumentRowCallback,
    open: DocumentRowCallback,
    edits: Option<ListKeyEdits>,
}

/// Entry-modifying keyboard callbacks: F2, Delete/Backspace, and clipboard.
struct ListKeyEdits {
    rename: DocumentRowCallback,
    delete: DocumentRowCallback,
    copy_clip: DocumentRowCallback,
    cut_clip: DocumentRowCallback,
}

fn handle_document_list_key(
    event: &KeyDownEvent,
    rows: &[EntryId],
    selected: Option<&EntryId>,
    handlers: &ListKeyHandlers,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if in_text_control(window) {
        return false;
    }
    let mods = event.keystroke.modifiers;
    let is_cmd = (mods.control || mods.platform) && !mods.alt && !mods.shift;
    let plain = !mods.control && !mods.platform && !mods.alt && !mods.shift;
    let key = event.keystroke.key.as_str();
    let edit = |pick: fn(&ListKeyEdits) -> &DocumentRowCallback, window: &mut Window, cx| match (
        selected,
        &handlers.edits,
    ) {
        (Some(row), Some(edits)) => {
            pick(edits)(row.clone(), window, cx);
            true
        }
        _ => false,
    };

    if is_cmd {
        return match key {
            "c" => edit(|edits| &edits.copy_clip, window, cx),
            "x" => edit(|edits| &edits.cut_clip, window, cx),
            _ => false,
        };
    }

    if !plain {
        return false;
    }

    match key {
        "down" => step_selection(rows, selected, 1, handlers, window, cx),
        "up" => step_selection(rows, selected, -1, handlers, window, cx),
        "enter" => selected.is_some_and(|row| {
            (handlers.open)(row.clone(), window, cx);
            true
        }),
        "f2" => edit(|edits| &edits.rename, window, cx),
        "delete" | "backspace" => edit(|edits| &edits.delete, window, cx),
        _ => false,
    }
}

fn step_selection(
    rows: &[EntryId],
    selected: Option<&EntryId>,
    delta: isize,
    handlers: &ListKeyHandlers,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if rows.is_empty() {
        return false;
    }
    let next_ix = match selected.and_then(|sel| rows.iter().position(|r| r == sel)) {
        Some(ix) => {
            if delta > 0 {
                (ix + 1).min(rows.len() - 1)
            } else {
                ix.saturating_sub(1)
            }
        }
        None => {
            if delta > 0 {
                0
            } else {
                rows.len() - 1
            }
        }
    };
    (handlers.select)(rows[next_ix].clone(), window, cx);
    handlers.scroll.scroll_to_item(next_ix);
    true
}
