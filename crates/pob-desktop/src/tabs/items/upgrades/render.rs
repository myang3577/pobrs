//! Drawing of the upgrades. The list can have some thousand items, so it draws only the rows near
//! the part of the panel that shows.

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, ParentElement, Render, ScrollHandle,
    SharedString, Styled, Window, div, prelude::*, px,
};
use pob_session::views::items::database::DatabaseKind;
use pob_session::views::items::database::upgrades::{HIT_POOL_STAT, UpgradeSource};
use rubigo::{Button, IconName, Theme};

use super::filters::{SlotFilter, UpgradeSort, stat_label};
use super::{ListState, UpgradeBrowser, UpgradeRow};
use crate::widgets::breakdown::bounds_probe;
use crate::widgets::colors;

/// Height of a row.
pub(super) const ROW_HEIGHT: f32 = 58.;
/// Width of the drop-down of the sources.
const SOURCE_WIDTH: f32 = 146.;
/// Least width of the search, the source, and the filters in one row.
const CONTROLS_MIN_WIDTH: f32 = 310.;
/// Rows drawn beyond the edges of the panel.
const OVERSCAN: usize = 4;

/// Where the list is in the panel that scrolls it.
#[derive(Default)]
pub(super) struct ListArea {
    pub(super) scroll: ScrollHandle,
    /// Top of the heading in the content of the panel.
    heading: Rc<Cell<f32>>,
    /// Top of the first row in the content of the panel.
    first_row: Rc<Cell<f32>>,
    /// The rows of the last frame.
    pub(super) drawn: Range<usize>,
}

impl ListArea {
    /// An element that measures the top of its parent in the content of the panel.
    fn probe(&self, top: &Rc<Cell<f32>>) -> impl IntoElement + use<> {
        let (scroll, top) = (self.scroll.clone(), Rc::clone(top));
        bounds_probe(move |bounds, _| {
            let content_top = scroll.bounds().top() + scroll.offset().y;
            top.set(f32::from(bounds.top() - content_top));
        })
    }

    /// Scrolls back to the heading when the panel shows only later rows.
    pub(super) fn scroll_to_first(&self) {
        let mut offset = self.scroll.offset();
        let top = px(-self.heading.get());
        if offset.y < top {
            offset.y = top;
            self.scroll.set_offset(offset);
        }
    }

    /// Scrolls to the heading.
    pub(super) fn scroll_to_heading(&self) {
        let mut offset = self.scroll.offset();
        offset.y = px(-self.heading.get());
        self.scroll.set_offset(offset);
    }

    /// The rows of a list of `count` that the panel shows, with some rows beyond its edges.
    fn visible(&self, count: usize, window: &Window) -> Range<usize> {
        let measured = f32::from(self.scroll.bounds().size.height);
        // The first frame draws before the panel has a size.
        let height = if measured > 0. {
            measured
        } else {
            f32::from(window.viewport_size().height)
        };
        // The offset can be beyond the end of a list that became shorter until the list paints.
        let end = (rows_height(count) - height).max(0.);
        let top = -f32::from(self.scroll.offset().y) - self.first_row.get();
        let bottom = top + height;
        let top = top.clamp(0., end);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "Row positions are small non-negative counts."
        )]
        let (first, last) = (
            (top / ROW_HEIGHT).floor() as usize,
            (bottom.max(top + ROW_HEIGHT) / ROW_HEIGHT).ceil() as usize,
        );
        first.saturating_sub(OVERSCAN)..(last + OVERSCAN).min(count)
    }
}

/// The height of `count` rows.
pub(super) fn rows_height(count: usize) -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "Row counts are small.")]
    let count = count as f32;
    count * ROW_HEIGHT
}

fn muted(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_color(Theme::get(cx).colors.text_muted)
        .child(text.into())
}

impl UpgradeBrowser {
    /// Why the list has no items of a database, and whether that is an error.
    fn notice(&self) -> Option<(String, bool)> {
        if !self.loaded {
            return Some(("The game data is not loaded.".to_owned(), false));
        }
        let kinds = self.sources().filter_map(|source| match source {
            UpgradeSource::Database(kind) => Some(kind),
            _ => None,
        });
        let mut loading = false;
        for kind in kinds.collect::<Vec<DatabaseKind>>() {
            match self.databases.get(&kind) {
                Some(ListState::Failed(error)) => {
                    let name = UpgradeSource::Database(kind).label();
                    return Some((format!("Could not load {name}: {error}"), true));
                }
                Some(ListState::Ready(_)) => {}
                Some(ListState::Loading) | None => loading = true,
            }
        }
        if loading {
            return Some(("Loading items…".to_owned(), false));
        }
        if let Some(error) = &self.ranking.error {
            return Some((format!("Could not calculate the changes: {error}"), true));
        }
        let text = if self.trade_items.is_empty() && self.filters.from == UpgradeSource::Trade {
            "Find on trade lists the items for sale here."
        } else {
            "No items match."
        };
        self.rows.is_empty().then(|| (text.to_owned(), false))
    }

