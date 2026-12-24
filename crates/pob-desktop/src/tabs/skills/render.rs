//! Layout of the Skills tab: the socket groups at the left, and the selected group with the gem
//! options at the right.

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, Render, Styled, Window, div, prelude::*,
    px,
};
use rubigo::{Button, IconName, Panel, ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::SkillsTab;
use super::actions::ToggleGemOptions;
use crate::widgets::context_menu::mod_key;

const GROUPS_WIDTH_PX: f32 = 340.0;
const GROUPS_MIN_WIDTH_PX: f32 = 270.0;
const DETAIL_MIN_WIDTH_PX: f32 = 560.0;
const DETAIL_MAX_WIDTH_PX: f32 = 1100.0;

impl SkillsTab {
    /// The button that shows and hides the gem options.
    fn gem_options_button(&self, cx: &Context<Self>) -> Button {
        Button::new("skills-gem-options", "Gem options")
            .icon(IconName::SlidersHorizontal)
            .pressed(self.gem_options_open)
            .tooltip("The order and the content of the gem lists, and the level of a new gem.")
            .on_click(cx.listener(|this, _, window, cx| {
                this.toggle_gem_options(&ToggleGemOptions, window, cx);
            }))
    }

    /// What to do when no group is selected.
    fn render_empty(&self, cx: &Context<Self>) -> Panel {
        let theme = Theme::get(cx);
        let no_groups = self
            .session
            .read(cx)
            .build()
            .is_none_or(|build| build.skills.is_empty());
        let text = if no_groups {
            format!(
                "This build has no skills. Add a socket group, or copy one in another build and \
                 press {} here.",
                mod_key("V")
            )
        } else {
            "Select a socket group to see its gems. Right-click a group for more commands."
                .to_owned()
        };
        Panel::new(if no_groups { "No skills" } else { "Gems" })
            .icon(IconName::Gem, super::accent())
            .child(
                div()
                    .debug_selector(|| "skills-empty".to_owned())
                    .text_color(theme.colors.text_muted)
                    .child(text),
            )
    }

    fn render_detail_column(&self, cx: &Context<Self>) -> Div {
        let selected = self.selected_group_index(cx).is_some();
        let content: AnyElement = if selected {
            self.detail.clone().into_any_element()
        } else {
            self.render_empty(cx).into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .max_w(px(DETAIL_MAX_WIDTH_PX))
            .child(content)
            .child(div().flex().child(self.gem_options_button(cx)))
            .when(self.gem_options_open, |column| {
                column.child(self.gem_options.clone())
            })
    }
}

impl Render for SkillsTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("skills-tab")
            .flex()
            .flex_1()
            .size_full()
            .min_h_0()
            .min_w_0()
            .items_start()
            .gap(px(14.))
            .pl(px(16.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .h_full()
                    .py(px(16.))
                    .flex_basis(px(GROUPS_WIDTH_PX))
                    .min_w(px(GROUPS_MIN_WIDTH_PX))
                    .child(self.groups.clone()),
            )
            .child(
                div()
                    .relative()
                    .h_full()
                    .flex_basis(px(DETAIL_MIN_WIDTH_PX))
                    .flex_grow(1.)
                    .flex_shrink_0()
                    .min_w_0()
                    .child(
                        div()
                            .scroll_area(
                                "skills-detail-pane",
                                ScrollAxes::Vertical,
                                &self.detail_scroll,
                            )
                            .size_full()
                            .py(px(16.))
                            .pr(px(16.))
                            .child(self.render_detail_column(cx)),
                    )
                    .child(
                        Scrollbar::vertical("skills-detail-scrollbar", &self.detail_scroll)
                            .overlay()
                            .auto_hide(),
                    ),
            )
    }
}
