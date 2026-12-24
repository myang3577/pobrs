//! Top-bar passive point summary (`PointSummary`) and progress tooltip.

use std::fmt::Write as _;
use std::rc::Rc;

use gpui::{App, IntoElement, MouseButton, SharedString, Window, div, prelude::*, px};
use pob_build::{AllocationCounts, Labyrinth, PlayerProgress};
use pob_core::Game;
use rubigo::{FocusableRow, TextTooltip, Theme};

use crate::widgets::colors;

fn budget_text(used: usize, max: usize) -> String {
    if max > 0 {
        format!("{used} / {max}")
    } else {
        used.to_string()
    }
}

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

/// Formats the progress tooltip for the point summary, matching upstream
/// `Build:EstimatePlayerProgress`.
#[must_use]
pub fn progress_text(progress: &PlayerProgress, game: Game) -> String {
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

/// Renders the compact passive / weapon-set / ascendancy point summary pill.
pub fn render_point_summary(
    game: Game,
    counts: &AllocationCounts,
    on_cycle_alloc_mode: Option<impl Fn(&mut Window, &mut App) + 'static>,
    cx: &App,
) -> impl IntoElement {
    let theme = Theme::get(cx);
    let tooltip_text: SharedString = progress_text(&counts.progress, game).into();
    let passive_over = is_over(counts.budget_points, counts.max_points as usize);
    let ascend_over = is_over(counts.ascendancy, counts.max_ascendancy as usize);

    let mut pill = div()
        .id("point-summary")
        .debug_selector(|| "point-summary".to_owned())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .px(px(5.))
        .py(px(2.))
        .bg(theme.colors.background)
        .border_1()
        .border_color(colors::border())
        .text_size(theme.text.compact)
        .text_color(theme.colors.text)
        .tooltip(move |_, cx| {
            let text = tooltip_text.clone();
            cx.new(|_| TextTooltip(text)).into()
        })
        .child(
            div()
                .when(passive_over, |el| el.text_color(colors::stat_negative()))
                .child(budget_text(
                    counts.budget_points,
                    counts.max_points as usize,
                )),
        );

    if let Some(sets) = &counts.weapon_sets {
        let count = sets.count.min(sets.used.len());
        for (index, &used) in sets.used[..count].iter().enumerate() {
            let set_num = u8::try_from(index + 1).unwrap_or(3);
            let over = is_over(used, sets.max as usize);
            let color = if over {
                colors::stat_negative()
            } else {
                colors::weapon_set_color(set_num)
            };
            pill = pill.child(
                div()
                    .text_color(color)
                    .child(budget_text(used, sets.max as usize)),
            );
        }
    }

    pill = pill.child(
        div()
            .ml(px(3.))
            .when(ascend_over, |el| el.text_color(colors::stat_negative()))
            .child(budget_text(
                counts.ascendancy,
                counts.max_ascendancy as usize,
            )),
    );

    if game == Game::Poe2
        && let Some(on_cycle) = on_cycle_alloc_mode
    {
        let on_cycle = Rc::new(on_cycle);
        let on_key = Rc::clone(&on_cycle);
        pill = pill
            .focusable_row(theme)
            .cursor_pointer()
            .hover(|style| style.bg(theme.controls.button.bg.hover))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                on_cycle(window, cx);
            })
            // The mouse cycles on the press; Enter and Space on the focused pill on the click.
            .on_click(move |event, window, cx| {
                if event.is_keyboard() {
                    on_key(window, cx);
                }
            });
    }

    pill
}
