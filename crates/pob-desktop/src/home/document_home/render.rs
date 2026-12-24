//! The page layout, the heading row, the keys, and the search field of a [`DocumentHome`].

use gpui::{
    Context, Div, ElementId, Entity, FontWeight, KeyDownEvent, MouseButton, ParentElement,
    Stateful, Styled, Subscription, Window, div, prelude::*, px,
};
use rubigo::{Button, IconName, Select, TextInput, TextInputEvent, Theme};

use super::DocumentHome;
use super::cards::render_cards;
use super::folders::render_folders;
use crate::actions::in_text_control;
use crate::widgets::document_list::render_banner;

/// The largest width of the page content.
const CONTENT_WIDTH_PX: f32 = 1112.;

/// The title of the documents of a home page.
fn home_title(title: &'static str, id: String, cx: &gpui::App) -> Div {
    let theme = Theme::get(cx);
    div()
        .debug_selector(move || id)
        .font_family(theme.text.heading_family.clone())
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(theme.text.title)
        .child(title)
}

/// The centered column of the page content, which keeps a row readable in a wide window.
pub(crate) fn home_column() -> Div {
    div()
        .w_full()
        .max_w(px(CONTENT_WIDTH_PX))
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(16.))
}

/// The heading row of the documents: `title`, and at the right the search, the `filters`, New
/// folder, and `new_document`.
pub(crate) fn render_toolbar<H: DocumentHome>(
    home: &H,
    title: &'static str,
    filters: impl IntoIterator<Item = Entity<Select>>,
    new_document: Button,
    cx: &Context<H>,
) -> Div {
    let theme = Theme::get(cx);
    let prefix = H::LABELS.id_prefix;
    let state = home.list_state();
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(theme.space.sm)
        .child(home_title(title, format!("{prefix}-home-title"), cx))
        .child(div().flex_1())
        .child(
            div()
                .debug_selector(move || format!("{prefix}-search"))
                .flex_1()
                .min_w(px(200.))
                .max_w(px(300.))
                .child(state.search_input.clone()),
        )
        .children(
            filters
                .into_iter()
                .map(|filter| div().min_w(px(140.)).child(filter)),
        )
        .child(
            Button::new(
                ElementId::Name(format!("{prefix}-new-folder").into()),
                "New folder",
            )
            .icon(IconName::FolderPlus)
            .disabled(state.busy)
            .on_click(cx.listener(|this, _, window, cx| this.open_new_folder(window, cx))),
        )
        .child(
            new_document
                .icon(IconName::Plus)
                .disabled(state.busy)
                .on_click(cx.listener(|this, _, _, cx| this.new_document(cx))),
        )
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
        .items_center()
        .min_w_0()
        .min_h_0()
        .bg(theme.colors.background)
        .text_color(theme.colors.text)
}

/// The keys of a home page: Mod+N starts a new document, Mod+V pastes the list clipboard, and
/// Mod+F focuses the search. Mod is Cmd on macOS and Ctrl elsewhere.
fn on_home_key_down<H: DocumentHome>(
    home: &mut H,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<H>,
) {
    let mods = event.keystroke.modifiers;
    let is_cmd = mods.secondary(cx) && !mods.alt && !mods.shift;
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
        "f" => {
            cx.stop_propagation();
            let search = home.search_focus_handle(cx);
            window.focus(&search, cx);
        }
        _ => {}
    }
}

/// The documents of a home page: `toolbar`, the banner, the inline form, the folder chips, and the
/// cards.
pub(crate) fn render_list_column<H: DocumentHome>(
    home: &H,
    toolbar: Div,
    window: &Window,
    cx: &Context<H>,
) -> Div {
    let state = home.list_state();
    let form = state.pending.as_ref().map(|pending| {
        let submit = cx.entity().downgrade();
        let cancel = cx.entity().downgrade();
        pending.render(
            H::LABELS,
            state.busy,
            move |window, cx| {
                let _ = submit.update(cx, |this, cx| this.submit_pending(window, cx));
            },
            move |window, cx| {
                let _ = cancel.update(cx, |this, cx| this.cancel_pending(window, cx));
            },
            cx,
        )
    });
    div()
        .flex()
        .flex_1()
        .flex_col()
        .min_w_0()
        .min_h_0()
        .gap(px(14.))
        .child(toolbar)
        .children(
            state
                .banner
                .as_ref()
                .map(|banner| render_banner(banner, cx)),
        )
        .children(form)
        .children(render_folders(home, cx))
        .child(render_cards(home, window, cx))
}
