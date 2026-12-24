//! The elements of the Calcs cells that open their breakdown in a [`BreakdownPopup`].

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Div, Entity, Hsla, Pixels, SharedString, Stateful, Window, div,
    prelude::*, rgb,
};
use pob_format::search::SearchQuery;
use pob_session::views::calcs_tab::label_matches_search;
use rubigo::{FocusableRow, Theme};

use super::popup::BreakdownPopup;
use crate::widgets::breakdown::bounds_probe;
use crate::widgets::context_menu::{object_menu, stat_menu};
use crate::widgets::form::toggle_button::ToggleButton;

/// Text color of `label`: yellow when `search` finds it, else `color`.
pub(super) fn label_color(label: &str, search: &SearchQuery, color: Hsla) -> Hsla {
    if label_matches_search(label, search) {
        rgb(0xff_e0_66).into()
    } else {
        color
    }
}

/// The element of `content` that previews the breakdown of `cell` while the pointer is on it,
/// and its window bounds.
fn hover_target(
    element_id: SharedString,
    cell: &str,
    content: impl IntoElement,
    popup: &Entity<BreakdownPopup>,
) -> (Stateful<Div>, Rc<Cell<Bounds<Pixels>>>) {
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let (probe, hover_bounds) = (Rc::clone(&bounds), Rc::clone(&bounds));
    let (cell, popup) = (cell.to_owned(), popup.clone());
    let selector = element_id.to_string();
    let target = div()
        .id(element_id)
        .debug_selector(|| selector)
        .relative()
        .child(content)
        .child(bounds_probe(move |area, _| probe.set(area)))
        .on_hover(move |hovered, window, cx| {
            let bounds = hover_bounds.get();
            popup.update(cx, |popup, cx| {
                popup.on_hover(&cell, *hovered, bounds, Some(window), cx);
            });
        });
    (target, bounds)
}

/// A cell value that opens the breakdown of `cell`: hover previews it, and a click, Enter, or Space
/// pins it. Assistive technology reads the cell as pressed while it is pinned. Its menu shows the
/// breakdown and copies `value`.
pub(super) fn breakdown_button(
    element_id: SharedString,
    cell: &str,
    content: impl IntoElement,
    value: String,
    popup: &Entity<BreakdownPopup>,
    cx: &App,
) -> AnyElement {
    let pinned = popup.read(cx).pinned() == Some(cell);
    let menu_id = SharedString::from(format!("{element_id}-menu"));
    let (target, bounds) = hover_target(element_id, cell, content, popup);
    let (cell, popup) = (cell.to_owned(), popup.clone());
    let (menu_cell, menu_popup, menu_bounds) = (cell.clone(), popup.clone(), Rc::clone(&bounds));
    let button = target
        .toggle_button(pinned)
        .focusable_row(Theme::get(cx))
        .cursor_pointer()
        .on_click(move |_, window, cx| {
            popup.update(cx, |popup, cx| {
                popup.on_click(&cell, bounds.get(), window, cx);
            });
        });
    object_menu(menu_id, button, move |_, _| {
        let (cell, popup, bounds) = (menu_cell.clone(), menu_popup.clone(), menu_bounds.clone());
        let show = move |window: &mut Window, cx: &mut App| {
            popup.update(cx, |popup, cx| {
                if popup.pinned() != Some(cell.as_str()) {
                    popup.on_click(&cell, bounds.get(), window, cx);
                }
            });
        };
        stat_menu(Some(show), &value)
    })
    .into_any_element()
}

/// A text that previews the breakdown of `cell` while the pointer is on it.
pub(crate) fn hover_breakdown(
    element_id: SharedString,
    cell: &str,
    content: impl IntoElement,
    popup: &Entity<BreakdownPopup>,
) -> AnyElement {
    hover_target(element_id, cell, content, popup)
        .0
        .into_any_element()
}

/// The green inset outline of a cell whose breakdown is open.
pub(crate) fn active_outline(active: bool) -> Option<Div> {
    active.then(|| {
        div()
            .absolute()
            .inset_0()
            .border_1()
            .border_color(rgb(0x40_ff_40))
    })
}
