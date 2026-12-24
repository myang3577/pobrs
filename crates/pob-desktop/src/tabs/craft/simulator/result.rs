//! The result of the last run: the chance, the cost, the used items, and the finished items.

use std::rc::Rc;

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, SharedString, Styled, Window, div,
    prelude::*, px,
};
use pob_session::crafting::simulator::{ShareRow, SimulatorView, SummaryText};
use rubigo::{Button, IconName, Panel, Theme};

use super::Simulator;
use super::plan::section;
use super::run::{Outcome, share_bar};
use crate::tabs::craft::craft_hue;
use crate::tabs::craft::header::warning;
use crate::tabs::craft::shared::estimate::estimate_chip;
use crate::widgets::form::muted;

/// Side of the art of a used item.
const ART_SIDE: f32 = 26.;
/// Modifiers that show before the user asks for all.
const SHOWN_MODIFIERS: usize = 20;
/// Width of the name column of the numbers.
const NAME_WIDTH: f32 = 60.;
/// Width of a share as text.
const SHARE_WIDTH: f32 = 64.;

impl Simulator {
    pub(super) fn render_result(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let desk = self.desk();
        let (stale, running) = (desk.stale, desk.runner.is_running());
        let outcome = desk.runner.outcome().map(Rc::clone);
        let panel = Panel::new("Result").icon(IconName::Target, craft_hue());
        let Some(outcome) = outcome else {
            let text = if running {
                "The simulation runs."
            } else {
                "Run the plan to see its chance and its cost."
            };
            return panel.child(muted(text, cx)).into_any_element();
        };
        let view = &outcome.view;
        let panel = match estimate_chip("craft-sim-estimate", &view.reasons) {
            Some(chip) => panel.action(chip),
            None => panel,
        };
        let stale = stale.then(|| {
            let text = "The plan, the item, or the prices changed after this run.";
            warning("craft-sim-stale", text.into(), cx)
        });
        panel
            .child(
                div()
                    .debug_selector(|| "craft-sim-outcome".to_owned())
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .children(stale)
                    .child(render_chance(&outcome, cx))
                    .child(render_numbers(view, cx))
                    .children((!view.used.is_empty()).then(|| {
                        let used = self.render_used(view, window, cx);
                        section("Used for each finished item, on average", used, cx)
                    }))
                    .child(section(
                        "How the items ended",
                        render_shares(&view.ends, cx),
                        cx,
                    ))
                    .child(section(
                        "Uses of each step, on average",
                        render_steps(view, cx),
                        cx,
                    ))
                    .children((!view.modifiers.is_empty()).then(|| {
                        let modifiers = self.render_modifiers(view, cx);
                        section("Modifiers of the finished items", modifiers, cx)
                    }))
                    .children(
                        (!view.examples.is_empty())
                            .then(|| section("Some finished items", render_examples(view, cx), cx)),
                    ),
            )
            .into_any_element()
    }

    /// The items that the plan uses, with their art.
    fn render_used(&self, view: &SimulatorView, window: &Window, cx: &mut Context<Self>) -> Div {
        let arts = self.state.read(cx).art();
        let rows: Vec<Div> = view
            .used
            .iter()
            .map(|row| {
                let art = arts.draw(Some(&row.base_id), ART_SIDE, IconName::Shirt, window, cx);
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(art)
                    .child(div().flex_1().min_w_0().child(row.name.clone()))
                    .child(div().flex_none().child(row.value.clone()))
            })
            .collect();
        div().flex().flex_col().gap(px(4.)).children(rows)
    }

    /// The bars of the modifiers, the most frequent first.
    fn render_modifiers(&self, view: &SimulatorView, cx: &Context<Self>) -> Div {
        let count = view.modifiers.len();
        let shown = if self.shows_all_modifiers {
            count
        } else {
            count.min(SHOWN_MODIFIERS)
        };
        let more = (count > SHOWN_MODIFIERS).then(|| {
            let label = if shown == count {
                "Show fewer".to_owned()
            } else {
                format!("Show all {count}")
            };
            let button = Button::new("craft-sim-all-modifiers", label)
                .compact()
                .on_click(cx.listener(|part, _, _, cx| {
                    part.shows_all_modifiers = !part.shows_all_modifiers;
                    cx.notify();
                }));
            div().flex().child(button)
        });
        render_shares(&view.modifiers[..shown], cx).children(more)
    }
}

