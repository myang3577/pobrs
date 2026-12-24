//! The cards of a [`DocumentHome`]: one card for each saved document in the open folder and below
//! it, in two columns, or in one column on a narrow page. The page draws only the visible cards.

mod card;
mod keys;

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, ElementId, MouseButton, Pixels, Role, ScrollStrategy, Window,
    div, prelude::*, px, uniform_list,
};
use jiff::ZonedDateTime;
use rubigo::{Button, Icon, IconName, Scrollbar, Theme, focus_ring};

use super::DocumentHome;
use crate::widgets::breakdown::bounds_probe;
use crate::widgets::context_menu::object_menu;
use crate::widgets::document_list::rules::join_path;
use crate::widgets::document_list::{DocumentListLabels, EntryId, EntryKind};
use card::{CARD_HEIGHT_PX, CardState, render_card};

pub use card::{CardArt, DocumentCard};

/// The space between two cards.
const CARD_GAP_PX: f32 = 14.;
/// The smallest width of the page content that has two columns.
const TWO_COLUMNS_PX: f32 = 720.;

/// The columns of cards that fit in `width`.
fn columns_in(width: Pixels) -> usize {
    if width < px(TWO_COLUMNS_PX) { 1 } else { 2 }
}

pub(super) fn document_entry(path: &str) -> EntryId {
    EntryId {
        kind: EntryKind::Document,
        path: path.to_owned(),
    }
}

/// Renders the cards, or the text for a page without cards. The area takes the focus, the keys,
/// and a right click on empty space.
pub(super) fn render_cards<H: DocumentHome>(
    home: &H,
    window: &Window,
    cx: &Context<H>,
) -> impl IntoElement + use<H> {
    let theme = Theme::get(cx);
    let prefix = H::LABELS.id_prefix;
    let state = home.list_state();
    let visible: Rc<[usize]> = home.visible_documents().into();
    let selected = home.selected_index(&visible);
    let selected_bounds = Rc::new(Cell::new(None));
    let area_id = format!("{prefix}-list");
    let selector = area_id.clone();
    let area = div()
        .id(ElementId::Name(area_id.into()))
        .debug_selector(move || selector)
        .role(Role::ListBox)
        .aria_label(H::LABELS.list_aria_label)
        .track_focus(&state.focus)
        .when(selected.is_none(), |area| {
            area.focus_visible(|style| focus_ring(style, theme))
        })
        .relative()
        .size_full()
        .flex()
        .rounded(theme.border.panel_radius)
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|this, _, window, cx| window.focus(&this.list_state().focus, cx)),
        )
        .on_key_down(cx.listener(keys::on_key_down))
        .child(columns_probe(home, cx));
    let area = if visible.is_empty() {
        area.children(state.loaded.then(|| render_empty(home, cx)))
    } else {
        if state.reveal.take()
            && let Some(position) = selected
        {
            let row = position / state.columns;
            state.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        }
        let keyboard_focus = state.focus.is_focused(window) && window.last_input_was_keyboard();
        let grid = Grid {
            visible,
            columns: state.columns,
            selected,
            selected_bounds: Rc::clone(&selected_bounds),
            keyboard_focus,
            now: ZonedDateTime::now(),
        };
        area.child(render_grid(grid, home, cx)).child(
            Scrollbar::vertical(
                ElementId::Name(format!("{prefix}-scrollbar").into()),
                &state.scroll,
            )
            .overlay()
            // The scrollbar is in the padding of the page, so the cards end at the same
            // place as the toolbar.
            .right(-(theme.space.scrollbar + px(2.))),
        )
    };
    let selected_entry = selected.and(state.selected.as_deref()).map(document_entry);
    let view = cx.entity().downgrade();
    let key_view = view.clone();
    object_menu(
        ElementId::Name(format!("{prefix}-list-menu").into()),
        area,
        move |_, cx| {
            view.update(cx, |this, cx| this.empty_menu(cx))
                .unwrap_or_default()
        },
    )
    .on_keyboard(move |_, cx| {
        let items = key_view.update(cx, |this, cx| match &selected_entry {
            Some(entry) => this.row_menu(entry.clone(), cx),
            None => this.empty_menu(cx),
        });
        (selected_bounds.get(), items.unwrap_or_default())
    })
    .flex_1()
    .min_h_0()
    .w_full()
}

/// Follows the width of the cards area, and draws the page again when the number of columns
/// changes.
fn columns_probe<H: DocumentHome>(home: &H, cx: &Context<H>) -> impl IntoElement + use<H> {
    let columns = home.list_state().columns;
    let view = cx.entity().downgrade();
    bounds_probe(move |bounds: Bounds<Pixels>, cx: &mut App| {
        let next = columns_in(bounds.size.width);
        if next == columns {
            return;
        }
        let view = view.clone();
        // A change during the layout does not draw the page again.
        cx.defer(move |cx| {
            let _ = view.update(cx, |home, cx| {
                home.list_state_mut().columns = next;
                cx.notify();
            });
        });
    })
}

/// What the rows of cards need to draw.
struct Grid {
    /// The documents of the cards, as indexes in the list of the home page.
    visible: Rc<[usize]>,
    columns: usize,
    /// The position of the selected card in `visible`.
    selected: Option<usize>,
    selected_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    keyboard_focus: bool,
    now: ZonedDateTime,
}

