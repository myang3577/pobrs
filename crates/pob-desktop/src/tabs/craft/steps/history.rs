//! The history: each step with its change and its cost, the newest first, and the total of the used
//! items. A click on a row goes back or forward to it.

use std::rc::Rc;

use gpui::{
    AnyElement, Context, Div, Hsla, IntoElement, ParentElement, SharedString, Styled, Window, div,
    prelude::*, px,
};
use pob_craft::method::Cost;
use pob_session::crafting::bench::{CraftingBench, HistoryRow};
use rubigo::{Button, Icon, IconName, Panel, ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::StepByStep;
use crate::tabs::craft::craft_hue;
use crate::tabs::craft::prices::open_prices;
use crate::tabs::craft::shared::click_area::click_area;
use crate::widgets::colors;
use crate::widgets::form::muted;

/// Side of the art of a row.
const ART_SIDE: f32 = 26.;
/// The most rows that the panel draws. The steps before them stay in the history.
const MAX_ROWS: usize = 100;

/// The history as the panel draws it.
#[derive(Default)]
pub(super) struct HistoryView {
    /// The last steps, the oldest first, each with the text of its cost.
    rows: Vec<(HistoryRow, String)>,
    /// The number of steps before the first of `rows`.
    earlier: usize,
    used: Vec<Cost>,
    used_text: String,
}

impl HistoryView {
    fn read(bench: &CraftingBench) -> Self {
        let mut rows = bench.history();
        let earlier = rows.len().saturating_sub(MAX_ROWS);
        rows.drain(..earlier);
        let game = bench.game();
        let rows = rows
            .into_iter()
            .map(|row| {
                let cost = game.cost_text(&row.cost);
                (row, cost)
            })
            .collect();
        let used = bench.used();
        Self {
            rows,
            earlier,
            used_text: game.cost_text(&used),
            used,
        }
    }
}

impl StepByStep {
    /// Reads the history in the background when the state changed. The old one shows until then.
    pub(super) fn read_history(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let state = self.state.read(cx);
        let revision = state.revision();
        if self.history_revision == Some(revision) {
            return;
        }
        self.history_revision = Some(revision);
        let Some(bench) = state.bench().cloned() else {
            self.history = Rc::default();
            return;
        };
        let request = state
            .session()
            .read(cx)
            .query(move |_| Ok(HistoryView::read(&bench)), cx);
        self.history_task = Some(cx.spawn(async move |part, cx| {
            let history = request.await.unwrap_or_default();
            let _ = part.update(cx, |part, cx| {
                part.history = Rc::new(history);
                cx.notify();
            });
        }));
    }

    pub(super) fn render_history(&self, window: &Window, cx: &mut Context<Self>) -> Panel {
        let (can_undo, can_redo) = {
            let bench = self.state.read(cx).bench();
            bench.map_or((false, false), |bench| (bench.can_undo(), bench.can_redo()))
        };
        let button = |id, label, icon, enabled: bool, change: fn(&mut CraftingBench)| {
            Button::new(id, label)
                .icon_only(icon)
                .compact()
                .disabled(!enabled)
                .on_click(cx.listener(move |part, _, _, cx| {
                    part.state
                        .update(cx, |state, cx| state.move_history(change, cx));
                }))
        };
        let undo = button("craft-undo", "Undo", IconName::Undo2, can_undo, |bench| {
            bench.undo();
        });
        let redo = button("craft-redo", "Redo", IconName::Redo2, can_redo, |bench| {
            bench.redo();
        });
        let restart = button(
            "craft-restart",
            "Restart: go back to the item before the first method",
            IconName::RotateCcw,
            can_undo,
            CraftingBench::restart,
        );
        let history = Rc::clone(&self.history);
        let rows: Vec<AnyElement> = history
            .rows
            .iter()
            .enumerate()
            .rev()
            .map(|(at, row)| self.render_row(history.earlier + at, row, window, cx))
            .collect();
        Panel::new("History")
            .icon(IconName::History, craft_hue())
            .action(undo)
            .action(redo)
            .action(restart)
            .child(self.render_rows(rows, history.earlier, cx))
            .child(self.render_total(&history, cx))
    }

    fn render_rows(&self, rows: Vec<AnyElement>, earlier: usize, cx: &Context<Self>) -> Div {
        let empty = rows.is_empty();
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .scroll_area("craft-history", ScrollAxes::Vertical, &self.history_scroll)
                    .size_full()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .when(empty, |list| {
                        list.child(muted("Pick a method to start.", cx))
                    })
                    .children(rows)
                    .when(earlier > 0, |list| {
                        list.child(muted(format!("{earlier} earlier steps"), cx))
                    }),
            )
            .child(
                Scrollbar::vertical("craft-history-y", &self.history_scroll)
                    .overlay()
                    .auto_hide(),
            )
    }

    fn render_row(
        &self,
        at: usize,
        (row, cost): &(HistoryRow, String),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let art = self.state.read(cx).art();
        let art = art.draw(row.art.as_deref(), ART_SIDE, IconName::Pencil, window, cx);
        let theme = Theme::get(cx);
        let change = &row.change;
        let lines = |word: &'static str, texts: &[String], color: Hsla| {
            texts
                .iter()
                .map(|text| div().text_color(color).child(format!("{word}{text}")))
                .collect::<Vec<_>>()
        };
        let label = format!("Step {}: {}", at + 1, row.name);
        click_area(
            ("craft-history", at),
            label,
            theme.controls.list_row.bg.hover,
            cx,
        )
        .flex_none()
        .flex()
        .gap(px(8.))
        .px(px(6.))
        .py(px(5.))
        .when(row.undone, |row| {
            row.opacity(theme.controls.disabled_opacity)
        })
        .on_click(cx.listener(move |part, _, _, cx| {
            part.state.update(cx, |state, cx| {
                state.move_history(|bench| bench.go_to(at + 1), cx);
            });
        }))
        .child(art)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(format!("{}. {}", at + 1, row.name))
                .child(
                    div()
                        .text_size(theme.text.small)
                        .children(lines("Added: ", &change.added, colors::ok()))
                        .children(lines("Removed: ", &change.removed, colors::stat_negative()))
                        .children(lines("", &change.notes, theme.colors.text_muted))
                        .when(!cost.is_empty(), |text| {
                            text.child(muted(format!("Cost: {cost}"), cx).debug_selector({
                                let selector = format!("craft-history-cost-{at}-{cost}");
                                move || selector
                            }))
                        }),
                ),
        )
        .into_any_element()
    }

    /// The used items and their price.
    fn render_total(&self, history: &HistoryView, cx: &Context<Self>) -> Div {
        if history.used.is_empty() {
            return div();
        }
        let prices = self.state.read(cx).prices();
        let price = prices.unit.text(prices.total(&history.used).amount);
        let theme = Theme::get(cx);
        let used: SharedString = format!("Used: {}", history.used_text).into();
        div()
            .debug_selector(|| "craft-used".to_owned())
            .flex_none()
            .pt(px(8.))
            .mt(px(8.))
            .border_t(theme.border.width)
            .border_color(theme.colors.hairline)
            .text_size(theme.text.small)
            .child(used)
            .child(
                click_area(
                    ("craft-total-price", 0),
                    format!("Total price: {price}. Open the prices"),
                    theme.controls.list_row.bg.hover,
                    cx,
                )
                .mt(px(4.))
                .px(px(6.))
                .py(px(4.))
                .bg(theme.colors.raised)
                .flex()
                .items_center()
                .gap(px(6.))
                .child(Icon::new(IconName::Coins).size(px(15.)).color(craft_hue()))
                .child(format!("Total price: {price}"))
                .on_click(cx.listener(|part, _, window, cx| {
                    open_prices(&part.state, window, cx);
                })),
            )
    }
}
