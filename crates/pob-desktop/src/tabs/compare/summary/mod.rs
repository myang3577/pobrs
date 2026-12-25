//! The Stats view: the largest gains and losses, then the stats of both builds in the groups of
//! the stats list.

mod groups;

use gpui::{
    Context, Div, Entity, FontWeight, IntoElement, Render, ScrollHandle, SharedString,
    Subscription, Window, div, prelude::*, px, relative,
};
use pob_session::views::DeltaDirection;
use pob_session::views::compare::summary::{SummaryRow, summary_blocks};
use rubigo::{Checkbox, IconName, Panel, ScrollArea, ScrollAxes, Scrollbar, Theme};

use self::groups::{StatGroupRows, group_rows, largest};
use super::ComparedBuilds;
use super::bars::probe;
use crate::widgets::{colors, form};

/// How many changes each of the two lists of the largest changes shows.
const LARGEST_COUNT: usize = 4;
/// Greatest width of the view, so that a value stays close to its name.
const VIEW_WIDTH: f32 = 960.;
/// Lowest width of a list of the largest changes.
const LARGEST_MIN_WIDTH: f32 = 270.;
/// Widths of the columns of a value and of the change, as parts of the row.
const VALUE_PART: f32 = 0.21;
const CHANGE_PART: f32 = 0.3;
const GAP: f32 = 14.;

/// The opacity of the background of a change from each size in percent, the largest size first.
const TINTS: [(f64, f32); 3] = [(20., 0.28), (5., 0.17), (0., 0.08)];

/// The names of the columns of the values, in the order of time or of the builds, and of the
/// change.
struct Heads {
    before: SharedString,
    after: SharedString,
    change: &'static str,
}

/// The Stats view.
pub(super) struct CompareSummary {
    model: Entity<ComparedBuilds>,
    /// Whether the stats without a difference show too.
    pub(super) show_all: bool,
    scroll: ScrollHandle,
    _subscriptions: [Subscription; 2],
}

/// The color of a change: better green, worse red, and a move without a size in the text color.
pub(super) fn change_color(direction: DeltaDirection, theme: &Theme) -> gpui::Hsla {
    match direction {
        DeltaDirection::Positive => colors::ok(),
        DeltaDirection::Negative => colors::danger(),
        DeltaDirection::Neutral => theme.colors.text,
    }
}

/// The opacity of the background of a change of `size` percent: a larger change stands out more.
fn tint(size: f64) -> f32 {
    TINTS
        .iter()
        .find(|(from, _)| size >= *from)
        .map_or(0., |(_, opacity)| *opacity)
}

fn value_cell(text: impl Into<SharedString>, part: f32) -> Div {
    div()
        .w(relative(part))
        .flex_none()
        .pl(px(8.))
        .text_right()
        .truncate()
        .child(text.into())
}

fn head_row(heads: &Heads, theme: &Theme) -> Div {
    div()
        .flex()
        .px(px(10.))
        .pb(px(4.))
        .text_size(theme.text.compact)
        .text_color(theme.colors.text_muted)
        .child(div().flex_1().min_w_0().child("Stat"))
        .child(value_cell(heads.before.clone(), VALUE_PART))
        .child(value_cell(heads.after.clone(), VALUE_PART))
        .child(value_cell(heads.change, CHANGE_PART))
}

fn stat_row(row: &SummaryRow, is_main: bool, theme: &Theme) -> Div {
    let key = row.key.clone();
    let color = colors::tone_color(row.color.as_deref(), theme.colors.text);
    let change = row.change.as_ref();
    let change_text = change.map_or_default(|change| change.text.clone());
    let direction = change.map_or(DeltaDirection::Neutral, |change| change.direction);
    let after = value_cell(row.compared_text.clone(), VALUE_PART).font_weight(FontWeight::SEMIBOLD);
    div()
        .debug_selector(move || format!("compare-stat-{key}"))
        .flex()
        .items_baseline()
        .px(px(10.))
        .py(px(3.))
        .border_t(theme.border.width)
        .border_color(theme.colors.hairline)
        .when(is_main, |row| row.text_size(px(16.)).py(px(5.)))
        .when(direction != DeltaDirection::Neutral, |line| {
            line.bg(change_color(direction, theme).opacity(tint(row.change_size)))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(color)
                .child(row.label.clone()),
        )
        .child(value_cell(row.primary_text.clone(), VALUE_PART).text_color(theme.colors.text_muted))
        .child(after)
        .child(value_cell(change_text, CHANGE_PART).text_color(change_color(direction, theme)))
}

fn group_panel(group: &StatGroupRows<'_>, heads: &Heads, theme: &Theme) -> Div {
    let subject = group.group;
    div()
        .debug_selector(move || format!("compare-stats-{}", subject.label().to_lowercase()))
        .child(
            Panel::new(subject.label())
                .icon(subject.icon(), theme.colors.text_muted)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(head_row(heads, theme))
                        .children(
                            group
                                .rows
                                .iter()
                                .enumerate()
                                .map(|(at, row)| stat_row(row, group.has_main && at == 0, theme)),
                        ),
                ),
        )
}

