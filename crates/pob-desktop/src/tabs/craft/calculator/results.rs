//! The result table: a row for each method with its chance, average attempts, and average cost, the
//! cheapest first. A click on a row opens the method in Step by step.

use std::rc::Rc;

use gpui::{
    AnyElement, AppContext, Context, Div, IntoElement, ParentElement, SharedString, Styled, Window,
    div, prelude::*, px, uniform_list,
};
use pob_session::crafting::calculator::{MethodOdds, Retry};
use rubigo::{IconName, Panel, Scrollbar, TextTooltip, Theme};

use super::Calculator;
use crate::tabs::craft::craft_hue;
use crate::tabs::craft::header::warning;
use crate::tabs::craft::prices::{open_prices, prices_button};
use crate::tabs::craft::shared::click_area::click_area;
use crate::tabs::craft::shared::estimate::estimate_chip;
use crate::tabs::craft::state::ShowMethod;
use crate::widgets::form::muted;

/// Height of a row whose name has one line, and with two lines.
const ROW_HEIGHTS: [f32; 2] = [58., 76.];
/// The characters of a name that fit on one line of a narrow table.
const SHORT_NAME: usize = 30;
/// Side of the art of a row.
const ART_SIDE: f32 = 32.;
/// Padding at the sides of a row.
const ROW_PADDING: f32 = 6.;
/// Widths of the columns with the chance, the attempts, and the cost.
const COLUMNS: [f32; 3] = [70., 72., 108.];

/// The cells of a row at the positions of its columns.
fn row_cells(name: impl IntoElement, numbers: [AnyElement; 3]) -> Div {
    let numbers = numbers.into_iter().zip(COLUMNS);
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(ROW_PADDING))
        .child(div().flex_1().min_w_0().child(name))
        .children(numbers.map(|(cell, width)| {
            div()
                .flex_none()
                .w(px(width))
                .text_align(gpui::TextAlign::Right)
                .child(cell)
        }))
}

impl Calculator {
    pub(super) fn render_results(&self, cx: &Context<Self>) -> Panel {
        let count = self.outcome.as_ref().map(|own| own.rows.len());
        let title = match count {
            Some(1) => "1 method".to_owned(),
            Some(count) => format!("{count} methods"),
            None => "Methods".to_owned(),
        };
        let running = self.running.as_ref().map(|running| {
            let percent = running.progress.percent();
            Self::render_progress(percent, cx)
        });
        Panel::new(title)
            .icon(IconName::ListTree, craft_hue())
            .action(prices_button("craft-odds-prices").on_click(cx.listener(
                |part, _, window, cx| {
                    open_prices(&part.state, window, cx);
                },
            )))
            .children(running)
            .children(self.render_notes(cx))
            .child(self.render_table(cx))
    }

