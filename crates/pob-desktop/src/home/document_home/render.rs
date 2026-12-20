//! The list column, the keys, the search field, and the header parts of a [`DocumentHome`].

use std::rc::Rc;

use gpui::{
    Context, Div, Entity, FontWeight, KeyDownEvent, MouseButton, ParentElement, SharedString,
    Stateful, Styled, Subscription, Window, div, prelude::*, px,
};
use rubigo::{Button, TextInput, TextInputEvent, Theme};

use super::DocumentHome;
use crate::actions::in_text_control;
use crate::widgets::colors;
use crate::widgets::document_list::list::{
    DocumentDropCallback, DocumentListEdits, DocumentListHandlers, ListHeight,
    render_document_list, render_folder_path,
};
use crate::widgets::document_list::menu::DocumentListMenus;
use crate::widgets::document_list::{ClipboardMode, DocumentRow, render_banner};

/// The `← Back to <document>` button of a home page header.
pub(crate) fn back_button<H: DocumentHome>(
    id: &'static str,
    label: impl Into<SharedString>,
    cx: &Context<H>,
) -> Div {
    let theme = Theme::get(cx);
    div().debug_selector(move || id.to_owned()).child(
        Button::new(id, label)
            .compact()
            .text_size(theme.text.compact)
            .on_click(cx.listener(|this, _, _, cx| this.go_back(cx))),
    )
}

/// The header row of a home page.
pub(crate) fn home_header_row(cx: &gpui::App) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(16.))
        .py(px(8.))
        .border_b_1()
        .border_color(colors::border())
        .bg(theme.colors.surface)
}

/// The title of a home page header.
pub(crate) fn home_title(id: &'static str, title: &'static str, cx: &gpui::App) -> Div {
    let theme = Theme::get(cx);
    div()
        .debug_selector(move || id.to_owned())
        .text_size(theme.text.title)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.colors.text)
        .child(title)
}

/// Follows the search field of a home page: a change filters the list, and Escape closes the
/// inline form or returns to the open document.
pub(crate) fn subscribe_search<H: DocumentHome>(
    search_input: &Entity<TextInput>,
    window: &mut Window,
    cx: &mut Context<H>,
) -> Subscription {
    cx.subscribe_in(
        search_input,
        window,
        |this, field, event, window, cx| match *event {
            TextInputEvent::Change => {
                this.list_state_mut().search = field.read(cx).text().to_string();
                cx.notify();
            }
            TextInputEvent::Cancel => {
                if this.list_state().pending.is_some() {
                    this.cancel_pending(window, cx);
                } else {
                    this.go_back(cx);
                }
            }
            TextInputEvent::Submit => {}
        },
    )
}

/// The root of a home page: its focus, its keys, and the full-pane column.
pub(crate) fn home_root<H: DocumentHome>(
    id: &'static str,
    key_context: &'static str,
    home: &H,
    cx: &Context<H>,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .key_context(key_context)
        .track_focus(&home.focus_handle(cx))
        .on_key_down(cx.listener(on_home_key_down))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| {
                if window.focused(cx).is_none() {
                    window.focus(&this.focus_handle(cx), cx);
                }
            }),
        )
        .flex()
        .flex_1()
        .flex_col()
        .min_w_0()
        .min_h_0()
        .bg(theme.colors.background)
        .text_color(theme.colors.text)
}

/// The keys of a home page: Ctrl/Cmd+N starts a new document, Ctrl/Cmd+V pastes the list
/// clipboard, and Cmd+F (Ctrl+F outside macOS) focuses the search.
fn on_home_key_down<H: DocumentHome>(
    home: &mut H,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<H>,
) {
    let mods = event.keystroke.modifiers;
    let is_cmd = (mods.control || mods.platform) && !mods.alt && !mods.shift;
    if !is_cmd {
        return;
    }
    match event.keystroke.key.as_str() {
        // As in upstream, Ctrl/Cmd+N starts a new document also from the text fields.
        "n" => {
            cx.stop_propagation();
            home.new_document(cx);
        }
        "v" if !in_text_control(window) && home.has_clipboard() => {
            cx.stop_propagation();
            home.paste_clipboard(window, cx);
        }
        // Only Cmd on macOS, where Ctrl+F moves the cursor in a text field.
        "f" if mods.secondary(cx) => {
            cx.stop_propagation();
            let search = home.search_focus_handle(cx);
            window.focus(&search, cx);
        }
        _ => {}
    }
}