fn largest_panel(gains: bool, rows: &[&SummaryRow]) -> Option<Div> {
    if rows.is_empty() {
        return None;
    }
    let (title, icon, color, selector) = if gains {
        (
            "Largest gains",
            IconName::TrendingUp,
            colors::ok(),
            "compare-largest-gains",
        )
    } else {
        (
            "Largest losses",
            IconName::TrendingDown,
            colors::danger(),
            "compare-largest-losses",
        )
    };
    let lines = rows.iter().map(|row| {
        div()
            .flex()
            .items_baseline()
            .gap(px(10.))
            .child(div().flex_1().min_w_0().truncate().child(row.label.clone()))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color)
                    .child(row.change.as_ref().map_or_default(|c| c.text.clone())),
            )
    });
    Some(
        probe(
            selector,
            Panel::new(title)
                .icon(icon, color)
                .child(div().flex().flex_col().gap(px(4.)).children(lines)),
        )
        .flex_1()
        .min_w(px(LARGEST_MIN_WIDTH)),
    )
}

impl CompareSummary {
    /// The view of the builds of `model`.
    pub(super) fn new(model: Entity<ComparedBuilds>, cx: &mut Context<Self>) -> Self {
        let session = model.read(cx).session().clone();
        Self {
            _subscriptions: [
                cx.observe(&model, |_, _, cx| cx.notify()),
                cx.observe(&session, |_, _, cx| cx.notify()),
            ],
            model,
            show_all: false,
            scroll: ScrollHandle::new(),
        }
    }

    /// The stat blocks and the names of their columns. The pinned build is the past of the active
    /// build, so its values come first and the change is the change since the pin.
    fn blocks(&self, cx: &Context<Self>) -> Option<(Vec<Vec<SummaryRow>>, Heads)> {
        let model = self.model.read(cx);
        let own = model.session().read(cx).build()?;
        let other = model.compared()?;
        let own_name: SharedString = model.primary_label(cx).into();
        Some(if model.shows_pin() {
            let heads = Heads {
                before: "Pinned".into(),
                after: own_name,
                change: "Change",
            };
            (summary_blocks(other, own), heads)
        } else {
            let heads = Heads {
                before: own_name,
                after: model.active_label().unwrap_or_default().to_owned().into(),
                change: "Difference",
            };
            (summary_blocks(own, other), heads)
        })
    }

    fn render_intro(&self, changes: usize, cx: &Context<Self>) -> Div {
        let pinned = self.model.read(cx).shows_pin();
        let text = match (changes, pinned) {
            (0, true) => "Nothing has changed since you pinned your stats.".to_owned(),
            (0, false) => "Both builds have the same stats.".to_owned(),
            (1, true) => "1 stat has changed since you pinned your stats.".to_owned(),
            (1, false) => "1 stat is different.".to_owned(),
            (_, true) => format!("{changes} stats have changed since you pinned your stats."),
            (_, false) => format!("{changes} stats are different."),
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_x(px(16.))
            .gap_y(px(6.))
            .child(probe("compare-stats-count", form::muted(text, cx)))
            .child(probe(
                "compare-stats-all",
                Checkbox::new("compare-stats-all", "Show all stats", self.show_all).on_change(
                    cx.listener(|view, on: &bool, _, cx| {
                        view.show_all = *on;
                        cx.notify();
                    }),
                ),
            ))
    }
}

impl Render for CompareSummary {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = div().relative().flex().flex_1().min_h_0().min_w_0();
        let Some((blocks, heads)) = self.blocks(cx) else {
            return view;
        };
        let theme = Theme::get(cx);
        let rows: Vec<&SummaryRow> = blocks.iter().flatten().collect();
        let changes = rows.iter().filter(|row| row.change.is_some()).count();
        let groups = group_rows(&rows, self.show_all);
        let largest_of = |direction| largest(&rows, direction, LARGEST_COUNT);
        let (gains, losses) = (
            largest_of(DeltaDirection::Positive),
            largest_of(DeltaDirection::Negative),
        );
        let content = div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(VIEW_WIDTH))
            .gap(px(GAP))
            .child(self.render_intro(changes, cx))
            .when(!gains.is_empty() || !losses.is_empty(), |content| {
                content.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(GAP))
                        .children(largest_panel(true, &gains))
                        .children(largest_panel(false, &losses)),
                )
            })
            .child(
                div()
                    .debug_selector(|| "compare-stats".to_owned())
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .children(groups.iter().map(|group| group_panel(group, &heads, theme))),
            );
        view.child(
            div()
                .scroll_area("compare-summary", ScrollAxes::Vertical, &self.scroll)
                .size_full()
                .child(content),
        )
        .child(
            Scrollbar::vertical("compare-summary-scrollbar", &self.scroll)
                .overlay()
                .auto_hide(),
        )
    }
}