    fn render_progress(percent: u8, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        div()
            .debug_selector(|| "craft-odds-progress".to_owned())
            .flex_none()
            .pb(px(10.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(format!("Calculating… {percent}%"))
            .child(
                div()
                    .h(px(4.))
                    .w_full()
                    .rounded(px(2.))
                    .bg(theme.colors.raised)
                    .child(
                        div()
                            .h_full()
                            .rounded(px(2.))
                            .bg(theme.colors.accent)
                            .w(gpui::relative(f32::from(percent) / 100.)),
                    ),
            )
    }

    /// What the user has to know about the rows before they read them.
    fn render_notes(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(outcome) = &self.outcome else {
            return Vec::new();
        };
        let mut notes = Vec::new();
        if self.outdated && self.running.is_none() {
            let text = "The item, the goal, or the prices changed. Calculate again.";
            notes.push(warning("craft-odds-outdated", text.into(), cx));
        }
        let without = |row: &&MethodOdds| !row.missing_prices.is_empty();
        let missing = outcome.rows.iter().filter(without).count();
        if missing > 0 {
            let text = if missing == 1 {
                "1 method has an unknown cost, because a price is missing.".to_owned()
            } else {
                format!("{missing} methods have an unknown cost, because a price is missing.")
            };
            notes.push(warning("craft-odds-missing", text.into(), cx));
        }
        notes
            .into_iter()
            .map(|note| note.flex_none().pb(px(8.)).into_any_element())
            .collect()
    }

    fn render_table(&self, cx: &Context<Self>) -> Div {
        let area = div().flex_1().min_h_0().flex().flex_col();
        let Some(outcome) = &self.outcome else {
            let text = "Choose a goal, then calculate. The table compares the methods that the \
                        item can take now.";
            return area.when(self.running.is_none(), |area| area.child(muted(text, cx)));
        };
        let rows = Rc::clone(&outcome.rows);
        if rows.is_empty() {
            let text = "No method that the item can take now reaches the goal in one use. Change \
                        the goal, or the rarity of the item.";
            return area.child(muted(text, cx).debug_selector(|| "craft-odds-none".to_owned()));
        }
        let theme = Theme::get(cx);
        let part = cx.entity().downgrade();
        let count = rows.len();
        // All rows have the same height. Harvest crafts differ only at the end of their names.
        let long = rows.iter().any(|row| row.name.len() > SHORT_NAME);
        let height = ROW_HEIGHTS[usize::from(long)];
        let list = uniform_list("craft-odds", count, move |range, window, cx| {
            let drawn = part.update(cx, |part, cx| {
                let row = |at: usize| {
                    let row = part.render_row(at, &rows[at], window, cx);
                    div().h(px(height)).w_full().child(row).into_any_element()
                };
                range.map(row).collect::<Vec<_>>()
            });
            drawn.unwrap_or_default()
        });
        let header = |text: &'static str| text.into_any_element();
        area.child(
            row_cells(
                "Method",
                [
                    header("Chance"),
                    header("Average attempts"),
                    header("Average cost"),
                ],
            )
            .flex_none()
            .items_end()
            .pb(px(6.))
            .border_b(theme.border.width)
            .border_color(theme.colors.hairline)
            .text_size(theme.text.small)
            .text_color(theme.colors.text_muted),
        )
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .when(self.outdated || self.running.is_some(), |table| {
                    table.opacity(theme.controls.disabled_opacity)
                })
                .child(list.track_scroll(&self.rows_scroll).size_full())
                .child(
                    Scrollbar::vertical("craft-odds-y", &self.rows_scroll)
                        .overlay()
                        .auto_hide(),
                ),
        )
    }

    fn render_row(
        &self,
        at: usize,
        row: &MethodOdds,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let arts = self.state.read(cx).art();
        let base_id = row.art.as_deref();
        let art = arts.draw(base_id, ART_SIDE, IconName::Hammer, window, cx);
        let retry = match row.retry {
            Retry::SameItem => "Same item",
            Retry::NewItem => "New item",
        };
        let chip = estimate_chip(format!("craft-odds-estimate-{at}"), &row.reasons);
        let theme = Theme::get(cx);
        let tooltip = SharedString::from(format!("{}\n{}", row.name, row.retry.text()));
        let name = div().flex().items_center().gap(px(8.)).child(art).child(
            div()
                .id(("craft-odds-name", at))
                .flex_1()
                .min_w_0()
                .child(div().line_clamp(2).text_ellipsis().child(row.name.clone()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .children(chip)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(theme.text.small)
                                .text_color(theme.colors.text_muted)
                                .child(retry),
                        ),
                )
                .tooltip(move |_, cx| cx.new(|_| TextTooltip(tooltip.clone())).into()),
        );
        let label = format!(
            "{}: chance {}, average attempts {}, average cost {}",
            row.name, row.chance_text, row.attempts_text, row.cost_text
        );
        let numbers = [
            row.chance_text.clone().into_any_element(),
            row.attempts_text.clone().into_any_element(),
            Self::render_cost(at, row, cx),
        ];
        let method = row.method.clone();
        click_area(
            ("craft-odds", at),
            label,
            theme.controls.list_row.bg.hover,
            cx,
        )
        .size_full()
        .flex()
        .items_center()
        .child(row_cells(name, numbers).w_full())
        .on_click(cx.listener(move |part, _, _, cx| {
            let show = ShowMethod(method.clone());
            part.state.update(cx, |_, cx| cx.emit(show));
        }))
        .into_any_element()
    }

    /// The average cost. The tooltip of an unknown one names the items without a price.
    fn render_cost(at: usize, row: &MethodOdds, cx: &Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let cost = div()
            .id(("craft-odds-cost", at))
            .when(row.cost.is_none(), |cost| {
                cost.text_color(theme.colors.text_muted)
            })
            .child(row.cost_text.clone());
        if row.missing_prices.is_empty() {
            return cost.into_any_element();
        }
        let missing = format!("No price for {}", row.missing_prices.join(", "));
        let missing = SharedString::from(missing);
        cost.tooltip(move |_, cx| cx.new(|_| TextTooltip(missing.clone())).into())
            .into_any_element()
    }
}
