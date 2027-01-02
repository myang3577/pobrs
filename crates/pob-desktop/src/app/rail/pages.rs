//! The pages on the rail: Build with the pages of the open build, Atlas, Database, and Overlay.
//! The app buttons are under them.

use gpui::{
    AnyElement, Div, FontWeight, IntoElement, Role, SharedString, Stateful, Styled, WeakEntity, div,
};
use gpui::{prelude::*, px};
use rubigo::{Button, FocusableRow, Icon, IconName, TextTooltip, Theme};

use super::{Page, RailState, ToolId, UpdateButton, dirty_dot, menu};
use crate::actions::ToggleSidebar;
use crate::app::DesktopApp;
use crate::widgets::context_menu::{mod_key, object_menu};

/// The space before the line beside the pages of a build. It puts the line under the icon of Build.
const LINE_INDENT_PX: f32 = 18.;

/// Renders the two tools, with the pages of the build under the open Build tool, and the pages
/// without a document.
pub(super) fn render_pages(
    state: &RailState<'_>,
    app: &WeakEntity<DesktopApp>,
    theme: &Theme,
) -> Vec<AnyElement> {
    let mut rows = vec![render_tool(ToolId::Builds, state, app, theme)];
    if state.tool == Some(ToolId::Builds) {
        rows.push(render_build_pages(state, app, theme).into_any_element());
    }
    rows.push(render_tool(ToolId::Atlas, state, app, theme));
    let pages = std::iter::once(Page::Database).chain(Page::OVERLAY);
    rows.extend(pages.map(|page| render_page(page, state, app, theme).into_any_element()));
    rows
}

/// The pages of a build, beside a line from the icon of Build. The collapsed rail has no room for
/// the line.
fn render_build_pages(state: &RailState<'_>, app: &WeakEntity<DesktopApp>, theme: &Theme) -> Div {
    let page = |page| render_page(page, state, app, theme);
    let groups = Page::BUILD_GROUPS.iter().flat_map(|group| {
        let line = div()
            .flex_none()
            .h(px(1.))
            .my(px(5.))
            .bg(theme.colors.hairline)
            .into_any_element();
        std::iter::once(line).chain(group.iter().map(|&entry| page(entry).into_any_element()))
    });
    div()
        .debug_selector(|| "rail-build-pages".to_owned())
        .flex()
        .flex_none()
        .flex_col()
        .gap(px(2.))
        .mb(px(8.))
        .when(state.expanded, |pages| {
            pages
                .ml(px(LINE_INDENT_PX))
                .pl(px(7.))
                .border_l_1()
                .border_color(theme.colors.hairline)
        })
        .child(page(Page::Builds))
        .children(groups)
}

/// A row of the rail with an icon, and a label while the rail is expanded.
fn row(
    id: &'static str,
    label: &'static str,
    icon: impl IntoElement,
    selected: bool,
    expanded: bool,
    theme: &Theme,
) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .aria_label(label)
        .focusable_row(theme)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .h(px(34.))
        .px(px(10.))
        .rounded(theme.border.radius)
        .whitespace_nowrap()
        .cursor_pointer()
        .text_color(if selected {
            theme.colors.text
        } else {
            theme.colors.text_muted
        })
        .hover(|style| style.bg(theme.colors.raised).text_color(theme.colors.text))
        .child(icon)
        .when(expanded, |row| row.child(label))
}

/// Shows `text` while the pointer is on `row`.
pub(crate) fn with_tooltip(row: Stateful<Div>, text: impl Into<SharedString>) -> Stateful<Div> {
    let text = text.into();
    row.tooltip(move |_, cx| cx.new(|_| TextTooltip(text.clone())).into())
}

