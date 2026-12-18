//! The Gems section of the Preview tab: one block for each socket group.

use gpui::{AnyElement, App, AppContext, Div, FontWeight, IntoElement, div, prelude::*, px};
use pob_workbench::BuildView;
use pob_workbench::views::preview::{PreviewGem, PreviewGemGroup, preview_gem_groups};
use rubigo::{TextTooltip, Theme};

use super::gear::DIMMED;
use super::render::{badge, panel, section};
use crate::widgets::colors;
use crate::widgets::form::muted;

fn render_gem(gem: &PreviewGem<'_>, group_enabled: bool, theme: &Theme) -> Div {
    let name = div()
        .min_w_0()
        .truncate()
        .text_color(colors::gem_color(gem.color, theme.colors.text))
        .when(!gem.is_support, |name| {
            name.font_weight(FontWeight::SEMIBOLD)
        })
        .child(gem.name.to_owned());
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .when(gem.is_support, |row| row.pl(px(12.)))
        // A disabled group already dims all its gems.
        .when(!gem.enabled && group_enabled, |row| row.opacity(DIMMED))
        .child(name)
        .children(gem.level_quality.clone().map(|text| {
            div()
                .flex_none()
                .text_size(theme.text.small)
                .text_color(theme.colors.text_muted)
                .child(text)
        }))
}

fn render_badges(group: &PreviewGemGroup<'_>, index: usize, theme: &Theme) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .when(group.is_main, |badges| {
            badges.child(
                div()
                    .id(("preview-main-badge", index))
                    .tooltip(|_, cx| {
                        cx.new(|_| TextTooltip("Main skill group of the build".into()))
                            .into()
                    })
                    .child(badge("Main", theme).text_color(theme.colors.accent)),
            )
        })
        .children(group.slot_badge.map(|slot| badge(slot.to_owned(), theme)))
        .when(!group.enabled, |badges| {
            badges.child(badge("Disabled", theme).text_color(colors::warn()))
        })
}

fn render_group(group: &PreviewGemGroup<'_>, index: usize, theme: &Theme) -> AnyElement {
    let note = |text: String| {
        div()
            .text_size(theme.text.small)
            .text_color(theme.colors.text_muted)
            .child(text)
    };
    panel(theme)
        .debug_selector(move || format!("preview-gem-group-{index}"))
        .flex()
        .flex_col()
        .gap(px(5.))
        .px(px(12.))
        .py(px(8.))
        .when(group.is_main, |block| {
            block.border_color(theme.colors.accent)
        })
        .when(!group.enabled, |block| block.opacity(DIMMED))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(6.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.colors.text)
                        .child(group.title.to_owned()),
                )
                .child(render_badges(group, index, theme)),
        )
        .children(group.source.map(|source| note(format!("Source: {source}"))))
        .child(
            div().flex().flex_col().gap(px(3.)).children(
                group
                    .gems
                    .iter()
                    .map(|gem| render_gem(gem, group.enabled, theme)),
            ),
        )
        .children(
            group
                .imbued_support
                .map(|support| note(format!("Imbued: {support}"))),
        )
        .into_any_element()
}

/// The Gems section of `build`.
pub(super) fn render_gems(build: &BuildView, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let groups = preview_gem_groups(build);
    let body = if groups.is_empty() {
        muted("No skill groups.", cx)
    } else {
        div().flex().flex_col().gap(px(10.)).children(
            groups
                .iter()
                .enumerate()
                .map(|(index, group)| render_group(group, index, theme)),
        )
    };
    section("Gems", "preview-gems", theme).child(body)
}
