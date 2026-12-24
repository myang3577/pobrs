//! The rows, the preview of the chosen listing, and the total price of the trade search.

use std::collections::BTreeMap;

use gpui::{
    AnyElement, App, ClipboardItem, Context, IntoElement, ParentElement, Render, SharedString,
    Styled, Window, div, prelude::*, px,
};
use pob_build::trade::{TradeTarget, score_percent};
use pob_trade::{listing_page_query, query_page_url};
use rubigo::{Button, Theme};

use super::{RowState, Stage, TradeSearchDialog, price_text};
use crate::dialogs::trade::{
    TradeDialogClosed, open_trade_page, tagged, trade_modal, unique_color,
};
use crate::tabs::tree::toolbar::power_stats::item_sort_stats;
use crate::widgets::colors;
use crate::widgets::item_card::ItemCardView;

/// Width of the dialog.
const DIALOG_WIDTH: f32 = 1180.;
/// Width of the label of a row.
const LABEL_WIDTH: f32 = 150.;
/// Width of the preview of the chosen listing.
const PREVIEW_WIDTH: f32 = 380.;

impl TradeSearchDialog {
    /// Adds the chosen listing of row `index` to the build and equips it.
    fn equip(&mut self, index: usize, cx: &mut Context<Self>) {
        let state = &self.rows[index];
        let Some((_, rating)) = state.results.as_ref().and_then(|results| results.chosen()) else {
            return;
        };
        let (text, target) = (rating.item_text.clone(), state.row.target.clone());
        self.session.update(cx, |session, cx| {
            session.run_edit(move |session| session.add_trade_item(&text, &target), cx);
        });
    }

    /// Copies the whisper of the chosen listing of row `index`, or opens the listing on the
    /// trade site when it has none to copy.
    fn buy(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(results) = &self.rows[index].results else {
            return;
        };
        let Some((listing, _)) = results.chosen() else {
            return;
        };
        if let Some(whisper) = listing.whisper_to_copy() {
            cx.write_to_clipboard(ClipboardItem::new_string(whisper.to_owned()));
            self.rows[index].notice = Some("Whisper copied to clipboard.".to_owned());
            cx.notify();
            return;
        }
        let query = listing_page_query(&results.body, listing);
        open_trade_page(query_page_url(results.realm, &results.league, &query), cx);
    }

