//! The Buy Similar dialog: a search of the trade site for items like one item, which opens in
//! the browser (`CompareBuySimilar.lua`). The search needs no login.

use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render,
    SharedString, Styled, Subscription, Task, Window, div, prelude::*, px,
};
use pob_core::Game;
use pob_session::import::trade::{SimilarChoices, SimilarItem, SimilarRange};
use pob_trade::query_page_url;
use rubigo::{Button, Checkbox, NumberField, Theme};

use super::site_controls::{SiteChanged, SiteControls};
use super::{TradeDialogClosed, open_trade_page, tagged, trade_modal, unique_color};
use crate::session::SessionController;
use crate::widgets::colors;

/// Width of the dialog.
const DIALOG_WIDTH: f32 = 700.;
/// Width of a number field.
const FIELD_WIDTH: f32 = 74.;

/// A filter row with a check box and the lowest and highest value.
struct RangeRow {
    on: bool,
    min: Entity<NumberField>,
    max: Entity<NumberField>,
}

impl RangeRow {
    fn new(range: &SimilarRange, window: &mut Window, cx: &mut App) -> Self {
        let field = |value: Option<f64>, label: &'static str, window: &mut Window, cx: &mut App| {
            cx.new(|cx| {
                NumberField::new(value, window, cx)
                    .clearable()
                    .aria_label(label, cx)
            })
        };
        Self {
            on: range.on,
            min: field(range.min, "Min", window, cx),
            max: field(range.max, "Max", window, cx),
        }
    }

    fn range(&self, cx: &App) -> SimilarRange {
        SimilarRange {
            on: self.on,
            min: self.min.read(cx).value(),
            max: self.max.read(cx).value(),
        }
    }
}

/// The filters of a loaded item.
struct Filters {
    item: SimilarItem,
    item_level: RangeRow,
    defences: Vec<RangeRow>,
    mods: Vec<RangeRow>,
    base_type: bool,
}

/// The Buy Similar dialog of one item.
pub(crate) struct BuySimilarDialog {
    site: Entity<SiteControls>,
    filters: Option<Result<Filters, String>>,
    _load: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<TradeDialogClosed> for BuySimilarDialog {}

impl BuySimilarDialog {
    /// The dialog of the item `raw` in `slot`, or in the slot of its base.
    pub(crate) fn new(
        session: &Entity<SessionController>,
        raw: String,
        slot: Option<String>,
        game: Game,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let site = cx.new(|cx| SiteControls::new(game, cx));
        let query = session.read(cx).query(
            move |session| session.similar_item(&raw, slot.as_deref()),
            cx,
        );
        let load = cx.spawn_in(window, async move |this, cx| {
            let result = query.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.filters = Some(
                    result
                        .map(|item| Self::filters(item, window, cx))
                        .map_err(|error| error.to_string()),
                );
                cx.notify();
            });
        });
        let subscriptions = vec![cx.subscribe(&site, |_, _, _: &SiteChanged, cx| cx.notify())];
        Self {
            site,
            filters: None,
            _load: load,
            _subscriptions: subscriptions,
        }
    }

    fn filters(item: SimilarItem, window: &mut Window, cx: &mut App) -> Filters {
        let choices = item.choices();
        let rows = |ranges: &[SimilarRange], window: &mut Window, cx: &mut App| -> Vec<RangeRow> {
            ranges
                .iter()
                .map(|range| RangeRow::new(range, window, cx))
                .collect()
        };
        Filters {
            item_level: RangeRow::new(&choices.item_level, window, cx),
            defences: rows(&choices.defences, window, cx),
            mods: rows(&choices.mods, window, cx),
            base_type: choices.base_type,
            item,
        }
    }

    /// The address of the search with the current choices.
    fn url(&self, cx: &mut App) -> Option<String> {
        let Some(Ok(filters)) = &self.filters else {
            return None;
        };
        let realm = self.site.read(cx).realm(cx);
        let status = SiteControls::status(cx);
        let league = SiteControls::league_of(&self.site, cx);
        let choices = SimilarChoices {
            status,
            base_type: filters.base_type,
            item_level: filters.item_level.range(cx),
            defences: filters.defences.iter().map(|row| row.range(cx)).collect(),
            mods: filters.mods.iter().map(|row| row.range(cx)).collect(),
        };
        Some(query_page_url(
            realm,
            &league,
            &filters.item.query(&choices),
        ))
    }
}

/// The two number fields of a range.
fn range_fields(row: &RangeRow) -> impl IntoElement {
    let field = |entity: &Entity<NumberField>| div().w(px(FIELD_WIDTH)).child(entity.clone());
    div()
        .flex()
        .gap(px(6.))
        .child(field(&row.min))
        .child(field(&row.max))
}

