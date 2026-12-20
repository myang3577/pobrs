//! Folder breadcrumb path and build list rendering with keyboard navigation and drag-and-drop.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Bounds, Div, ElementId, FocusHandle, FontWeight, KeyDownEvent, MouseButton, ParentElement,
    Pixels, Role, ScrollHandle, SharedString, Stateful, Styled, Window, div, prelude::*, px, rgb,
    white,
};
use pob_build::SavedKind;
use rubigo::{Button, Theme};

use super::menu::{BuildListMenus, wrap_list_menu, wrap_row_menu};
use super::rules::{
    BuildRowEntry, SelectedRow, breadcrumbs, can_move_to, character_text, game_badge, join_path,
};
use crate::actions::in_text_control;
use crate::dialogs::form_helpers::{ListHandles, style_selectable_row, track_selected_bounds};
use crate::widgets::colors;
use crate::widgets::sets::DragGhost;

/// Text color of a row marked for Cut (`Ctrl/Cmd+X`), matching `[data-cut="true"]` (`#c0b0b0`).
const CUT_TEXT_COLOR: u32 = 0x00c0_b0b0;

/// Drag payload for moving a saved build or folder onto a folder row or breadcrumb.
#[derive(Debug, Clone)]
pub(crate) struct BuildDrag(pub(crate) SelectedRow);

/// Callback invoked for a single [`SelectedRow`].
pub(crate) type BuildRowCallback = Rc<dyn Fn(SelectedRow, &mut Window, &mut App)>;

/// Callback invoked when a [`SelectedRow`] is dropped onto a target folder path.
pub(crate) type BuildDropCallback = Rc<dyn Fn(SelectedRow, String, &mut Window, &mut App)>;

/// Callbacks for interactions inside the builds list.
pub(crate) struct BuildListHandlers {
    pub(crate) select: BuildRowCallback,
    pub(crate) open: BuildRowCallback,
    /// The changes of the entries. `None` for a list that only opens builds.
    pub(crate) edits: Option<BuildListEdits>,
    /// Context menus for rows and empty space. `None` for read-only pickers.
    pub(crate) menus: Option<BuildListMenus>,
}

/// Callbacks that change the entries of the builds list: rename, delete, the clipboard, and
/// moves by drag and drop.
pub(crate) struct BuildListEdits {
    pub(crate) rename: BuildRowCallback,
    pub(crate) delete: BuildRowCallback,
    pub(crate) copy_clip: BuildRowCallback,
    pub(crate) cut_clip: BuildRowCallback,
    pub(crate) drop_to_folder: BuildDropCallback,
}

/// Renders the clickable breadcrumb bar (`Builds / Boss / Old`). With `on_drop`, each folder is a
/// drop target.
pub(crate) fn render_folder_path(
    folder: &str,
    on_navigate: impl Fn(String, &mut Window, &mut App) + 'static,
    on_drop: Option<&BuildDropCallback>,
    cx: &App,
) -> Div {
    let theme = Theme::get(cx);
    let crumbs = breadcrumbs(folder);
    let on_navigate = Rc::new(on_navigate);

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
            ElementId::Name(format!("builds-crumb-{index}").into()),
            label,
        )
        .compact()
        .text_size(theme.text.compact)
        .on_click(move |_, window, cx| nav(click_path.clone(), window, cx));
        if is_current {
            btn = btn.font_weight(FontWeight::BOLD).text_color(white());
        }

        let crumb = div().id(ElementId::Name(format!("builds-crumb-drop-{index}").into()));
        let crumb = match on_drop {
            Some(on_drop) => {
                let drop_check_path = path.clone();
                let drop_path = path.clone();
                let drop_cb = Rc::clone(on_drop);
                crumb
                    .can_drop(move |dragged, _, _| {
                        dragged
                            .downcast_ref::<BuildDrag>()
                            .is_some_and(|drag| can_move_to(&drag.0, &drop_check_path))
                    })
                    .on_drop(move |drag: &BuildDrag, window, cx| {
                        drop_cb(drag.0.clone(), drop_path.clone(), window, cx);
                    })
            }
            None => crumb,
        };
        bar = bar.child(crumb.child(btn));
    }
    bar
}