    fn render_row(index: usize, state: &RowState, cx: &Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let running = state.stage != Stage::Idle;
        let chosen = state.results.as_ref().and_then(|results| results.chosen());
        let dialog = cx.weak_entity();
        let find = Button::new(("trade-find", index), "Find best")
            .disabled(running)
            .tooltip("Weights candidate mods for this slot, searches the trade site, and scores each listing against your build.")
            .on_click(move |_, _, cx| {
                let _ = dialog.update(cx, |dialog, cx| dialog.find_best(index, cx));
            });
        let dialog = cx.weak_entity();
        let equip = Button::new(("trade-equip", index), "Equip")
            .disabled(chosen.is_none())
            .tooltip("Add this item to your build and equip it (can be undone).")
            .on_click(move |_, _, cx| {
                let _ = dialog.update(cx, |dialog, cx| dialog.equip(index, cx));
            });
        let buy_label = match chosen {
            Some((listing, _)) if listing.whisper_to_copy().is_some() => {
                format!("Whisper for {}", price_text(listing))
            }
            Some((listing, _)) => format!("Open for {}", price_text(listing)),
            None => "Buy".to_owned(),
        };
        let dialog = cx.weak_entity();
        let buy = Button::new(("trade-buy", index), buy_label)
            .disabled(chosen.is_none())
            .on_click(move |_, _, cx| {
                let _ = dialog.update(cx, |dialog, cx| dialog.buy(index, cx));
            });
        let page = state.page.clone();
        let open = Button::new(("trade-page", index), "Open search")
            .disabled(page.is_none())
            .tooltip("Open this search on the trade site and copy its URL.")
            .on_click(move |_, _, cx| {
                if let Some(page) = &page {
                    open_trade_page(page.clone(), cx);
                }
            });
        let notice = state
            .stage
            .label()
            .map(str::to_owned)
            .or_else(|| state.notice.clone());
        let unique = matches!(state.row.target, TradeTarget::Unique(_));
        let key = state
            .row
            .label
            .to_lowercase()
            .replace([' ', '\'', '#'], "-");
        let tag = |name: &str, element: Button| tagged(format!("trade-{name}-{key}"), element);
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(LABEL_WIDTH))
                            .flex_none()
                            .when(unique, |label| label.text_color(unique_color()))
                            .child(format!("{}:", state.row.label)),
                    )
                    .child(tag("find", find))
                    .child(div().flex_1().min_w_0().child(state.select.clone()))
                    .child(tag("equip", equip))
                    .child(tag("buy", buy))
                    .child(tag("page", open)),
            )
            .children(notice.map(|notice| {
                div()
                    .pl(px(LABEL_WIDTH + 8.))
                    .text_size(theme.text.compact)
                    .text_color(theme.colors.text_muted)
                    .child(notice)
            }))
            .into_any_element()
    }

    /// The card and the score of the chosen listing of the focused row.
    fn render_preview(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let state = &self.rows[self.focused?];
        let (listing, rating) = state.results.as_ref()?.chosen()?;
        let theme = Theme::get(cx);
        let power_stats = item_sort_stats(self.game);
        let lines = rating.changes.iter().map(|change| {
            let label = power_stats
                .iter()
                .find(|(_, stat)| *stat == change.stat)
                .map_or(change.stat.as_str(), |(label, _)| label);
            let color = if change.percent >= 0.0 {
                colors::ok()
            } else {
                colors::danger()
            };
            div().text_color(color).child(format!(
                "{label}: {:+.1}% (weight {:.2})",
                change.percent, change.weight
            ))
        });
        let overall = score_percent(&rating.changes).map(|score| format!("Overall: {score:+.1}%"));
        let card = ItemCardView::new(rating.item_text.clone(), None).id("trade-preview-card");
        Some(
            div()
                .w(px(PREVIEW_WIDTH))
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(4.))
                .text_size(theme.text.compact)
                .child(card)
                .child("Score:")
                .children(lines)
                .children(overall)
                .child(format!("Price: {}", price_text(listing)))
                .child(format!("Seller: {}", listing.seller))
                .into_any_element(),
        )
    }

    /// The sum of the prices of the chosen listings, by currency.
    fn total_price(&self) -> Option<String> {
        let mut totals: BTreeMap<&str, f64> = BTreeMap::new();
        for results in self.rows.iter().filter_map(|row| row.results.as_ref()) {
            let Some(price) = results
                .chosen()
                .and_then(|(listing, _)| listing.price.as_ref())
            else {
                continue;
            };
            *totals.entry(price.currency.as_str()).or_insert(0.0) += price.amount;
        }
        let parts: Vec<String> = totals
            .into_iter()
            .map(|(currency, amount)| {
                format!(
                    "{} {currency}",
                    pob_format::localize_number(&amount.to_string())
                )
            })
            .collect();
        (!parts.is_empty()).then(|| format!("Total price: {}", parts.join(", ")))
    }
}

/// A heading of the rows of the unique items.
fn other_trades(cx: &App) -> impl IntoElement {
    let theme = Theme::get(cx);
    div()
        .mt(px(6.))
        .text_color(theme.colors.text_muted)
        .child(SharedString::from("Other trades:"))
}

impl Render for TradeSearchDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut uniques = false;
        for (index, state) in self.rows.iter().enumerate() {
            if !uniques && matches!(state.row.target, TradeTarget::Unique(_)) {
                uniques = true;
                rows.push(other_trades(cx).into_any_element());
            }
            rows.push(Self::render_row(index, state, cx));
        }
        let done = cx.weak_entity();
        trade_modal(
            ("trade-search", "Trade for these items"),
            DIALOG_WIDTH,
            &self.site,
            cx,
        )
        .child(self.render_controls(cx))
        .children(
            self.notice
                .clone()
                .map(|notice| div().text_color(colors::warn()).child(notice)),
        )
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(12.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .children(rows),
                )
                .children(self.render_preview(cx)),
        )
        .footer(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_color(theme.colors.text_muted)
                        .children(self.total_price()),
                )
                .child(
                    Button::new("trade-done", "Done")
                        .primary()
                        .on_click(move |_, _, cx| {
                            let _ = done.update(cx, |_, cx| cx.emit(TradeDialogClosed));
                        }),
                ),
        )
    }
}
