//! The used points of the passive tree and of the ascendancy, with their budgets.

use std::fmt::Write as _;

use gpui::{App, Div, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px};
use pob_build::{AllocationCounts, Labyrinth, PlayerProgress};
use pob_core::Game;
use rubigo::{TextTooltip, Theme};

use crate::widgets::colors;

/// Whether `used` points are over the budget `max`, when there is one.
pub(crate) const fn is_over(used: usize, max: usize) -> bool {
    max > 0 && used > max
}

const fn labyrinth_label(lab: Labyrinth) -> &'static str {
    match lab {
        Labyrinth::Normal => "Normal Lab",
        Labyrinth::Cruel => "Cruel Lab",
        Labyrinth::Merciless => "Merciless Lab",
        Labyrinth::Uber => "Uber Lab",
    }
}

/// Formats the progress tooltip for the points, as upstream
/// `Build:EstimatePlayerProgress`.
fn progress_text(progress: &PlayerProgress, game: Game) -> String {
    let mut out = format!(
        "Required Level: {}\nEstimated Progress:\nAct: ",
        progress.required_level
    );
    match progress.act {
        None => out.push_str("Endgame"),
        Some(act) if game == Game::Poe2 => {
            let _ = write!(out, "Act {act}");
        }
        Some(act) => {
            let _ = write!(out, "{act}");
        }
    }
    if let Some(quest_points) = progress.quest_points {
        let _ = write!(out, "\nQuestpoints: {quest_points}");
    }
    let _ = write!(out, "\nExtra Skillpoints: {}", progress.extra_points);
    if let Some(labyrinth) = progress.labyrinth {
        let _ = write!(out, "\nLabyrinth: {}", labyrinth_label(labyrinth));
    }
    out
}

/// One used-vs-budget point count, in the negative color while over the budget.
pub(crate) fn point_count(used: usize, max: usize, label: &'static str, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let color = if is_over(used, max) {
        colors::stat_negative()
    } else {
        theme.colors.text
    };
    div()
        .flex()
        .flex_none()
        .gap(px(4.))
        .text_color(theme.colors.text_muted)
        .child(
            div()
                .font_weight(theme.text.section_weight)
                .text_color(color)
                .child(used.to_string()),
        )
        .child(format!("of {max} {label}"))
}

/// The used points and the budgets. The tooltip shows the progress that the points need.
pub(crate) fn render_points(counts: &AllocationCounts, game: Game, cx: &App) -> impl IntoElement {
    let progress: SharedString = progress_text(&counts.progress, game).into();
    div()
        .id("tree-points")
        .debug_selector(|| "tree-points".to_owned())
        .flex()
        .flex_none()
        .gap(px(14.))
        .px(px(4.))
        .tooltip(move |_, cx| {
            let text = progress.clone();
            cx.new(|_| TextTooltip(text)).into()
        })
        .child(point_count(
            counts.budget_points,
            counts.max_points as usize,
            "points",
            cx,
        ))
        .child(point_count(
            counts.ascendancy,
            counts.max_ascendancy as usize,
            "ascendancy",
            cx,
        ))
}
