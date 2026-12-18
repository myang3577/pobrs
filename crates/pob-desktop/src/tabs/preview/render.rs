//! Drawing of the Preview tab: the title line, the stat rows, the share code box, and the Gear,
//! Gems, Passive Tree, and Notes sections.

use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, Render, SharedString, Window, div,
    prelude::*, px, relative,
};
use pob_workbench::BuildView;
use pob_workbench::views::preview::{
    PreviewHeader, PreviewStat, PreviewStatGroup, preview_header, preview_stat_groups,
};
use rubigo::{Button, TextTooltip, Theme};

use super::PreviewTab;
use super::gems::render_gems;
use super::notes::render_notes;
use crate::header::game_metadata::game_label;
use crate::widgets::colors;
use crate::widgets::form::muted;

/// Widest content of the tab (`72rem`).
const MAX_WIDTH: f32 = 1152.;
/// Smallest width of the title and stats before the share code box wraps below them (`28rem`).
const OVERVIEW_MIN_WIDTH: f32 = 448.;
/// Width of the share code box (`24rem`).
const SHARE_BOX_WIDTH: f32 = 384.;
const TITLE_SIZE: f32 = 19.;
/// Smallest width of the Gear and Gems sections before Gems wraps below Gear.
const LOADOUT_MIN_WIDTH: f32 = 400.;

pub(super) fn panel(theme: &Theme) -> Div {
    div()
        .bg(theme.colors.surface)
        .border_1()
        .border_color(theme.colors.hairline)
}

pub(super) fn badge(text: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .px(px(6.))
        .text_size(theme.text.small)
        .border_1()
        .border_color(colors::border())
        .text_color(theme.colors.text_muted)
        .child(text.into())
}

/// A section of the tab, with its title.
pub(super) fn titled_section(title: &'static str, selector: &'static str, theme: &Theme) -> Div {
    div()
        .debug_selector(move || selector.to_owned())
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            div()
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.colors.text)
                .child(title),
        )
}

/// A section of the Gear and Gems row, with its title.
pub(super) fn section(title: &'static str, selector: &'static str, theme: &Theme) -> Div {
    titled_section(title, selector, theme)
        .flex_1()
        .min_w(px(LOADOUT_MIN_WIDTH))
}

fn render_header(header: PreviewHeader, theme: &Theme) -> impl IntoElement {
    div()
        .flex()
        .flex_wrap()
        .items_baseline()
        .gap(px(8.))
        .child(
            div()
                .debug_selector(|| "preview-title".to_owned())
                .text_size(px(TITLE_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.colors.text)
                .child(header.title),
        )
        .child(badge(game_label(header.game), theme))
        .children(header.tree_version.map(|version| {
            div()
                .id("preview-tree-version")
                .tooltip(|_, cx| {
                    cx.new(|_| TextTooltip("Passive tree version".into()))
                        .into()
                })
                .child(badge(version, theme))
        }))
}

/// Wraps `child` in an element whose hover shows `title`.
fn titled(id: SharedString, title: Option<String>, child: Div) -> AnyElement {
    match title {
        Some(title) => div()
            .id(id)
            .tooltip(move |_, cx| cx.new(|_| TextTooltip(title.clone().into())).into())
            .child(child)
            .into_any_element(),
        None => child.into_any_element(),
    }
}

fn render_value(stat: &PreviewStat, theme: &Theme) -> Div {
    let value_color = colors::tone_color(stat.tone, theme.colors.text);
    let mut value = div()
        .flex()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(value_color);
    for (index, part) in stat.parts.iter().enumerate() {
        if index > 0 {
            value = value.child(
                div()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(theme.colors.text_muted)
                    .child("\u{a0}/\u{a0}"),
            );
        }
        let text = div()
            .text_color(colors::tone_color(part.tone, value_color))
            .child(part.text.clone());
        value = value.child(titled(
            format!("preview-part-{}-{index}", stat.key).into(),
            part.label.map(str::to_owned),
            text,
        ));
    }
    value
}

fn render_stat(stat: &PreviewStat, theme: &Theme) -> AnyElement {
    let item = div()
        .flex()
        .items_baseline()
        .gap(px(5.))
        .debug_selector(|| format!("preview-stat-{}", stat.key))
        .child(
            div()
                .text_size(theme.text.small)
                .text_color(theme.colors.text_muted)
                .child(stat.label),
        )
        .child(render_value(stat, theme));
    titled(
        format!("preview-stat-{}", stat.key).into(),
        stat.title.clone(),
        item,
    )
}

fn render_group(group: &PreviewStatGroup, theme: &Theme) -> impl IntoElement {
    panel(theme)
        .debug_selector(|| format!("preview-group-{}", group.label))
        .flex()
        .flex_wrap()
        .gap_x(px(18.))
        .gap_y(px(7.))
        .px(px(12.))
        .py(px(8.))
        .children(group.stats.iter().map(|stat| render_stat(stat, theme)))
}

impl PreviewTab {
    fn render_overview(&self, build: &BuildView, cx: &App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let sections = self.catalog.sections().unwrap_or_default();
        let groups = preview_stat_groups(build, &sections);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(OVERVIEW_MIN_WIDTH))
            .gap(px(12.))
            .child(render_header(preview_header(build), theme))
            .when(!build.evaluated, |el| {
                el.child(muted("Load game data to calculate build stats.", cx))
            })
            .children(groups.iter().map(|group| render_group(group, theme)))
    }

    fn render_share_box(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let has_code = self.share_code(cx).is_some();
        let copy_label = if self.copied { "Copied!" } else { "Copy" };
        panel(theme)
            .flex()
            .flex_col()
            .flex_none()
            .w(px(SHARE_BOX_WIDTH))
            .gap(px(8.))
            .p(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().font_weight(FontWeight::BOLD).child("Share code"))
                    .child(
                        Button::new("preview-copy", copy_label)
                            .compact()
                            .disabled(!has_code)
                            .on_click(cx.listener(|tab, _, _, cx| tab.copy_code(cx))),
                    ),
            )
            .child(self.code_area.clone())
    }
}

impl Render for PreviewTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_tree(window, cx);
        let theme = Theme::get(cx);
        let panel = div()
            .id("preview-tab")
            .flex()
            .flex_1()
            .flex_col()
            .min_h_0()
            .p(px(16.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height));
        let Some(build) = self.store.read(cx).build() else {
            return panel.child(muted("Import a build to preview it.", cx));
        };
        let loadout = div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap(px(20.))
            .child(Self::render_gear(build, cx))
            .child(render_gems(build, cx));
        panel
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .max_w(px(MAX_WIDTH))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_start()
                            .gap(px(20.))
                            .child(self.render_overview(build, cx))
                            .child(self.render_share_box(cx)),
                    )
                    .child(loadout)
                    .children(self.render_passive_tree(build, window, cx))
                    .children(render_notes(&build.notes, cx)),
            )
            .children(self.render_gear_card(window, cx))
    }
}
