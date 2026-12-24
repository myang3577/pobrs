//! The list of prices: a row for each item with its art, where its price comes from, and a field
//! that sets the price of the user.

use std::rc::Rc;

use gpui::{
    AnyElement, AppContext, Context, Div, Entity, IntoElement, ParentElement, Styled, Subscription,
    Window, div, prelude::*, px, uniform_list,
};
use pob_session::crafting::prices::{PriceRow, PriceSource, UserPrice};
use rubigo::{Button, IconName, NumberField, NumberFieldEvent, Scrollbar, Theme};

use super::PricesDialog;
use crate::widgets::form::muted;

/// Height of a row.
const ROW_HEIGHT: f32 = 46.;
/// Height of the list.
const LIST_HEIGHT: f32 = 370.;
/// Side of the art of a row.
const ART_SIDE: f32 = 32.;
/// Width of the field of a row.
const FIELD_WIDTH: f32 = 120.;
/// Width of the space for the button that removes the price of the user.
const RESET_WIDTH: f32 = 34.;

/// The field of an item.
pub(super) struct PriceField {
    field: Entity<NumberField>,
    _commit: Subscription,
}

/// The price as the field shows it, with four digits at most below 1,000.
fn shown_price(row: &PriceRow) -> Option<f64> {
    let (price, source) = row.price?;
    if source != PriceSource::Exchange {
        return Some(price);
    }
    format!("{price:.3e}").parse().ok()
}

impl PricesDialog {
    /// Shows the prices of the rows in their fields.
    pub(super) fn sync_fields(&mut self, cx: &mut Context<Self>) {
        for row in self.rows.iter() {
            if let Some(own) = self.fields.get(&row.base_id) {
                show_price(&own.field, row, cx);
            }
        }
    }

    /// Sets the price that the user typed. A cleared field gives the exchange price again.
    fn set_price(&self, base_id: String, amount: Option<f64>, cx: &mut Context<Self>) {
        let unit = self.prices(cx).unit;
        let without_league = self.unit;
        self.change_prices(
            move |prices| {
                prices.unit = without_league.unwrap_or(prices.unit);
                let price = amount.map(|amount| UserPrice { amount, unit });
                prices.set_user_price(&base_id, price);
            },
            cx,
        );
    }

    /// The field of `row`, made when the list first draws it.
    fn field(
        &mut self,
        row: &PriceRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<NumberField> {
        if let Some(own) = self.fields.get(&row.base_id) {
            return own.field.clone();
        }
        let field = cx.new(|cx| {
            NumberField::new(None, window, cx)
                .range(0., f64::MAX)
                .clearable()
                .compact(cx)
                .aria_label(format!("Price of {}", row.name), cx)
        });
        field.read(cx).input().clone().update(cx, |input, cx| {
            input.set_placeholder("Unknown", cx);
        });
        show_price(&field, row, cx);
        let base_id = row.base_id.clone();
        let commit = cx.subscribe(&field, move |dialog, _, event, cx| {
            let NumberFieldEvent::Commit(amount) = *event;
            dialog.set_price(base_id.clone(), amount, cx);
        });
        let own = PriceField {
            field: field.clone(),
            _commit: commit,
        };
        self.fields.insert(row.base_id.clone(), own);
        field
    }

    pub(super) fn render_rows(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let frame = div()
            .relative()
            .flex_none()
            .h(px(LIST_HEIGHT))
            .overflow_hidden()
            .bg(theme.colors.background)
            .border(theme.border.width)
            .border_color(theme.colors.hairline)
            .rounded(theme.border.radius);
        if self.rows.is_empty() {
            let text = if self.items.is_none() {
                "Loading the items…"
            } else {
                "No item matches the search."
            };
            return frame.p(px(12.)).child(muted(text, cx));
        }
        let rows = Rc::clone(&self.rows);
        let dialog = cx.entity().downgrade();
        let count = rows.len();
        let list = uniform_list("craft-prices-rows", count, move |range, window, cx| {
            let drawn = dialog.update(cx, |dialog, cx| {
                let row = |at: usize| dialog.render_row(at, &rows[at], window, cx);
                range.map(row).collect::<Vec<_>>()
            });
            drawn.unwrap_or_default()
        });
        frame
            .child(list.track_scroll(&self.scroll).size_full())
            .child(
                Scrollbar::vertical("craft-prices-y", &self.scroll)
                    .overlay()
                    .auto_hide(),
            )
    }

    fn render_row(
        &mut self,
        at: usize,
        row: &PriceRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let art = self.state.read(cx).art();
        let base_id = Some(row.base_id.as_str());
        let art = art.draw(base_id, ART_SIDE, IconName::Gem, window, cx);
        let field = self.field(row, window, cx);
        let source = row.price.map(|(_, source)| source);
        let detail = match source {
            Some(PriceSource::User) => "Your price",
            Some(PriceSource::Exchange) => "Currency exchange",
            Some(PriceSource::Unit) => "The unit of the prices",
            None => "No price",
        };
        let theme = Theme::get(cx);
        let small = theme.text.small;
        let reset = (source == Some(PriceSource::User)).then(|| {
            let base_id = row.base_id.clone();
            Button::new(format!("craft-price-reset-{at}"), "Remove your price")
                .icon_only(IconName::RotateCcw)
                .compact()
                .on_click(cx.listener(move |dialog, _, _, cx| {
                    dialog.set_price(base_id.clone(), None, cx);
                }))
        });
        div()
            .h(px(ROW_HEIGHT))
            .w_full()
            .flex()
            .items_center()
            .gap(px(10.))
            .pl(px(10.))
            .pr(px(14.))
            .child(art)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(row.name.clone()))
                    .child(muted(detail, cx).text_size(small)),
            )
            .child(div().flex_none().w(px(RESET_WIDTH)).children(reset))
            .child(
                div()
                    .debug_selector(move || format!("craft-price-{at}"))
                    .flex_none()
                    .w(px(FIELD_WIDTH))
                    .child(field),
            )
            .into_any_element()
    }
}

fn show_price(field: &Entity<NumberField>, row: &PriceRow, cx: &mut Context<PricesDialog>) {
    let is_unit = matches!(row.price, Some((_, PriceSource::Unit)));
    field.update(cx, |field, cx| {
        field.set_value(shown_price(row), cx);
        field.set_disabled(is_unit, cx);
    });
}
