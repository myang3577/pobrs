//! A row of a list that offers gems: the gem field and the imbued support dialog.

use gpui::{Div, Role, Stateful, Styled, div, prelude::*, px};
use pob_build::GemOption;
use rubigo::{Icon, IconName, Theme};

use crate::widgets::colors;

/// Height of a row.
pub(in crate::tabs::skills) const OPTION_HEIGHT_PX: f32 = 36.0;

/// The level of the Uncut Support Gem that makes a support.
pub(super) fn uncut_level(level: u32, theme: &Theme) -> Div {
    div()
        .flex_none()
        .text_size(theme.text.small)
        .text_color(theme.colors.text_muted)
        .child(format!("Uncut {level}"))
}

/// Where a row is, and how it shows.
#[derive(Debug, Clone, Copy)]
pub(in crate::tabs::skills) struct GemOptionRow {
    /// The name of the list in the IDs of its rows.
    pub(in crate::tabs::skills) list: &'static str,
    pub(in crate::tabs::skills) row: usize,
    /// Whether Enter picks the row.
    pub(in crate::tabs::skills) highlighted: bool,
    /// Whether the slot has the gem now.
    pub(in crate::tabs::skills) chosen: bool,
}

impl GemOptionRow {
    /// The row of `gem`: its icon, its name, the level of its uncut gem, and a check mark on the
    /// chosen gem.
    pub(in crate::tabs::skills) fn render(
        self,
        gem: &GemOption,
        icon: Div,
        theme: &Theme,
    ) -> Stateful<Div> {
        let Self {
            list,
            row,
            highlighted,
            chosen,
        } = self;
        let named = |part: &str| {
            let selector = format!("{list}-{part}-{row}-{}", gem.name);
            move || selector
        };
        div()
            .id((list, row))
            .debug_selector(move || format!("{list}-row-{row}"))
            .role(Role::ListBoxOption)
            .aria_selected(chosen)
            .h(px(OPTION_HEIGHT_PX))
            .w_full()
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(theme.border.radius)
            .cursor_pointer()
            .when(highlighted, |el| el.bg(theme.colors.selection_fill))
            .child(icon)
            .child(
                div()
                    .debug_selector(named("name"))
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_color(colors::gem_color(Some(&gem.color), theme.colors.text))
                    .child(gem.name.clone()),
            )
            .when_some(gem.uncut_support_level, |el, level| {
                let selector = format!("{list}-uncut-{row}-{level}");
                el.child(uncut_level(level, theme).debug_selector(move || selector))
            })
            .when(chosen, |el| {
                el.child(
                    div().debug_selector(named("chosen")).flex_none().child(
                        Icon::new(IconName::Check)
                            .size(px(16.))
                            .color(theme.colors.text),
                    ),
                )
            })
    }
}
