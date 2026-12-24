//! Layout of the panel of the selected socket group.

use gpui::{
    AnyElement, App, Context, Div, IntoElement, ParentElement, Render, Styled, Window, div,
    prelude::*, px,
};
use pob_session::BuildView;
use pob_session::views::skill_views::SkillGroupView;
use pob_session::views::skill_views::display::{shows_gem_table, socket_group_display_label};
use rubigo::{Button, Icon, IconName, Panel, Theme};

use super::commands::{is_main_group, ranks_own_damage};
use super::gem_row::{ACTIONS_COL_W, NUM_COL_W, gain_column, name_column};
use super::{SkillGroupDetail, SkillGroupDetailEvent};
use crate::tabs::skills::accent;
use crate::widgets::colors;

impl Render for SkillGroupDetail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_catalog(cx);
        self.sync_states(cx);
        self.sync_rows(window, cx);

        let build = self.session.read(cx).build().cloned();
        let Some((index, build)) = self.selected_index.zip(build) else {
            return div().into_any_element();
        };
        let Some(group) = build.skills.get(index) else {
            return div().into_any_element();
        };
        let show_table = shows_gem_table(build.game, group);
        Panel::new(socket_group_display_label(group, build.evaluated))
            .icon(IconName::Gem, accent())
            .action(Self::render_main_action(is_main_group(&build, index), cx))
            .action(Self::render_delete_button(index, group, cx))
            .child(self.header.clone())
            .when(show_table, |panel| {
                panel
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .pt(px(12.))
                            .when(!group.enabled, |table| table.opacity(0.6))
                            .child(render_table_header(cx))
                            .children(self.rows.iter().map(|(row, _)| row.clone())),
                    )
                    .child(Self::render_footer(&build, index, group, cx))
            })
            .into_any_element()
    }
}

impl SkillGroupDetail {
    /// The mark of the main skill, or the button that makes this group the main skill.
    fn render_main_action(is_main: bool, cx: &Context<Self>) -> AnyElement {
        if is_main {
            return div()
                .debug_selector(|| "skills-main-mark".to_owned())
                .flex()
                .flex_none()
                .items_center()
                .gap(px(4.))
                .text_color(colors::warn())
                .child(
                    Icon::new(IconName::Star)
                        .size(px(14.))
                        .color(colors::warn()),
                )
                .child("Main skill")
                .into_any_element();
        }
        Button::new("skills-set-main", "Set as main skill")
            .icon(IconName::Star)
            .compact()
            .tooltip("The stats list and the Calcs page show the main skill.")
            .on_click(cx.listener(|this, _, _, cx| this.set_as_main_skill(cx)))
            .into_any_element()
    }

    fn render_delete_button(index: usize, group: &SkillGroupView, cx: &Context<Self>) -> Div {
        div()
            .flex_none()
            .debug_selector(|| "skills-delete-btn".to_owned())
            .child(
                Button::new("skills-delete-group", "Delete this socket group")
                    .icon_only(IconName::Trash2)
                    .compact()
                    .disabled(group.source.is_some())
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(SkillGroupDetailEvent::RequestDelete(index));
                    })),
            )
    }

    fn render_footer(
        build: &BuildView,
        index: usize,
        group: &SkillGroupView,
        cx: &Context<Self>,
    ) -> Div {
        let ranks = ranks_own_damage(build, index, group);
        let tooltip = if ranks {
            "List the supports for this group, the largest gain first."
        } else {
            "The gem list compares the damage of the main skill. Set this group as the main skill \
             first."
        };
        div().flex().pt(px(12.)).child(
            Button::new("skills-best-support", "Find the best support")
                .icon(IconName::Sparkles)
                .disabled(!ranks)
                .tooltip(tooltip)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.find_best_support(window, cx);
                })),
        )
    }
}

fn render_table_header(cx: &App) -> Div {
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
        .child(gain_column().child("Damage it adds"))
        .child(div().w(px(ACTIONS_COL_W)).flex_none())
}
