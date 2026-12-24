//! Layout of the Skills tab: the socket groups at the left, and the selected group at the right.

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, Pixels, Render, Styled, Window, div,
    prelude::*, px, relative,
};
use rubigo::{IconName, Panel, ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::SkillsTab;
use crate::widgets::breakdown;
use crate::widgets::context_menu::mod_key;

const GROUPS_WIDTH_PX: f32 = 310.0;
const GROUPS_MIN_WIDTH_PX: f32 = 270.0;
const DETAIL_MIN_WIDTH_PX: f32 = 530.0;
const DETAIL_MAX_WIDTH_PX: f32 = 1100.0;
/// A narrower page has the list of the skills above the selected skill.
const COLUMNS_MIN_WIDTH_PX: f32 = 846.0;

impl SkillsTab {
    /// Whether the page has no width for two columns.
    fn is_stacked(&self) -> bool {
        self.page_width < px(COLUMNS_MIN_WIDTH_PX)
    }

    fn set_page_width(&mut self, width: Pixels, cx: &mut Context<Self>) {
        let was_stacked = self.is_stacked();
        self.page_width = width;
        if self.is_stacked() != was_stacked {
            cx.notify();
        }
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
        div().max_w(px(DETAIL_MAX_WIDTH_PX)).child(content)
    }
}

impl Render for SkillsTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let stacked = self.is_stacked();
        let tab = cx.entity().downgrade();
        div()
            .id("skills-tab")
            .relative()
            .child(breakdown::bounds_probe(move |bounds, cx| {
                let _ = tab.update(cx, |tab, cx| tab.set_page_width(bounds.size.width, cx));
            }))
            .flex()
            .when(stacked, |page| page.flex_col().items_stretch())
            .flex_1()
            .size_full()
            .min_h_0()
            .min_w_0()
            .when(!stacked, |page| page.items_start().gap(px(14.)))
            .pl(px(16.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .pt(px(16.))
                    .map(|list| {
                        if stacked {
                            list.flex_none().max_h(relative(0.4)).pr(px(16.))
                        } else {
                            list.h_full()
                                .pb(px(16.))
                                .flex_basis(px(GROUPS_WIDTH_PX))
                                .min_w(px(GROUPS_MIN_WIDTH_PX))
                        }
                    })
                    .child(self.groups.clone()),
            )
            .child(
                div()
                    .relative()
                    .min_w_0()
                    .map(|detail| {
                        if stacked {
                            detail.flex_1().min_h_0()
                        } else {
                            detail
                                .h_full()
                                .flex_basis(px(DETAIL_MIN_WIDTH_PX))
                                .flex_grow(1.)
                                .flex_shrink_0()
                        }
                    })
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
