//! The page rail: the pages of the open game, and the button that expands it to a side panel.

use gpui::{App, FontWeight, IntoElement, Role, SharedString, WeakEntity, div, prelude::*, px};
use pob_session::BuildView;
use rubigo::{Button, FocusableRow, Icon, IconName, TextTooltip, Theme};

use super::{EXPANDED_PAGE_RAIL_WIDTH_PX, PAGE_RAIL_WIDTH_PX, Page, dirty_dot, menu};
use crate::app::DesktopApp;
use crate::tabs::TabId;
use crate::widgets::context_menu::{mod_key, object_menu};

/// What the page rail shows.
pub(in crate::app) struct PageRailState<'a> {
    /// The open page. An open page that is not on the rail selects none.
    pub active: Option<Page>,
    /// Whether the rail shows as a side panel with names and counts in rows.
    pub expanded: bool,
    /// Whether the open build has unsaved changes.
    pub builds_dirty: bool,
    /// Whether the open atlas tree has unsaved changes.
    pub atlas_dirty: bool,
    /// The open build, for the counts of the side panel.
    pub build: Option<&'a BuildView>,
}

impl PageRailState<'_> {
    const fn dirty_dot_of(&self, page: Page) -> Option<&'static str> {
        match page {
            Page::Builds if self.builds_dirty => Some("rail-dirty-builds"),
            Page::Atlas if self.atlas_dirty => Some("rail-dirty-atlas"),
            Page::Builds | Page::Atlas | Page::Crafting | Page::Tab(_) => None,
        }
    }

    /// The count of `page` in the side panel.
    fn count(&self, page: Page) -> Option<String> {
        let build = self.build?;
        let count = match page {
            Page::Tab(TabId::Tree) => {
                let counts = build.allocation_counts.as_ref()?;
                return Some(format!("{}/{}", counts.budget_points, counts.max_points));
            }
            Page::Tab(TabId::Items) => build.items.len(),
            Page::Tab(TabId::Skills) => build.skills.len(),
            Page::Tab(TabId::Configuration) => build.config.len(),
            Page::Builds | Page::Atlas | Page::Crafting | Page::Tab(_) => return None,
        };
        (count > 0).then(|| count.to_string())
    }
}

/// Renders the page rail.
pub(in crate::app) fn render_page_rail(
    state: &PageRailState<'_>,
    app: &WeakEntity<DesktopApp>,
    cx: &App,
) -> impl IntoElement + use<> {
    let theme = Theme::get(cx);
    let mut rail = div()
        .id("page-rail")
        .debug_selector(|| "page-rail".to_owned())
        .role(Role::Navigation)
        .aria_label("Pages")
        .flex()
        .flex_none()
        .flex_col()
        .h_full()
        .w(px(if state.expanded {
            EXPANDED_PAGE_RAIL_WIDTH_PX
        } else {
            PAGE_RAIL_WIDTH_PX
        }))
        .px(px(6.))
        .py(px(8.))
        .gap(px(2.))
        .overflow_y_scroll()
        .bg(theme.colors.surface)
        .border_r_1()
        .border_color(theme.colors.hairline);
    for (index, group) in Page::GROUPS.into_iter().enumerate() {
        if index > 0 {
            rail = rail.child(
                div()
                    .flex_none()
                    .h(px(1.))
                    .my(px(6.))
                    .mx(px(if state.expanded { 0. } else { 13. }))
                    .bg(theme.colors.hairline),
            );
        }
        rail = rail.children(
            group
                .iter()
                .map(|&page| render_page(page, state, app, theme)),
        );
    }
    rail.child(div().flex_1())
        .child(render_expand_button(state.expanded, app))
}

fn render_expand_button(expanded: bool, app: &WeakEntity<DesktopApp>) -> impl IntoElement {
    let (label, icon) = if expanded {
        ("Collapse the page rail", IconName::PanelLeftClose)
    } else {
        ("Expand the page rail", IconName::PanelLeftOpen)
    };
    let app = app.clone();
    div()
        .flex()
        .flex_none()
        .pt(px(6.))
        .when(!expanded, Styled::justify_center)
        .child(
            Button::new("rail-expand", label)
                .icon_only(icon)
                .tooltip(format!("{label} ({})", mod_key("B")))
                .on_click(move |_, _, cx| {
                    let _ = app.update(cx, DesktopApp::toggle_page_rail);
                }),
        )
}

fn render_page(
    page: Page,
    state: &PageRailState<'_>,
    app: &WeakEntity<DesktopApp>,
    theme: &Theme,
) -> impl IntoElement {
    let active = state.active == Some(page);
    let expanded = state.expanded;
    let tooltip = page.tooltip();
    let click_app = app.clone();
    let icon = div()
        .relative()
        .child(
            Icon::new(page.icon())
                .size(px(if expanded { 18. } else { 21. }))
                .color(page.hue()),
        )
        .children(state.dirty_dot_of(page).map(dirty_dot));
    let count = expanded.then(|| state.count(page)).flatten();
    let entry = div()
        .id(page.debug_id())
        .debug_selector(move || page.debug_id().to_owned())
        .role(Role::Link)
        .aria_label(page.label())
        .aria_selected(active)
        .focusable_row(theme)
        .flex()
        .flex_none()
        .items_center()
        .rounded(theme.border.radius)
        .whitespace_nowrap()
        .cursor_pointer()
        .text_color(if active {
            theme.colors.text
        } else {
            theme.colors.text_muted
        })
        .when(active, |entry| {
            entry
                .bg(theme.colors.raised)
                .font_weight(FontWeight::SEMIBOLD)
        })
        .hover(|style| style.bg(theme.colors.raised).text_color(theme.colors.text))
        .tooltip(move |_, cx| {
            let text = tooltip.clone();
            cx.new(|_| TextTooltip(text)).into()
        })
        .on_click(move |_, window, cx| {
            let _ = click_app.update(cx, |app, cx| app.click_rail_page(page, window, cx));
        })
        .child(icon)
        .map(|entry| {
            if expanded {
                entry
                    .gap(px(10.))
                    .px(px(10.))
                    .py(px(8.))
                    .text_size(px(14.))
                    .child(page.label())
                    .children(count.map(|count| render_count(page, count, theme)))
            } else {
                entry
                    .flex_col()
                    .gap(px(4.))
                    .pt(px(7.))
                    .pb(px(5.))
                    .text_size(px(13.))
                    .line_height(px(15.))
                    .child(page.label())
            }
        });
    let Some(tool) = page.tool() else {
        return entry.into_any_element();
    };
    let menu_app = app.clone();
    object_menu(tool.menu_id(), entry, move |_, cx| {
        menu::rail_item_menu(tool, &menu_app, cx)
    })
    .into_any_element()
}

fn render_count(page: Page, count: String, theme: &Theme) -> impl IntoElement {
    div()
        .debug_selector(move || format!("{}-count", page.debug_id()))
        .ml_auto()
        .text_size(px(13.))
        .font_weight(FontWeight::NORMAL)
        .text_color(theme.colors.text_muted)
        .child(SharedString::from(count))
}