/// Renders the two-column builds/folders listbox or `"No saved builds."` when empty.
pub(crate) fn render_build_list(
    folder: &str,
    rows: &[BuildRowEntry],
    selected: Option<&SelectedRow>,
    cut_row: Option<&SelectedRow>,
    list_handles: &ListHandles,
    handlers: &BuildListHandlers,
    cx: &App,
) -> Div {
    let theme = Theme::get(cx);
    let prefix_len = join_path(folder, "").len();
    let row_selections: Rc<Vec<SelectedRow>> =
        Rc::new(rows.iter().map(BuildRowEntry::selection).collect());
    let selected_clone = selected.cloned();
    let selected_in_rows = selected.filter(|sel| row_selections.contains(sel)).cloned();
    let selected_bounds = Rc::new(Cell::new(None));
    let bg_focus = list_handles.focus.clone();
    let key_handlers = ListKeyHandlers {
        scroll: list_handles.scroll.clone(),
        select: Rc::clone(&handlers.select),
        open: Rc::clone(&handlers.open),
        edits: handlers.edits.as_ref().map(|edits| ListKeyEdits {
            rename: Rc::clone(&edits.rename),
            delete: Rc::clone(&edits.delete),
            copy_clip: Rc::clone(&edits.copy_clip),
            cut_clip: Rc::clone(&edits.cut_clip),
        }),
    };

    let mut list = div()
        .id("builds-list")
        .debug_selector(|| "builds-list".to_owned())
        .role(Role::ListBox)
        .aria_label("Saved builds list")
        .track_focus(&list_handles.focus)
        .w_full()
        .flex()
        .flex_col()
        .min_h(px(168.))
        .max_h(px(360.))
        .overflow_y_scroll()
        .track_scroll(&list_handles.scroll)
        .border_1()
        .border_color(colors::border())
        .bg(theme.colors.background)
        .on_mouse_down(MouseButton::Right, move |_, window, cx| {
            window.focus(&bg_focus, cx);
        })
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            if handle_build_list_key(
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

    if rows.is_empty() {
        list = list.child(
            div()
                .px(px(6.))
                .py(px(6.))
                .text_size(theme.text.compact)
                .text_color(theme.colors.text_muted)
                .child("No saved builds."),
        );
    } else {
        for (index, row) in rows.iter().enumerate() {
            let sel = row.selection();
            let is_selected = selected == Some(&sel);
            let is_cut = cut_row == Some(&sel);
            let row_bounds = is_selected.then(|| Rc::clone(&selected_bounds));
            let row_el = render_build_row(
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
            list = list.child(wrap_row_menu(index, sel, row_el, handlers.menus.as_ref()));
        }
    }

    div().child(wrap_list_menu(
        list,
        selected_in_rows,
        selected_bounds,
        handlers.menus.as_ref(),
    ))
}

#[expect(
    clippy::too_many_arguments,
    reason = "Row rendering needs index, entry, prefix length, visual flags, bounds probe, focus, and callbacks."
)]
fn render_build_row(
    index: usize,
    row: &BuildRowEntry,
    prefix_len: usize,
    is_selected: bool,
    is_cut: bool,
    selected_bounds: Option<Rc<Cell<Option<Bounds<Pixels>>>>>,
    list_focus: FocusHandle,
    handlers: &BuildListHandlers,
    cx: &App,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    let shown_path = row.path.get(prefix_len..).unwrap_or(&row.path);
    let primary_text = match row.kind {
        SavedKind::Folder => format!(">> {shown_path}"),
        SavedKind::Build => shown_path.to_owned(),
    };
    let secondary_text = row.build.as_ref().map_or_default(character_text);
    let badge = game_badge(row.build.as_ref().and_then(|build| build.game));

    let sel = row.selection();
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
                .id(ElementId::Name(format!("builds-row-{index}").into()))
                .debug_selector(move || format!("builds-row-{index}"))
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
    .when(!badge.is_empty(), |el| {
        el.child(render_game_badge(badge, is_selected, cx))
    })
    .child(
        div()
            .flex_none()
            .text_color(if is_selected {
                white()
            } else {
                theme.colors.text_muted
            })
            .child(secondary_text),
    );

    let Some(edits) = &handlers.edits else {
        return el;
    };
    attach_row_drag_drop(el, row, drag_sel, drag_label, edits)
}

fn attach_row_drag_drop(
    mut el: Stateful<Div>,
    row: &BuildRowEntry,
    drag_sel: SelectedRow,
    drag_label: SharedString,
    edits: &BuildListEdits,
) -> Stateful<Div> {
    el = el.on_drag(BuildDrag(drag_sel), move |_, _, _, cx| {
        let text = drag_label.clone();
        cx.new(|_| DragGhost(text))
    });
    if row.kind == SavedKind::Folder {
        let target_check = row.path.clone();
        let target_drop = row.path.clone();
        let on_drop = Rc::clone(&edits.drop_to_folder);
        el = el
            .can_drop(move |dragged, _, _| {
                dragged
                    .downcast_ref::<BuildDrag>()
                    .is_some_and(|drag| can_move_to(&drag.0, &target_check))
            })
            .on_drop(move |drag: &BuildDrag, window, cx| {
                cx.stop_propagation();
                on_drop(drag.0.clone(), target_drop.clone(), window, cx);
            });
    }
    el
}

/// The `PoE 1` or `PoE 2` badge of a build row.
fn render_game_badge(badge: &'static str, is_selected: bool, cx: &App) -> Div {
    div()
        .flex_none()
        .px(px(4.))
        .border_1()
        .border_color(colors::border())
        .text_color(if is_selected {
            white()
        } else {
            Theme::get(cx).colors.text_muted
        })
        .child(badge)
}

/// The row callbacks of the keyboard of the list.
struct ListKeyHandlers {
    /// Scrolls the row that the keys select into view.
    scroll: ScrollHandle,
    select: BuildRowCallback,
    open: BuildRowCallback,
    edits: Option<ListKeyEdits>,
}

/// The entry changes of the keyboard of the list: F2, Delete, and the clipboard.
struct ListKeyEdits {
    rename: BuildRowCallback,
    delete: BuildRowCallback,
    copy_clip: BuildRowCallback,
    cut_clip: BuildRowCallback,
}

fn handle_build_list_key(
    event: &KeyDownEvent,
    rows: &[SelectedRow],
    selected: Option<&SelectedRow>,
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
    let edit = |pick: fn(&ListKeyEdits) -> &BuildRowCallback, window: &mut Window, cx| match (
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
    rows: &[SelectedRow],
    selected: Option<&SelectedRow>,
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
