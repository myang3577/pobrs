//! Folder breadcrumb path and build list rendering with keyboard navigation and drag-and-drop.

use std::rc::Rc;

use gpui::{
    App, Div, ElementId, FocusHandle, FontWeight, KeyDownEvent, ParentElement, Role, SharedString,
    Stateful, Styled, Window, div, prelude::*, px, rgb, white,
};
use pob_app::SavedKind;
use rubigo::{Button, Theme};

use super::rules::{
    BuildRowEntry, SelectedRow, breadcrumbs, can_move_to, character_text, join_path,
};
use crate::actions::in_text_control;
use crate::dialogs::form_helpers::style_selectable_row;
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
    pub(crate) rename: BuildRowCallback,
    pub(crate) delete: BuildRowCallback,
    pub(crate) copy_clip: BuildRowCallback,
    pub(crate) cut_clip: BuildRowCallback,
    pub(crate) drop_to_folder: BuildDropCallback,
}

/// Renders the clickable breadcrumb bar (`Builds / Boss / Old`) with folder drop targets.
pub(crate) fn render_folder_path(
    folder: &str,
    on_navigate: impl Fn(String, &mut Window, &mut App) + 'static,
    on_drop: impl Fn(SelectedRow, String, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    let theme = Theme::get(cx);
    let crumbs = breadcrumbs(folder);
    let on_navigate = Rc::new(on_navigate);
    let on_drop = Rc::new(on_drop);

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
        let drop_check_path = path.clone();
        let drop_path = path.clone();
        let nav = Rc::clone(&on_navigate);
        let drop_cb = Rc::clone(&on_drop);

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

        bar = bar.child(
            div()
                .id(ElementId::Name(format!("builds-crumb-drop-{index}").into()))
                .can_drop(move |dragged, _, _| {
                    dragged
                        .downcast_ref::<BuildDrag>()
                        .is_some_and(|drag| can_move_to(&drag.0, &drop_check_path))
                })
                .on_drop(move |drag: &BuildDrag, window, cx| {
                    drop_cb(drag.0.clone(), drop_path.clone(), window, cx);
                })
                .child(btn),
        );
    }
    bar
}

/// Renders the two-column builds/folders listbox or `"No saved builds."` when empty.
pub(crate) fn render_build_list(
    folder: &str,
    rows: &[BuildRowEntry],
    selected: Option<&SelectedRow>,
    cut_row: Option<&SelectedRow>,
    focus_handle: &FocusHandle,
    handlers: &BuildListHandlers,
    cx: &App,
) -> Div {
    let theme = Theme::get(cx);
    if rows.is_empty() {
        return div().child(
            div()
                .text_size(theme.text.compact)
                .text_color(theme.colors.text_muted)
                .child("No saved builds."),
        );
    }

    let prefix_len = join_path(folder, "").len();
    let row_selections: Rc<Vec<SelectedRow>> =
        Rc::new(rows.iter().map(BuildRowEntry::selection).collect());
    let selected_clone = selected.cloned();
    let key_select = Rc::clone(&handlers.select);
    let key_open = Rc::clone(&handlers.open);
    let key_rename = Rc::clone(&handlers.rename);
    let key_delete = Rc::clone(&handlers.delete);
    let key_copy = Rc::clone(&handlers.copy_clip);
    let key_cut = Rc::clone(&handlers.cut_clip);

    let mut list = div()
        .id("builds-list")
        .role(Role::ListBox)
        .aria_label("Saved builds list")
        .track_focus(focus_handle)
        .flex()
        .flex_col()
        .max_h(px(360.))
        .overflow_y_scroll()
        .border_1()
        .border_color(colors::border())
        .bg(theme.colors.background)
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            if handle_build_list_key(
                event,
                &row_selections,
                selected_clone.as_ref(),
                &key_select,
                &key_open,
                &key_rename,
                &key_delete,
                &key_copy,
                &key_cut,
                window,
                cx,
            ) {
                cx.stop_propagation();
            }
        });

    for (index, row) in rows.iter().enumerate() {
        let sel = row.selection();
        let is_selected = selected == Some(&sel);
        let is_cut = cut_row == Some(&sel);
        list = list.child(render_build_row(
            index,
            row,
            prefix_len,
            is_selected,
            is_cut,
            focus_handle.clone(),
            handlers,
            cx,
        ));
    }

    div().child(list)
}