/// The chance of a finished item and the number of items behind it.
fn render_chance(outcome: &Outcome, cx: &Context<Simulator>) -> Div {
    let theme = Theme::get(cx);
    let view = &outcome.view;
    let items = if outcome.stopped {
        format!("From {} items. You stopped the run.", view.items)
    } else {
        format!("From {} items", view.items)
    };
    div()
        .debug_selector(|| "craft-sim-chance".to_owned())
        .child(muted("Success chance", cx))
        .child(
            div()
                .font_family(theme.text.heading_family.clone())
                .font_weight(theme.text.section_weight)
                .text_size(theme.text.title)
                .child(view.chance.clone()),
        )
        .child(muted(items, cx).text_size(theme.text.small))
}

/// The cost and the uses of a finished item, and the cost with the failed items.
fn render_numbers(view: &SimulatorView, cx: &Context<Simulator>) -> Div {
    let theme = Theme::get(cx);
    let row = |name: &'static str, cells: [SharedString; 4], head: bool| {
        div()
            .flex()
            .gap(px(8.))
            .py(px(5.))
            .when(!head, |row| {
                row.border_t(theme.border.width)
                    .border_color(theme.colors.hairline)
            })
            .child(
                div()
                    .flex_none()
                    .w(px(NAME_WIDTH))
                    .text_color(theme.colors.text_muted)
                    .child(name),
            )
            .children(cells.map(|cell| {
                div()
                    .flex_1()
                    .min_w_0()
                    .when(head, |cell| cell.text_color(theme.colors.text_muted))
                    .child(cell)
            }))
    };
    let cells = |summary: Option<&SummaryText>, none: &'static str| {
        summary.map_or([none; 4].map(SharedString::from), |summary| {
            [&summary.mean, &summary.p50, &summary.p90, &summary.p99]
                .map(|text| text.clone().into())
        })
    };
    let head = ["Average", "Median", "90% need at most", "99% need at most"];
    let missing = (!view.missing_prices.is_empty()).then(|| {
        let text = format!("No price for: {}", view.missing_prices.join(", "));
        warning("craft-sim-missing-prices", text.into(), cx)
    });
    let numbers = div()
        .flex()
        .flex_col()
        .child(row("", head.map(SharedString::from), true))
        .child(row("Cost", cells(view.cost.as_ref(), "Unknown"), false))
        .child(row("Uses", cells(view.uses.as_ref(), "–"), false));
    section("For one finished item", numbers, cx)
        .child(
            div()
                .debug_selector(|| "craft-sim-cost-per-success".to_owned())
                .flex()
                .flex_wrap()
                .gap_x(px(8.))
                .child(muted("Cost per success, with the failed items:", cx))
                .child(view.cost_per_success.clone()),
        )
        .children(missing)
}

/// A bar for each share.
fn render_shares(rows: &[ShareRow], cx: &Context<Simulator>) -> Div {
    let rows = rows.iter().map(|row| {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "The share is only the width of a bar."
        )]
        let share = row.share as f32;
        div()
            .flex()
            .items_end()
            .gap(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(row.name.clone())
                    .child(share_bar(share, cx)),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(SHARE_WIDTH))
                    .text_right()
                    .child(row.value.clone()),
            )
    });
    div().flex().flex_col().gap(px(8.)).children(rows)
}

/// The uses of each step, and why items could not take its method.
fn render_steps(view: &SimulatorView, cx: &Context<Simulator>) -> Div {
    let rows = view.steps.iter().enumerate().map(|(at, step)| {
        let skipped = step.skipped.iter().map(|(reason, count)| {
            muted(format!("Not used {count} times: {reason}"), cx)
                .text_size(Theme::get(cx).text.small)
        });
        div()
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(format!("{}. {}", at + 1, step.name)),
                    )
                    .child(div().flex_none().child(step.uses.clone())),
            )
            .children(skipped)
    });
    div().flex().flex_col().gap(px(6.)).children(rows)
}

/// The modifiers of the first finished items.
fn render_examples(view: &SimulatorView, cx: &Context<Simulator>) -> Div {
    let theme = Theme::get(cx);
    let cards = view.examples.iter().map(|lines| {
        div()
            .p(px(8.))
            .rounded(theme.border.radius)
            .border(theme.border.width)
            .border_color(theme.colors.hairline)
            .text_size(theme.text.compact)
            .children(lines.iter().cloned())
            .when(lines.is_empty(), |card| {
                card.child(muted("No modifiers", cx))
            })
    });
    div().flex().flex_col().gap(px(6.)).children(cards)
}