impl BuySimilarDialog {
    /// A row of a check box, `label`, and the fields of `row` when `ranged`.
    fn check_row(
        id: SharedString,
        label: AnyElement,
        (row, ranged): (&RangeRow, bool),
        enabled: bool,
        set: impl Fn(&mut Filters, bool) + 'static,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let dialog = cx.weak_entity();
        let check =
            Checkbox::new(id, "", row.on)
                .disabled(!enabled)
                .on_change(move |checked, _, cx| {
                    let checked = *checked;
                    let _ = dialog.update(cx, |dialog, cx| {
                        if let Some(Ok(filters)) = &mut dialog.filters {
                            set(filters, checked);
                        }
                        cx.notify();
                    });
                });
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_w_0()
                    .child(check)
                    .child(label),
            )
            .when(ranged, |el| el.child(range_fields(row)))
    }

    fn render_filters(filters: &Filters, cx: &Context<Self>) -> Vec<AnyElement> {
        let theme = Theme::get(cx);
        let mut rows: Vec<AnyElement> = Vec::new();
        let item = &filters.item;
        if let Some(name) = &item.unique {
            rows.push(
                div()
                    .text_color(unique_color())
                    .child(name.clone())
                    .into_any_element(),
            );
        } else {
            let category = item
                .category
                .as_ref()
                .map_or("Item", |category| category.label.as_str());
            rows.push(
                div()
                    .child(format!("Category: {category}"))
                    .into_any_element(),
            );
            if let Some(base_type) = &item.base_type {
                let dialog = cx.weak_entity();
                let base = Checkbox::new(
                    "similar-base",
                    format!("Use specific base: {base_type}"),
                    filters.base_type,
                )
                .on_change(move |checked, _, cx| {
                    let checked = *checked;
                    let _ = dialog.update(cx, |dialog, cx| {
                        if let Some(Ok(filters)) = &mut dialog.filters {
                            filters.base_type = checked;
                        }
                        cx.notify();
                    });
                });
                rows.push(div().child(base).into_any_element());
            }
            rows.push(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child("Item level:")
                    .child(range_fields(&filters.item_level))
                    .into_any_element(),
            );
            for (index, (defence, row)) in item.defences.iter().zip(&filters.defences).enumerate() {
                let label = div().child(defence.label.clone()).into_any_element();
                let set = move |filters: &mut Filters, on| filters.defences[index].on = on;
                let id = SharedString::from(format!("similar-defence-{index}"));
                let row = Self::check_row(id, label, (row, true), true, set, cx);
                rows.push(row.into_any_element());
            }
        }
        let mut kind = None;
        for (index, (entry, row)) in item.mods.iter().zip(&filters.mods).enumerate() {
            if kind.is_some_and(|kind| kind != entry.kind) {
                rows.push(div().h(px(8.)).into_any_element());
            }
            kind = Some(entry.kind);
            let searchable = entry.searchable();
            let label = div()
                .flex()
                .flex_col()
                .min_w_0()
                .when(!searchable, |label| {
                    label.text_color(theme.colors.text_muted)
                })
                .children(entry.lines.iter().map(|line| div().child(line.clone())))
                .into_any_element();
            let set = move |filters: &mut Filters, on| filters.mods[index].on = on;
            let id = SharedString::from(format!("similar-mod-{index}"));
            let ranged = searchable && entry.has_range();
            let check = Self::check_row(id, label, (row, ranged), searchable, set, cx);
            rows.push(check.into_any_element());
        }
        rows
    }
}

impl Render for BuySimilarDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let title = match &self.filters {
            Some(Ok(filters)) => format!("Buy Similar: {}", filters.item.title),
            _ => "Buy Similar".to_owned(),
        };
        let body: Vec<AnyElement> = match &self.filters {
            None => vec![
                div()
                    .text_color(theme.colors.text_muted)
                    .child("Loading…")
                    .into_any_element(),
            ],
            Some(Err(error)) => vec![
                div()
                    .text_color(colors::danger())
                    .child(error.clone())
                    .into_any_element(),
            ],
            Some(Ok(filters)) => Self::render_filters(filters, cx),
        };
        let can_open = matches!(self.filters, Some(Ok(_)));
        let dialog = cx.weak_entity();
        trade_modal(("buy-similar", title), DIALOG_WIDTH, &self.site, cx)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .text_size(theme.text.compact)
                    .children(body),
            )
            .footer(
                div().flex().justify_end().gap(px(8.)).child(tagged(
                    "buy-similar-open".to_owned(),
                    Button::new("buy-similar-open", "Open on trade site")
                        .primary()
                        .tooltip("Open this search in your browser and copy its URL.")
                        .disabled(!can_open)
                        .on_click(move |_, _, cx| {
                            let url = dialog
                                .update(cx, |dialog, cx| dialog.url(cx))
                                .ok()
                                .flatten();
                            if let Some(url) = url {
                                open_trade_page(url, cx);
                            }
                        }),
                )),
            )
    }
}