/// The list column: `toolbar`, the banner, the inline form, the folder path, and the list of
/// `rows`.
pub(crate) fn render_list_column<H: DocumentHome>(
    home: &H,
    toolbar: Div,
    rows: &[DocumentRow],
    cx: &Context<H>,
) -> Div {
    let state = home.list_state();
    let cut_entry = state
        .clipboard
        .as_ref()
        .filter(|clip| clip.mode == ClipboardMode::Cut)
        .map(|clip| &clip.entry);

    let nav = cx.entity().downgrade();
    let path_bar = render_folder_path(
        &state.folder,
        H::LABELS,
        move |folder, _, cx| {
            let _ = nav.update(cx, |this, cx| this.navigate_breadcrumb(folder, cx));
        },
        Some(&drop_callback(cx)),
        cx,
    );
    let list = render_document_list(
        &state.folder,
        rows,
        state.selected.as_ref(),
        cut_entry,
        H::LABELS,
        ListHeight::Fill,
        &state.handles,
        &list_handlers(cx),
        cx,
    );

    let mut column = div()
        .flex()
        .flex_1()
        .flex_col()
        .min_w_0()
        .min_h_0()
        .gap(px(8.))
        .p(px(16.))
        .child(toolbar);
    if let Some(banner) = &state.banner {
        column = column.child(render_banner(banner, cx));
    }
    if let Some(pending) = &state.pending {
        let submit = cx.entity().downgrade();
        let cancel = cx.entity().downgrade();
        column = column.child(pending.render(
            H::LABELS,
            state.busy,
            move |window, cx| {
                let _ = submit.update(cx, |this, cx| this.submit_pending(window, cx));
            },
            move |window, cx| {
                let _ = cancel.update(cx, |this, cx| this.cancel_pending(window, cx));
            },
            cx,
        ));
    }
    column.child(path_bar).child(list)
}

fn drop_callback<H: DocumentHome>(cx: &Context<H>) -> DocumentDropCallback {
    let view = cx.entity().downgrade();
    Rc::new(move |row, target, window, cx| {
        let _ = view.update(cx, |this, cx| {
            this.move_row_to_folder(row, &target, window, cx);
        });
    })
}

fn list_handlers<H: DocumentHome>(cx: &Context<H>) -> DocumentListHandlers {
    let select = cx.entity().downgrade();
    let open = cx.entity().downgrade();
    let rename = cx.entity().downgrade();
    let delete = cx.entity().downgrade();
    let copy = cx.entity().downgrade();
    let cut = cx.entity().downgrade();
    let row_menu = cx.entity().downgrade();
    let empty_menu = cx.entity().downgrade();
    let edits = DocumentListEdits {
        rename: Rc::new(move |row, window, cx| {
            let _ = rename.update(cx, |this, cx| {
                this.start_row_action(row, "rename", window, cx);
            });
        }),
        delete: Rc::new(move |row, window, cx| {
            let _ = delete.update(cx, |this, cx| {
                this.start_row_action(row, "delete", window, cx);
            });
        }),
        copy_clip: Rc::new(move |row, _, cx| {
            let _ = copy.update(cx, |this, cx| this.set_clipboard(false, row, cx));
        }),
        cut_clip: Rc::new(move |row, _, cx| {
            let _ = cut.update(cx, |this, cx| this.set_clipboard(true, row, cx));
        }),
        drop_to_folder: drop_callback(cx),
    };
    DocumentListHandlers {
        select: Rc::new(move |row, _, cx| {
            let _ = select.update(cx, |this, cx| this.select_row(row, cx));
        }),
        open: Rc::new(move |row, _, cx| {
            let _ = open.update(cx, |this, cx| this.open_row(row, cx));
        }),
        edits: Some(edits),
        menus: Some(DocumentListMenus {
            row: Rc::new(move |row, _, cx| {
                row_menu
                    .update(cx, |this, cx| this.row_menu(row, cx))
                    .unwrap_or_default()
            }),
            empty: Rc::new(move |_, cx| {
                empty_menu
                    .update(cx, |this, cx| this.empty_menu(cx))
                    .unwrap_or_default()
            }),
        }),
    }
}
