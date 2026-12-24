//! The read-only picker of saved documents: the breadcrumb path of the open folder, and the list of
//! its folders and documents with keyboard navigation.

use std::rc::Rc;

use gpui::{
    App, Div, ElementId, FontWeight, KeyDownEvent, ParentElement, Role, ScrollHandle, Stateful,
    Styled, Window, div, prelude::*, px, white,
};
use rubigo::{Button, Theme};

use super::rules::{breadcrumbs, join_path};
use super::{DocumentListLabels, DocumentRow, EntryId, EntryKind};
use crate::actions::in_text_control;
use crate::dialogs::form_helpers::{ListHandles, style_selectable_row};
use crate::widgets::colors;

/// The largest height of the list in its dialog.
const LIST_MAX_HEIGHT_PX: f32 = 360.;

/// Callback invoked for a single [`EntryId`].
pub(crate) type DocumentRowCallback = Rc<dyn Fn(EntryId, &mut Window, &mut App)>;

/// Callbacks for interactions inside a document list.
#[derive(Clone)]
pub(crate) struct DocumentListHandlers {
    pub(crate) select: DocumentRowCallback,
    pub(crate) open: DocumentRowCallback,
}

/// Renders the clickable breadcrumb bar (e.g. `Builds / Boss / Old`).
pub(crate) fn render_folder_path(
    folder: &str,
    labels: DocumentListLabels,
    on_navigate: impl Fn(String, &mut Window, &mut App) + 'static,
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
        let nav = Rc::clone(&on_navigate);
        let mut btn = Button::new(
            ElementId::Name(format!("{prefix}-crumb-{index}").into()),
            label,
        )
        .compact()
        .text_size(theme.text.compact)
        .on_click(move |_, window, cx| nav(path.clone(), window, cx));
        if is_current {
            btn = btn.font_weight(FontWeight::BOLD).text_color(white());
        }
        bar = bar.child(btn);
    }
    bar
}

/// Renders the list of `rows`, or a text without rows.
pub(crate) fn render_document_list(
    folder: &str,
    rows: &[DocumentRow],
    selected: Option<&EntryId>,
    labels: DocumentListLabels,
    list_handles: &ListHandles,
    handlers: &DocumentListHandlers,
    cx: &App,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    let entries: Vec<EntryId> = rows.iter().map(DocumentRow::id).collect();
    let selected_entry = selected.cloned();
    let key_handlers = handlers.clone();
    let scroll = list_handles.scroll.clone();
    let list_id = format!("{}-list", labels.id_prefix);
    let selector = list_id.clone();
    let list = div()
        .id(ElementId::Name(list_id.into()))
        .debug_selector(move || selector.clone())
        .role(Role::ListBox)
        .aria_label(labels.list_aria_label)
        .track_focus(&list_handles.focus)
        .w_full()
        .flex()
        .flex_col()
        .min_h(px(168.))
        .max_h(px(LIST_MAX_HEIGHT_PX))
        .overflow_y_scroll()
        .track_scroll(&list_handles.scroll)
        .border_1()
        .border_color(colors::border())
        .bg(theme.colors.background)
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let selected = selected_entry.as_ref();
            if handle_key(
                event,
                &entries,
                selected,
                &key_handlers,
                &scroll,
                window,
                cx,
            ) {
                cx.stop_propagation();
            }
        });
    if rows.is_empty() {
        return list.child(
            div()
                .px(px(6.))
                .py(px(6.))
                .text_size(theme.text.compact)
                .text_color(theme.colors.text_muted)
                .child(format!("No saved {}.", labels.noun_plural)),
        );
    }
    let prefix_len = join_path(folder, "").len();
    list.children(rows.iter().enumerate().map(|(index, row)| {
        let is_selected = selected == Some(&row.id());
        render_row(
            format!("{}-row-{index}", labels.id_prefix),
            row,
            prefix_len,
            is_selected,
            list_handles,
            handlers,
            cx,
        )
    }))
}

fn render_row(
    id: String,
    row: &DocumentRow,
    prefix_len: usize,
    is_selected: bool,
    list_handles: &ListHandles,
    handlers: &DocumentListHandlers,
    cx: &App,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    let shown_path = row.path.get(prefix_len..).unwrap_or(&row.path);
    let primary_text = match row.kind {
        EntryKind::Folder => format!(">> {shown_path}"),
        EntryKind::Document => shown_path.to_owned(),
    };
    let entry = row.id();
    let handlers = handlers.clone();
    let list_focus = list_handles.focus.clone();
    let selector = id.clone();
    let muted = if is_selected {
        white()
    } else {
        theme.colors.text_muted
    };
    style_selectable_row(
        div()
            .id(ElementId::Name(id.into()))
            .debug_selector(move || selector)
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
        (handlers.select)(entry.clone(), window, cx);
        if event.click_count() == 2 {
            (handlers.open)(entry.clone(), window, cx);
        }
    })
    .child(div().flex_1().min_w_0().child(primary_text))
    .children(row.badge.map(|badge| {
        div()
            .flex_none()
            .px(px(4.))
            .border_1()
            .border_color(colors::border())
            .text_color(muted)
            .child(badge)
    }))
    .child(
        div()
            .flex_none()
            .text_color(muted)
            .child(row.detail.clone()),
    )
}

fn handle_key(
    event: &KeyDownEvent,
    entries: &[EntryId],
    selected: Option<&EntryId>,
    handlers: &DocumentListHandlers,
    scroll: &ScrollHandle,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if in_text_control(window) || event.keystroke.modifiers.modified() {
        return false;
    }
    let position = selected.and_then(|entry| entries.iter().position(|other| other == entry));
    let last = entries.len().checked_sub(1);
    let next = match event.keystroke.key.as_str() {
        "down" => last.map(|last| position.map_or(0, |index| (index + 1).min(last))),
        "up" => last.map(|last| position.map_or(last, |index| index.saturating_sub(1))),
        "enter" => {
            return selected.is_some_and(|entry| {
                (handlers.open)(entry.clone(), window, cx);
                true
            });
        }
        _ => None,
    };
    let Some(next) = next else {
        return false;
    };
    (handlers.select)(entries[next].clone(), window, cx);
    scroll.scroll_to_item(next);
    true
}
