//! One row of the socket groups: the art of the main skill, the name, where the group is, its
//! marks, and the colors of its gems.

use gpui::{App, Div, FontWeight, ParentElement, Styled, Window, div, prelude::*, px};
use pob_session::BuildView;
use pob_session::views::skill_views::SkillGroupView;
use pob_session::views::skill_views::display::{SocketGroupRowDisplay, main_skill_gem};
use rubigo::{Icon, IconName, Theme};

use super::super::detail::gem_icon::{GROUP_ICON_PX, gem_art_manifest, gem_icon};
use super::super::sockets::socket_dots;
use super::SocketGroupsList;
use crate::widgets::colors;
use crate::widgets::slot_icon::{equipped_item_hint, render_slot_icon};

impl SocketGroupsList {
    /// The art of the main skill of `group`, else the silhouette of its slot.
    pub(super) fn render_group_art(
        &self,
        group: &SkillGroupView,
        build: &BuildView,
        window: &Window,
        cx: &mut App,
    ) -> Div {
        if let Some(base_id) = main_skill_gem(group).and_then(|gem| gem.base_id.as_deref()) {
            let manifest = gem_art_manifest(&self.session, cx);
            return gem_icon(
                manifest.as_deref(),
                Some(base_id),
                GROUP_ICON_PX,
                window,
                cx,
            );
        }
        let slot = group.slot.as_deref().and_then(|slot| {
            let hint = equipped_item_hint(build, slot);
            render_slot_icon(self.manifest.as_deref(), slot, hint, GROUP_ICON_PX)
        });
        div()
            .size(px(GROUP_ICON_PX))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(slot.unwrap_or_else(|| {
                Icon::new(IconName::Gem)
                    .size(px(22.))
                    .color(Theme::get(cx).colors.text_dim)
                    .into_any_element()
            }))
    }
}

/// The name, the place, and the marks of a group, with the dots of its gems at the right.
pub(super) fn render_row_text(parts: &SocketGroupRowDisplay, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let mark = |text: &'static str, color| div().flex_none().text_color(color).child(text);
    let main = parts.main.then(|| {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(3.))
            .text_color(colors::warn())
            .child(
                Icon::new(IconName::Star)
                    .size(theme.text.small)
                    .color(colors::warn()),
            )
            .child("Main")
    });
    let marks = div()
        .flex()
        .flex_wrap()
        .gap_x(px(8.))
        .text_size(theme.text.small)
        .text_color(theme.colors.text_muted)
        .children(main)
        .when(!parts.detail.is_empty(), |line| {
            line.child(div().child(parts.detail.clone()))
        })
        .when(parts.full_dps, |line| {
            line.child(mark("Full DPS", theme.colors.accent))
        })
        .when(parts.disabled, |line| {
            line.child(mark("Off", colors::stat_negative()))
        });
    let dots = (!parts.colors.is_empty())
        .then(|| socket_dots(parts.colors.iter().map(|color| Some(color.as_str())), cx));
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(8.))
        .when(parts.disabled && !parts.main, |row| row.opacity(0.6))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_clamp(2)
                        .text_ellipsis()
                        .child(parts.label.clone()),
                )
                .child(marks),
        )
        .children(dots)
}
