//! The list of the entries. Base items show under the title of their group.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{AnyElement, App, Context, Entity, FontWeight, Window, div, prelude::*, px};
use pob_format::localize_number;
use rubigo::{List, Theme};

use super::DatabasePage;
use super::catalog::Row;
use super::render::row_content;
use crate::widgets::form::muted;

/// The height of a row of the list.
const ROW_HEIGHT_PX: f32 = 44.;

/// A row of the list.
#[derive(Debug, Clone)]
pub(super) enum ListRow {
    /// The title of a group and the number of its entries that show. Nothing selects it.
    Title(String, usize),
    Entry(Arc<Row>),
}

impl ListRow {
    /// The key of the entry. `None` for a title.
    pub(super) fn key(&self) -> Option<&str> {
        match self {
            Self::Title(..) => None,
            Self::Entry(row) => Some(&row.entry.key),
        }
    }
}

/// `entries` with a title above each group. The groups come in the order of their first entry, so
/// the best match of a search stays first. The entries of a group keep their order.
pub(super) fn grouped(entries: Vec<Arc<Row>>) -> Vec<ListRow> {
    let mut groups: Vec<(Option<String>, Vec<Arc<Row>>)> = Vec::new();
    for row in entries {
        let group = &row.entry.group;
        match groups.iter_mut().find(|(title, _)| title == group) {
            Some((_, rows)) => rows.push(row),
            None => groups.push((group.clone(), vec![row])),
        }
    }
    groups
        .into_iter()
        .flat_map(|(title, rows)| {
            let title = title.map(|title| ListRow::Title(title, rows.len()));
            title
                .into_iter()
                .chain(rows.into_iter().map(ListRow::Entry))
        })
        .collect()
}

/// The list that shows `rows`.
pub(super) fn new_list(
    rows: &Rc<RefCell<Vec<ListRow>>>,
    cx: &mut Context<DatabasePage>,
) -> Entity<List> {
    let (rows, titles) = (Rc::clone(rows), Rc::clone(rows));
    cx.new(|cx| {
        List::new(
            "database-list",
            0,
            move |index, _, window, cx| {
                let row = rows.borrow().get(index).cloned();
                render_row(index, row, window, cx)
            },
            cx,
        )
        .row_height(px(ROW_HEIGHT_PX))
        .header_rows(move |index, _| matches!(titles.borrow().get(index), Some(ListRow::Title(..))))
        .aria_label("Entries")
        .empty_text("Nothing matches your search.")
    })
}

fn render_row(index: usize, row: Option<ListRow>, window: &Window, cx: &mut App) -> AnyElement {
    match row {
        Some(ListRow::Title(title, count)) => render_title(index, title, count, cx),
        Some(ListRow::Entry(row)) => row_content(&row, window, cx)
            .debug_selector(move || format!("database-row-{index}"))
            .into_any_element(),
        None => div().into_any_element(),
    }
}

fn render_title(index: usize, title: String, count: usize, cx: &App) -> AnyElement {
    let theme = Theme::get(cx);
    div()
        .debug_selector(move || format!("database-title-{index}"))
        .flex()
        .items_end()
        .gap(theme.space.sm)
        .size_full()
        .pb(theme.space.xs)
        .text_size(theme.text.small)
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(muted(localize_number(&count.to_string()), cx).flex_none())
        .into_any_element()
}
