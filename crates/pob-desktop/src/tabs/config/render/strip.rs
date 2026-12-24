//! The strip of the changed options: one chip for each, which goes to the option, with a button
//! that resets it.

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, Role, SharedString, Styled, div,
    prelude::*, px,
};
use pob_data_gen::game_data::ConfigOptionKind;
use rubigo::{FocusableRow, Icon, IconName, TextTooltip, Theme};

use super::super::ConfigTab;
use super::super::page::{Entry, Page};
use super::super::subject::Subject;
use crate::widgets::colors;

/// Largest width of a chip. A longer value ends with an ellipsis.
const CHIP_WIDTH: f32 = 280.;
/// Size of the art in a chip.
const CHIP_ART_SIZE: f32 = 16.;

/// The value that a chip shows after the name, if any: the count of a tile, or the value of a
/// row.
fn chip_value(entry: &Entry) -> Option<&str> {
    let option = &entry.option;
    if option.option.kind != ConfigOptionKind::Check {
        return Some(option.shown_text());
    }
    match &entry.count {
        Some(count) if count.value.changed => Some(count.shown_text()),
        _ if !option.is_on() => Some("off"),
        _ => None,
    }
}

impl ConfigTab {
    /// The chips of the options of `page` that differ from their defaults.
    pub(super) fn render_strip(&self, page: &Page, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let chips: Vec<AnyElement> = page
            .entries()
            .filter(|(_, entry)| entry.is_changed())
            .map(|(subject, entry)| self.render_chip(entry, subject, cx))
            .collect();
        let label = match chips.len() {
            0 => "All options have their defaults".to_owned(),
            count => format!("{count} changed"),
        };
        div()
            .debug_selector(|| "config-strip".to_owned())
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .text_size(theme.text.small)
            .child(
                div()
                    .py(theme.space.xxs)
                    .mr(px(2.))
                    .text_color(theme.colors.text_muted)
                    .child(label),
            )
            .children(chips)
    }

    fn render_chip(&self, entry: &Entry, subject: Subject, cx: &Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let option = &entry.option;
        let id = option.option.id.clone();
        let color = if option.invalid {
            colors::danger()
        } else {
            subject.color()
        };
        let label = SharedString::from(option.option.label.clone());
        let reset = entry.resettable(&id);
        let (body_id, close_id) = (id.clone(), id.clone());
        let body = div()
            .id(SharedString::from(format!("config-chip-{id}")))
            .debug_selector(move || format!("config-chip-{body_id}"))
            .role(Role::Button)
            .aria_label(label.clone())
            .focusable_row(theme)
            .cursor_pointer()
            .flex()
            .items_center()
            .min_w_0()
            .gap(px(5.))
            .pl(px(9.))
            .pr(px(if reset.is_empty() { 9. } else { 4. }))
            .py(theme.space.xxs)
            .rounded_full()
            .tooltip(move |_, cx| cx.new(|_| TextTooltip(label.clone())).into())
            .child(
                self.render_art(entry, px(CHIP_ART_SIZE), true)
                    .unwrap_or_else(|| {
                        div().child(Icon::new(entry.icon).size(theme.text.small).color(color))
                    }),
            )
            .child(div().flex_none().child(option.name.clone()))
            .children(chip_value(entry).map(|value| {
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(theme.colors.text_muted)
                    .child(value.to_owned())
            }))
            .on_click(cx.listener(move |tab, _, _, cx| tab.reveal(&id, cx)));
        let close = (!reset.is_empty()).then(|| {
            div()
                .id(SharedString::from(format!("config-chip-reset-{close_id}")))
                .debug_selector(move || format!("config-chip-reset-{close_id}"))
                .role(Role::Button)
                .aria_label(format!("Reset {}", option.name))
                .focusable_row(theme)
                .cursor_pointer()
                .flex_none()
                .p(px(4.))
                .rounded_full()
                .hover(|close| close.bg(color.opacity(0.4)))
                .child(
                    Icon::new(IconName::X)
                        .size(px(13.))
                        .color(theme.colors.text),
                )
                .on_click(cx.listener(move |tab, _, _, cx| tab.reset(&reset, cx)))
        });
        div()
            .flex()
            .items_center()
            .max_w(px(CHIP_WIDTH))
            .pr(px(if close.is_some() { 3. } else { 0. }))
            .rounded_full()
            .bg(color.opacity(0.24))
            .child(body)
            .children(close)
            .into_any_element()
    }
}