    /// The heading, the search, the source, and the filters.
    fn render_toolbar(&self, cx: &mut Context<Self>) -> Div {
        let title = match (&self.filters.slot, &self.place) {
            (SlotFilter::Selected, Some(place)) if place.named => {
                format!("Replace {} with", place.name)
            }
            (SlotFilter::Selected, _) => "Replace with".to_owned(),
            (SlotFilter::Any, _) => "Items for every slot".to_owned(),
            (SlotFilter::Named(slot), _) => format!("Items for {slot}"),
        };
        let active = self.filters.active();
        let label = if active == 0 {
            "Sort and filter".to_owned()
        } else {
            format!("Sort and filter ({active} on)")
        };
        let toggle = Button::new("upgrade-filters", label)
            .icon_only(IconName::SlidersHorizontal)
            .pressed(self.controls.open || active > 0)
            .on_click(cx.listener(|this, _, _, cx| {
                this.controls.open = !this.controls.open;
                cx.notify();
            }));
        div()
            .flex()
            .flex_col()
            .gap(px(9.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_none()
                            .whitespace_nowrap()
                            .text_size(Theme::get(cx).text.heading)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .min_w(px(CONTROLS_MIN_WIDTH))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .debug_selector(|| "upgrade-search".to_owned())
                                    .child(self.controls.search.clone()),
                            )
                            .child(
                                self.controls
                                    .from
                                    .tagged(cx)
                                    .w(px(SOURCE_WIDTH))
                                    .flex_none(),
                            )
                            .child(toggle),
                    ),
            )
            .children(self.controls.open.then(|| self.render_filters(cx)))
    }

    fn render_filters(&self, cx: &mut Context<Self>) -> Div {
        let c = &self.controls;
        let sort = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(muted("Sort by", cx).flex_none())
            .child(c.sort.tagged(cx).flex_1().min_w_0());
        let cells = [
            sort,
            c.slot.tagged(cx),
            c.item_type.tagged(cx),
            c.league.tagged(cx),
            c.requirement.tagged(cx),
            c.source.tagged(cx),
            c.mode.tagged(cx),
        ];
        let clear = Button::new("upgrade-filters-clear", "Clear filters")
            .icon(IconName::X)
            .disabled(self.filters.active() == 0)
            .on_click(cx.listener(|this, _, _, cx| {
                this.filters.clear();
                this.on_filter_change(cx);
            }));
        div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .children(
                cells
                    .into_iter()
                    .map(|cell| cell.flex_1().flex_basis(px(180.)).min_w(px(150.))),
            )
            .child(clear)
    }

    /// The order of the list, or the progress of its calculation, and the names of the columns of
    /// the changes.
    fn render_columns(&self, cx: &App) -> Div {
        let order = match (self.progress(), &self.filters.sort) {
            (Some((known, all)), _) => format!("Calculated {known} of {all}"),
            (None, UpgradeSort::Stat(_)) => "Best first".to_owned(),
            (None, UpgradeSort::Name) => "By name".to_owned(),
        };
        let theme = Theme::get(cx);
        let columns = self.columns().into_iter().map(|(_, stat)| {
            div()
                .w(px(self.column_width()))
                .flex_none()
                .text_right()
                .truncate()
                .child(stat_label(self.game, stat))
        });
        div()
            .flex()
            .pl(px(super::row::ROW_PADDING))
            .pr(px(self.button_width()
                + super::row::ROW_PADDING
                + super::row::ROW_GAP))
            .text_size(theme.text.small)
            .text_color(theme.colors.text_muted)
            .child(div().flex_1().min_w_0().truncate().child(order))
            .children(columns.collect::<Vec<_>>())
    }

    /// The columns that show, with the index of each stat. A narrow list with a third stat has no
    /// hit pool.
    pub(super) fn columns(&self) -> Vec<(usize, &str)> {
        let stats = self.ranking.stats();
        let drop_hit_pool = self.compact && stats.len() > 2;
        stats
            .iter()
            .map(String::as_str)
            .enumerate()
            .filter(|(_, stat)| !(drop_hit_pool && *stat == HIT_POOL_STAT))
            .collect()
    }

    /// Keeps a focus target for each drawn row: a focused row shows its item like a hovered row.
    fn sync_row_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows: Vec<UpgradeRow> = self
            .rows
            .get(self.area.drawn.clone())
            .unwrap_or_default()
            .to_vec();
        self.row_focus
            .sync(rows, window, cx, |this, row, focused, bounds, cx| {
                this.hover_row(*row, bounds, focused, None, cx);
            });
    }

    fn render_list(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let best = self.best();
        let rows: Vec<AnyElement> = self
            .area
            .drawn
            .clone()
            .filter_map(|at| {
                let row = *self.rows.get(at)?;
                Some(self.render_row(at, row, best == Some(at), window, cx))
            })
            .collect();
        div()
            .debug_selector(|| "upgrade-list".to_owned())
            .relative()
            .h(px(rows_height(self.rows.len())))
            .child(self.area.probe(&self.area.first_row))
            .children(rows)
    }
}

impl Render for UpgradeBrowser {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.area.drawn = self.area.visible(self.rows.len(), window);
        self.rank_drawn(cx);
        self.sync_row_focus(window, cx);
        self.sync_hover_lock(window, cx);
        let notice = self.notice().map(|(text, failed)| {
            let text = muted(text, cx);
            if failed {
                text.text_color(colors::danger())
            } else {
                text
            }
        });
        div()
            .id("upgrades")
            .relative()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(self.area.probe(&self.area.heading))
            .child(self.render_toolbar(cx))
            .children(notice)
            .when(!self.rows.is_empty(), |el| {
                el.child(self.render_columns(cx))
                    .child(self.render_list(window, cx))
            })
            .children(self.render_card(window, cx))
    }
}
