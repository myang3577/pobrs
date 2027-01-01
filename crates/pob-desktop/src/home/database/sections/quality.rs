//! The quality effects of a gem, and the lists of the effects of other entries.

use std::sync::Arc;

use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, Role, Window, div, prelude::*, px,
    relative,
};
use pob_build::{GemTextColor, PREVIEW_QUALITY};
use pob_format::localize_number;
use pob_session::database::{
    AdditionalQuality, DetailSection, EffectGroup, EntryEffect, EntryId, SectionBody, TextBlock,
};
use rubigo::{Button, FocusableRow, Theme};
use rustc_hash::{FxHashMap, FxHashSet};

use super::chevron;
use crate::home::database::DatabasePage;
use crate::home::database::catalog::{Row, RowIcon};
use crate::home::database::details::{MAX_OPEN_LINKS, toggle};
use crate::home::database::render::render_icon;
use crate::widgets::form::muted;
use crate::widgets::gem_tooltip::span_color;
use crate::widgets::keywords::KeywordText;

/// The width of the names, which fits almost all of them on one line.
const NAME_PX: f32 = 180.;
const ICON_PX: f32 = 28.;

/// What a list of effects needs besides its section.
#[derive(Default)]
pub(in crate::home::database) struct EffectList {
    /// The row of each entry of the list.
    rows: FxHashMap<EntryId, Arc<Row>>,
    /// The groups that are closed.
    pub(in crate::home::database) closed: FxHashSet<usize>,
}

/// The picture of a row. A section draws it without a window.
#[derive(IntoElement)]
struct Picture(RowIcon);

impl RenderOnce for Picture {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(ICON_PX))
            .children(render_icon(&self.0, ICON_PX, window, cx))
    }
}

/// The lines of `effects` in the color that the tooltip of the gem gives them.
fn render_effects(effects: &[TextBlock], color: GemTextColor, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let color = span_color(color, theme.colors.text, theme);
    let skills = effects.iter().enumerate().map(|(skill, effect)| {
        let name = effect.heading.as_ref();
        let lines = effect.lines.iter().enumerate();
        div()
            .id(("database-effect", skill))
            .flex()
            .flex_col()
            .children(name.map(|name| muted(name.clone(), cx).text_size(theme.text.small)))
            .children(lines.map(|(index, line)| KeywordText::new(index, line.clone())))
    });
    div()
        .flex()
        .flex_col()
        .gap(px(3.))
        .line_height(relative(1.3))
        .text_color(color)
        .children(skills)
}

/// The quality effects of a gem.
pub(super) fn render_quality(
    normal: &[TextBlock],
    additional: Option<&AdditionalQuality>,
    cx: &Context<DatabasePage>,
) -> AnyElement {
    let additional = additional.map(|additional| {
        let id = additional.passive.id.clone();
        let passive = Button::new("database-quality-passive", additional.passive.name.clone())
            .compact()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_entry(id.clone(), window, cx);
            }));
        let label = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .pt(px(6.))
            .child(muted("Additional effect with", cx))
            .child(passive);
        let effects = render_effects(&additional.effects, GemTextColor::Enchanted, cx);
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(label)
            .child(effects)
    });
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(muted(format!("At {PREVIEW_QUALITY}% quality"), cx))
        .when(!normal.is_empty(), |body| {
            body.child(render_effects(normal, GemTextColor::Magic, cx))
        })
        .children(additional)
        .into_any_element()
}

/// The effects of other entries, in groups that open and close.
pub(super) fn render_effect_list(
    list: &EffectList,
    note: Option<&str>,
    groups: &[EffectGroup],
    cx: &Context<DatabasePage>,
) -> AnyElement {
    let groups = groups.iter().enumerate().map(|(index, group)| {
        let has_title = !group.title.is_empty();
        let is_open = !has_title || !list.closed.contains(&index);
        div()
            .id(("database-effects", index))
            .flex()
            .flex_col()
            .children(has_title.then(|| render_group_title(index, group, is_open, cx)))
            .when(is_open, |body| {
                let rows = group.rows.iter().enumerate();
                body.children(rows.map(|(row, effect)| render_row((index, row), effect, list, cx)))
            })
    });
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .children(note.map(|note| muted(note.to_owned(), cx)))
        .children(groups)
        .into_any_element()
}

fn render_group_title(
    index: usize,
    group: &EffectGroup,
    is_open: bool,
    cx: &Context<DatabasePage>,
) -> impl IntoElement + use<> {
    let theme = Theme::get(cx);
    let label = group.title.clone();
    div()
        .id("title")
        .debug_selector(move || format!("database-effects-{index}"))
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(8.))
        .py(px(5.))
        .border_b_1()
        .border_color(theme.colors.hairline)
        .role(Role::Button)
        .aria_label(label.clone())
        .aria_expanded(is_open)
        .focusable_row(theme)
        .cursor_pointer()
        .hover(|style| style.bg(theme.colors.raised))
        .child(chevron(is_open, theme))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(label))
        .child(muted(localize_number(&group.rows.len().to_string()), cx))
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_effects(index, cx)))
}

/// An entry with its effect in the next column.
fn render_row(
    (group, index): (usize, usize),
    effect: &EntryEffect,
    list: &EffectList,
    cx: &Context<DatabasePage>,
) -> AnyElement {
    let theme = Theme::get(cx);
    let row = list.rows.get(&effect.entry.id);
    let icon = row.map_or(RowIcon::None, |row| row.icon.clone());
    let color = row.and_then(|row| row.color).unwrap_or(theme.colors.text);
    let id = effect.entry.id.clone();
    div()
        .id(("database-listed", index))
        .debug_selector(move || format!("database-listed-{group}-{index}"))
        .role(Role::Button)
        .aria_label(effect.entry.name.clone())
        .focusable_row(theme)
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(8.))
        .py(px(4.))
        .when(index % 2 == 1, |row| row.bg(theme.colors.surface))
        .cursor_pointer()
        .hover(|style| style.bg(theme.colors.raised))
        .child(Picture(icon))
        .child(
            div()
                .flex_none()
                .w(px(NAME_PX))
                .text_color(color)
                .child(effect.entry.name.clone()),
        )
        .child(
            render_effects(&effect.effects, GemTextColor::Enchanted, cx)
                .flex_1()
                .min_w_0(),
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            this.open_entry(id.clone(), window, cx);
        }))
        .into_any_element()
}

impl DatabasePage {
    /// The rows of the entries whose effects `sections` list. The first groups are open, up to
    /// [`MAX_OPEN_LINKS`] entries.
    pub(in crate::home::database) fn effect_list(&self, sections: &[DetailSection]) -> EffectList {
        let groups = sections.iter().flat_map(|section| match &section.body {
            SectionBody::Effects { groups, .. } => groups.as_slice(),
            _ => &[],
        });
        let mut shown = 0;
        let closed = groups.clone().enumerate().filter_map(|(index, group)| {
            shown += group.rows.len();
            (shown > MAX_OPEN_LINKS).then_some(index)
        });
        let closed = closed.collect();
        let effects = groups.flat_map(|group| &group.rows);
        EffectList {
            rows: effects
                .filter_map(|effect| {
                    let id = &effect.entry.id;
                    Some((id.clone(), self.row(id)?))
                })
                .collect(),
            closed,
        }
    }

    /// Opens or closes the group `index` of the list of effects.
    fn toggle_effects(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(view) = self.entry_mut() {
            toggle(&mut view.effects.closed, index);
            cx.notify();
        }
    }
}
