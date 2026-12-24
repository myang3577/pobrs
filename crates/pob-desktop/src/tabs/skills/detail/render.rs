//! Layout of the panel of the selected socket group.

use gpui::{
    App, Context, Div, IntoElement, ParentElement, Pixels, Render, Styled, Window, div, prelude::*,
    px,
};
use pob_session::views::skill_views::display::socket_group_display_label;
use rubigo::{Button, IconName, Menu, Panel, Theme};

use super::SkillGroupDetail;
use super::commands::is_main_group;
use super::gem_row::{ACTIONS_COL_W, NUM_COL_W, gain_column, name_column};
use crate::tabs::skills::accent;
use crate::widgets::breakdown;

/// A narrower gem table gives the width of the bars to the names of the gems.
const GAIN_BAR_MIN_TABLE_PX: f32 = 640.0;

impl Render for SkillGroupDetail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let build = self.session.read(cx).build().cloned();
        let Some((index, build)) = self.selected_index.zip(build) else {
            return div().into_any_element();
        };
        let Some(group) = build.skills.get(index) else {
            return div().into_any_element();
        };
        self.sync_group(&build, (index, group), window, cx);
        Panel::new(socket_group_display_label(group, build.evaluated))
            .icon(IconName::Gem, accent())
            .when(!is_main_group(&build, index), |panel| {
                panel.action(Self::render_set_main_button(cx))
            })
            .action(Self::render_more_menu(cx))
            .child(self.header.clone())
            .when(!self.rows.is_empty(), |panel| {
                let detail = cx.entity().downgrade();
                panel.child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .pt(px(12.))
                        .when(!group.enabled, |table| table.opacity(0.6))
                        .child(breakdown::bounds_probe(move |bounds, cx| {
                            let _ = detail.update(cx, |detail, cx| {
                                detail.set_table_width(bounds.size.width, cx);
                            });
                        }))
                        .child(render_table_header(self.shows_gain_bar(), cx))
                        .children(self.rows.iter().map(|(row, _)| row.clone())),
                )
            })
            .into_any_element()
    }
}

impl SkillGroupDetail {
    /// Whether the gem table has the width for the bars of the gains.
    pub(super) fn shows_gain_bar(&self) -> bool {
        self.table_width >= px(GAIN_BAR_MIN_TABLE_PX)
    }

    fn set_table_width(&mut self, width: Pixels, cx: &mut Context<Self>) {
        let had_bar = self.shows_gain_bar();
        self.table_width = width;
        if self.shows_gain_bar() != had_bar {
            cx.notify();
        }
    }

    fn render_set_main_button(cx: &Context<Self>) -> Button {
        Button::new("skills-set-main", "Set as main skill")
            .icon(IconName::Star)
            .compact()
            .tooltip("The stats list and the Calcs page show the main skill.")
            .on_click(cx.listener(|this, _, _, cx| this.set_as_main_skill(cx)))
    }

    fn render_more_menu(cx: &Context<Self>) -> Div {
        let detail = cx.entity().downgrade();
        div()
            .flex_none()
            .debug_selector(|| "skills-group-more".to_owned())
            .child(
                Menu::new("skills-group-more", "More for this skill", move |_, cx| {
                    detail
                        .update(cx, |detail, cx| detail.more_menu(cx))
                        .unwrap_or_default()
                })
                .icon_only(IconName::Ellipsis)
                .compact(),
            )
    }
}

fn render_table_header(shows_gain_bar: bool, cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .pb(px(6.))
        .text_size(theme.text.small)
        .text_color(theme.colors.text_muted)
        .child(name_column().child("Gem"))
        .child(div().w(px(NUM_COL_W)).flex_none().child("Level"))
        .child(div().w(px(NUM_COL_W)).flex_none().child("Quality"))
        .child(gain_column(shows_gain_bar).child("Damage it adds"))
        .child(div().w(px(ACTIONS_COL_W)).flex_none())
}