#[expect(
    clippy::too_many_arguments,
    reason = "Row rendering needs index, entry, prefix length, visual flags, focus, and callbacks."
)]
fn render_build_row(
    index: usize,
    row: &BuildRowEntry,
    prefix_len: usize,
    is_selected: bool,
    is_cut: bool,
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

    let sel = row.selection();
    let click_sel = sel.clone();
    let dbl_sel = sel.clone();
    let drag_sel = sel.clone();
    let drag_label: SharedString = primary_text.clone().into();
    let on_select = Rc::clone(&handlers.select);
    let on_open = Rc::clone(&handlers.open);

    let mut el = style_selectable_row(
        div()
            .id(ElementId::Name(format!("builds-row-{index}").into()))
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
    )
    .on_click(move |event, window, cx| {
        window.focus(&list_focus, cx);
        on_select(click_sel.clone(), window, cx);
        if event.click_count() == 2 {
            on_open(dbl_sel.clone(), window, cx);
        }
    })
    .on_drag(BuildDrag(drag_sel), move |_, _, _, cx| {
        let text = drag_label.clone();
        cx.new(|_| DragGhost(text))
    })
    .child(
        div()
            .flex_1()
            .min_w_0()
            .when(is_cut, |el| el.text_color(rgb(CUT_TEXT_COLOR)))
            .child(primary_text),
    )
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

    if row.kind == SavedKind::Folder {
        let target_check = row.path.clone();
        let target_drop = row.path.clone();
        let on_drop = Rc::clone(&handlers.drop_to_folder);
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

#[expect(
    clippy::too_many_arguments,
    reason = "Keyboard handler routes row navigation, open, rename, delete, copy, and cut."
)]
fn handle_build_list_key(
    event: &KeyDownEvent,
    rows: &[SelectedRow],
    selected: Option<&SelectedRow>,
    on_select: &BuildRowCallback,
    on_open: &BuildRowCallback,
    on_rename: &BuildRowCallback,
    on_delete: &BuildRowCallback,
    on_copy_clip: &BuildRowCallback,
    on_cut_clip: &BuildRowCallback,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if in_text_control(window) {
        return false;
    }
    let mods = event.keystroke.modifiers;
    let is_cmd = (mods.control || mods.platform) && !mods.alt && !mods.shift;
    let plain = !mods.control && !mods.platform && !mods.alt && !mods.shift;

    if is_cmd {
        let Some(row) = selected else {
            return false;
        };
        return match event.keystroke.key.as_str() {
            "c" => {
                on_copy_clip(row.clone(), window, cx);
                true
            }
            "x" => {
                on_cut_clip(row.clone(), window, cx);
                true
            }
            _ => false,
        };
    }

    if !plain {
        return false;
    }

    match event.keystroke.key.as_str() {
        "down" => step_selection(rows, selected, 1, on_select, window, cx),
        "up" => step_selection(rows, selected, -1, on_select, window, cx),
        "enter" => selected.is_some_and(|row| {
            on_open(row.clone(), window, cx);
            true
        }),
        "f2" => selected.is_some_and(|row| {
            on_rename(row.clone(), window, cx);
            true
        }),
        "delete" => selected.is_some_and(|row| {
            on_delete(row.clone(), window, cx);
            true
        }),
        _ => false,
    }
}

fn step_selection(
    rows: &[SelectedRow],
    selected: Option<&SelectedRow>,
    delta: isize,
    on_select: &BuildRowCallback,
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
    on_select(rows[next_ix].clone(), window, cx);
    true
}
