//! Column 3 of [`super::MonsterLibraryModal`]: Minion Stats grid, Gem Level input, and Spawns list.

use gpui::{App, Div, Entity, ParentElement, Styled, div, prelude::*, px};
use pob_build::{MonsterLibraryCatalog, MonsterOption};
use pob_core::Game;
use pob_format::localize_number;
use pob_session::views::skill_views::monsters::{ComputedMonsterStats, compute_monster_stats};
use rubigo::{TextInput, Theme};

use crate::widgets::colors;

/// Renders the right-hand Minion Stats panel for `inspected` at `gem_level`.
pub(super) fn render_stats_panel(
    inspected: Option<&MonsterOption>,
    game: Game,
    catalog: Option<&MonsterLibraryCatalog>,
    gem_level: u32,
    gem_level_input: &Entity<TextInput>,
    cx: &App,
) -> Div {
    let theme = Theme::get(cx);
    let stats = inspected
        .zip(catalog)
        .map(|(monster, cat)| compute_monster_stats(monster, game, cat, gem_level));

    let title = inspected.map_or("Minion Stats", |m| m.name.as_str());

    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .min_w_0()
        .child(
            div()
                .w_full()
                .px(px(6.))
                .py(px(4.))
                .border_1()
                .border_color(colors::border())
                .bg(theme.colors.background)
                .text_center()
                .font_weight(gpui::FontWeight::BOLD)
                .text_size(theme.text.compact)
                .child(title.to_owned()),
        )
        .child(stat_grid(inspected, stats.as_ref(), theme))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(theme.text.compact)
                .child(
                    div()
                        .text_color(theme.colors.text_muted)
                        .child("Gem Level:"),
                )
                .child(div().w(px(56.)).child(gem_level_input.clone())),
        )
        .child(render_spawns(inspected, theme))
}

fn stat_grid(
    monster: Option<&MonsterOption>,
    stats: Option<&ComputedMonsterStats>,
    theme: &Theme,
) -> Div {
    let resists = monster.map_or_else(
        || "—".to_owned(),
        |m| {
            format!(
                "{} / {} / {} / {}",
                format_resist(m.fire_resist),
                format_resist(m.cold_resist),
                format_resist(m.lightning_resist),
                format_resist(m.chaos_resist)
            )
        },
    );

    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(stat_row(
            (
                "LIFE",
                stats
                    .map(|s| localize_number(&s.life.to_string()))
                    .as_deref(),
            ),
            (
                "ENERGY SHIELD",
                stats
                    .map(|s| localize_number(&s.energy_shield.to_string()))
                    .as_deref(),
            ),
            theme,
        ))
        .child(stat_row(
            (
                "ARMOUR",
                stats
                    .map(|s| localize_number(&s.armor.to_string()))
                    .as_deref(),
            ),
            (
                "EVASION",
                stats
                    .map(|s| localize_number(&s.evasion.to_string()))
                    .as_deref(),
            ),
            theme,
        ))
        .child(stat_row(
            ("BLOCK", stats.map(|s| s.block.as_str())),
            ("RESISTS", monster.is_some().then_some(resists.as_str())),
            theme,
        ))
        .child(stat_box(
            "MOVEMENT SPEED",
            stats.map(|s| s.movement_speed.as_str()),
            theme,
        ))
}

fn stat_row(
    left: (&'static str, Option<&str>),
    right: (&'static str, Option<&str>),
    theme: &Theme,
) -> Div {
    div()
        .flex()
        .gap(px(5.))
        .child(stat_box(left.0, left.1, theme).flex_1())
        .child(stat_box(right.0, right.1, theme).flex_1())
}

fn stat_box(label: &'static str, value: Option<&str>, theme: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .px(px(6.))
        .py(px(4.))
        .border_1()
        .border_color(colors::border())
        .bg(theme.colors.background)
        .child(
            div()
                .text_size(px(10.5))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.colors.text_muted)
                .child(label),
        )
        .child(
            div()
                .min_h(px(16.))
                .text_size(theme.text.small)
                .text_color(theme.colors.text)
                .child(value.unwrap_or("").to_owned()),
        )
}

fn render_spawns(inspected: Option<&MonsterOption>, theme: &Theme) -> Div {
    let mut list = div()
        .id("monster-spawn-list")
        .h(px(68.))
        .overflow_y_scroll()
        .px(px(6.))
        .py(px(4.))
        .border_1()
        .border_color(colors::border())
        .bg(theme.colors.background)
        .flex()
        .flex_col()
        .gap(px(2.))
        .text_size(px(11.5))
        .text_color(theme.colors.text);

    if let Some(monster) = inspected {
        for loc in &monster.spawn_locations {
            list = list.child(div().child(loc.clone()));
        }
    }

    div()
        .flex()
        .flex_col()
        .gap(px(3.))
        .child(
            div()
                .text_size(theme.text.compact)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child("Spawns:"),
        )
        .child(list)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Resist percentages are small finite display numbers."
)]
fn format_resist(value: f64) -> String {
    let text = if value.fract().abs() < 1e-9 {
        format!("{}", value.round() as i64)
    } else {
        format!("{value:.1}")
    };
    localize_number(&text)
}