fn render_grid<H: DocumentHome>(
    grid: Grid,
    home: &H,
    cx: &Context<H>,
) -> impl IntoElement + use<H> {
    let prefix = H::LABELS.id_prefix;
    uniform_list(
        ElementId::Name(format!("{prefix}-cards").into()),
        grid.visible.len().div_ceil(grid.columns),
        cx.processor(
            move |home: &mut H, rows: Range<usize>, _: &mut Window, cx: &mut Context<H>| {
                rows.map(|row| render_row(home, &grid, row, cx))
                    .collect::<Vec<_>>()
            },
        ),
    )
    .track_scroll(&home.list_state().scroll)
    .flex_1()
    .h_full()
    .min_w_0()
}

fn render_row<H: DocumentHome>(home: &H, grid: &Grid, row: usize, cx: &Context<H>) -> AnyElement {
    let start = row * grid.columns;
    div()
        .flex()
        .w_full()
        .h(px(CARD_HEIGHT_PX + CARD_GAP_PX))
        .pb(px(CARD_GAP_PX))
        .gap(px(CARD_GAP_PX))
        .children((start..start + grid.columns).map(|position| {
            let cell = div().flex_1().min_w_0().h_full();
            let Some(&index) = grid.visible.get(position) else {
                return cell;
            };
            let card = home.card(index, cx);
            let is_selected = grid.selected == Some(position);
            let state = CardState {
                position,
                is_cut: home.is_cut(&document_entry(&card.path)),
                is_selected,
                has_ring: is_selected && grid.keyboard_focus,
                bounds: is_selected.then(|| Rc::clone(&grid.selected_bounds)),
            };
            cell.child(render_card(home, &card, state, &grid.now, cx))
        }))
        .into_any_element()
}

/// The title and the help of a page without cards.
fn empty_text(
    labels: DocumentListLabels,
    folder: &str,
    search: &str,
    paths: &[&str],
) -> (String, String) {
    let nouns = labels.noun_plural;
    let below = join_path(folder, "");
    if paths.is_empty() {
        return (
            format!("No saved {nouns} yet"),
            labels.empty_library_help.to_owned(),
        );
    }
    if !search.is_empty() {
        let help = if folder.is_empty() {
            "Check the text, or clear the search.".to_owned()
        } else {
            "The search looks only in the open folder. Select All to search each folder.".to_owned()
        };
        return (format!("No {nouns} match \u{201c}{search}\u{201d}"), help);
    }
    if paths.iter().any(|path| path.starts_with(&below)) {
        return (
            format!("No {nouns} of this game here"),
            "Select All games to see each one.".to_owned(),
        );
    }
    (
        "This folder is empty".to_owned(),
        format!("Drag {nouns} onto the folder to move them here."),
    )
}

fn render_empty<H: DocumentHome>(home: &H, cx: &Context<H>) -> impl IntoElement + use<H> {
    let theme = Theme::get(cx);
    let prefix = H::LABELS.id_prefix;
    let state = home.list_state();
    let search = state.search.trim();
    let (title, help) = empty_text(H::LABELS, &state.folder, search, &home.document_paths());
    let clear_search = (!search.is_empty()).then(|| {
        Button::new(
            ElementId::Name(format!("{prefix}-clear-search").into()),
            "Clear search",
        )
        .icon(IconName::X)
        .on_click(cx.listener(|this, _, _, cx| this.set_search("", cx)))
    });
    div()
        .debug_selector(move || format!("{prefix}-empty"))
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(theme.space.md)
        .p(theme.space.xl)
        .text_center()
        .child(
            Icon::new(H::LABELS.icon)
                .size(px(32.))
                .color(theme.colors.text_dim),
        )
        .child(
            div()
                .font_family(theme.text.heading_family.clone())
                .font_weight(theme.text.section_weight)
                .text_size(theme.text.toast_title)
                .child(title),
        )
        .child(div().text_color(theme.colors.text_muted).child(help))
        .children(clear_search)
}

#[cfg(test)]
mod tests {
    use gpui::px;

    use super::{columns_in, empty_text};
    use crate::home::atlas::rules::ATLAS_LIST_LABELS;
    use crate::home::builds::rules::BUILDS_LIST_LABELS;

    #[test]
    fn a_narrow_page_has_one_column() {
        assert_eq!(columns_in(px(719.)), 1);
        assert_eq!(columns_in(px(720.)), 2);
        assert_eq!(columns_in(px(1080.)), 2);
    }

    #[test]
    fn the_empty_text_says_what_to_do() {
        let title = |folder: &str, search: &str, paths: &[&str]| {
            empty_text(BUILDS_LIST_LABELS, folder, search, paths).0
        };
        assert_eq!(
            empty_text(BUILDS_LIST_LABELS, "", "", &[]),
            (
                "No saved builds yet".to_owned(),
                "Paste a code above, or start a new build.".to_owned()
            )
        );
        assert_eq!(
            empty_text(ATLAS_LIST_LABELS, "", "", &[]).0,
            "No saved atlas trees yet"
        );
        assert_eq!(
            title("", "uber", &["A"]),
            "No builds match \u{201c}uber\u{201d}"
        );
        assert_eq!(title("Acts", "", &["A"]), "This folder is empty");
        assert_eq!(title("", "", &["A"]), "No builds of this game here");
    }
}