fn render_tool(
    tool: ToolId,
    state: &RailState<'_>,
    app: &WeakEntity<DesktopApp>,
    theme: &Theme,
) -> AnyElement {
    let is_open = state.tool == Some(tool);
    let (is_dirty, page, icon, tooltip) = match tool {
        ToolId::Builds => (
            state.builds_dirty,
            Page::Builds,
            IconName::Swords,
            tool.label().into(),
        ),
        ToolId::Atlas => (
            state.atlas_dirty,
            Page::Atlas,
            Page::Atlas.icon(),
            Page::Atlas.tooltip(),
        ),
    };
    let icon = div()
        .relative()
        .child(Icon::new(icon).size(px(18.)).color(page.hue()))
        .when(is_dirty, |icon| {
            icon.child(dirty_dot(tool.dirty_debug_id()))
        });
    let click_app = app.clone();
    let (id, label) = (tool.rail_id(), tool.label());
    let entry = row(id, label, icon, is_open, state.expanded, theme)
        .role(Role::Link)
        .aria_selected(is_open)
        .font_weight(FontWeight::SEMIBOLD)
        .when(tool == ToolId::Atlas && is_open, |entry| {
            entry.bg(theme.colors.raised)
        })
        .on_click(move |_, window, cx| {
            let _ = click_app.update(cx, |app, cx| app.click_rail_tool(tool, window, cx));
        })
        .when(!state.expanded, |entry| with_tooltip(entry, tooltip));
    let menu_app = app.clone();
    object_menu(tool.menu_id(), entry, move |_, cx| {
        menu::rail_item_menu(tool, &menu_app, cx)
    })
    .into_any_element()
}

fn render_page(
    page: Page,
    state: &RailState<'_>,
    app: &WeakEntity<DesktopApp>,
    theme: &Theme,
) -> impl IntoElement {
    let active = state.active == Some(page);
    let app = app.clone();
    let icon = Icon::new(page.icon()).size(px(18.)).color(page.hue());
    let (id, label) = (page.debug_id(), page.label());
    let entry = row(id, label, icon, active, state.expanded, theme);
    with_tooltip(entry, page.tooltip())
        .role(Role::Link)
        .aria_selected(active)
        .when(active, |entry| {
            entry
                .bg(theme.colors.raised)
                .font_weight(FontWeight::SEMIBOLD)
        })
        // These pages are beside the tools, and not under them.
        .when(matches!(page, Page::Database | Page::Overlay), |entry| {
            entry.font_weight(FontWeight::SEMIBOLD)
        })
        .on_click(move |_, window, cx| {
            let _ = app.update(cx, |app, cx| {
                if !app.has_open_modal(cx) {
                    app.open_page(page, window, cx);
                }
            });
        })
}

/// The update button while an update waits, then Agent and About, and the button that collapses or
/// expands the rail.
pub(super) fn render_app_buttons(
    state: &RailState<'_>,
    app: &WeakEntity<DesktopApp>,
    theme: &Theme,
) -> Div {
    let expanded = state.expanded;
    let agent_app = app.clone();
    let about_app = app.clone();
    let muted_icon = |icon| Icon::new(icon).size(px(18.)).color(theme.colors.text_muted);
    let agent = row(
        "rail-agent",
        "Agent",
        muted_icon(IconName::Bot),
        false,
        expanded,
        theme,
    );
    let agent = with_tooltip(agent, "Connect an AI agent")
        .role(Role::Button)
        .when(expanded, Styled::flex_1)
        .on_click(move |_, window, cx| {
            let _ = agent_app.update(cx, |app, cx| app.open_agent(window, cx));
        });
    let about = Button::new("rail-about", "About pobrs")
        .icon_only(IconName::Info)
        .on_click(move |_, _, cx| {
            let _ = about_app.update(cx, DesktopApp::toggle_about);
        });
    let (toggle_icon, toggle_name) = if expanded {
        (IconName::PanelLeftClose, "Collapse sidebar")
    } else {
        (IconName::PanelLeftOpen, "Expand sidebar")
    };
    let toggle = row(
        "rail-toggle",
        "Collapse",
        muted_icon(toggle_icon),
        false,
        expanded,
        theme,
    );
    let toggle = with_tooltip(toggle, format!("{toggle_name} {}", mod_key("B")))
        .role(Role::Button)
        .aria_label(toggle_name)
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleSidebar), cx));
    div()
        .flex()
        .flex_none()
        .flex_col()
        .gap(px(6.))
        .pt(px(8.))
        .children(state.update.map(UpdateButton::render))
        .child(
            div()
                .flex()
                .when(!expanded, Styled::flex_col)
                .items_center()
                .gap(px(4.))
                .child(agent)
                .child(about),
        )
        .child(toggle)
}
