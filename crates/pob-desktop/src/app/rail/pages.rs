//! The pages on the rail: Build with the pages of the open build, and Atlas. The app buttons are
//! under them.

use gpui::{AnyElement, Div, FontWeight, IntoElement, Role, Stateful, WeakEntity, div};
use gpui::{prelude::*, px};
use rubigo::{Button, FocusableRow, Icon, IconName, TextTooltip, Theme};

use super::{Page, RailState, ToolId, UpdateButton, dirty_dot, menu};
use crate::app::DesktopApp;
use crate::widgets::context_menu::object_menu;

/// The space before the line beside the pages of a build. It puts the line under the icon of Build.
const LINE_INDENT_PX: f32 = 18.;

/// Renders the two tools, with the pages of the build under the open Build tool.
pub(super) fn render_pages(
    state: &RailState<'_>,
    app: &WeakEntity<DesktopApp>,
    theme: &Theme,
) -> Vec<AnyElement> {
    let mut rows = vec![render_tool(ToolId::Builds, state, app, theme)];
    if state.tool == ToolId::Builds {
        rows.push(render_build_pages(state, app, theme).into_any_element());
    }
    rows.push(render_tool(ToolId::Atlas, state, app, theme));
    rows
}

/// The pages of a build, beside a line from the icon of Build.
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
        .ml(px(LINE_INDENT_PX))
        .pl(px(7.))
        .mb(px(8.))
        .border_l_1()
        .border_color(theme.colors.hairline)
        .child(page(Page::Builds))
        .children(groups)
}

/// A row of the rail with an icon and a label.
fn row(
    id: &'static str,
    label: &'static str,
    icon: impl IntoElement,
    selected: bool,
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
        .child(label)
}

fn render_tool(
    tool: ToolId,
    state: &RailState<'_>,
    app: &WeakEntity<DesktopApp>,
    theme: &Theme,
) -> AnyElement {
    let is_open = state.tool == tool;
    let (is_dirty, icon) = match tool {
        ToolId::Builds => (state.builds_dirty, IconName::Swords),
        ToolId::Atlas => (state.atlas_dirty, Page::Atlas.icon()),
    };
    let icon = div()
        .relative()
        .child(Icon::new(icon).size(px(18.)).color(if is_open {
            theme.colors.text
        } else {
            theme.colors.text_muted
        }))
        .when(is_dirty, |icon| {
            icon.child(dirty_dot(tool.dirty_debug_id()))
        });
    let click_app = app.clone();
    let entry = row(tool.rail_id(), tool.label(), icon, is_open, theme)
        .role(Role::Link)
        .aria_selected(is_open)
        .font_weight(FontWeight::SEMIBOLD)
        .when(tool == ToolId::Atlas && is_open, |entry| {
            entry.bg(theme.colors.raised)
        })
        .on_click(move |_, window, cx| {
            let _ = click_app.update(cx, |app, cx| app.click_rail_tool(tool, window, cx));
        });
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
    let tooltip = page.tooltip();
    let app = app.clone();
    let icon = Icon::new(page.icon()).size(px(18.)).color(page.hue());
    row(page.debug_id(), page.label(), icon, active, theme)
        .role(Role::Link)
        .aria_selected(active)
        .when(active, |entry| {
            entry
                .bg(theme.colors.raised)
                .font_weight(FontWeight::SEMIBOLD)
        })
        .tooltip(move |_, cx| {
            let text = tooltip.clone();
            cx.new(|_| TextTooltip(text)).into()
        })
        .on_click(move |_, window, cx| {
            let _ = app.update(cx, |app, cx| {
                if !app.has_open_modal(cx) {
                    app.open_page(page, window, cx);
                }
            });
        })
}

/// The update button while an update waits, then Agent and About.
pub(super) fn render_app_buttons(
    update: Option<&UpdateButton>,
    app: &WeakEntity<DesktopApp>,
    theme: &Theme,
) -> Div {
    let agent = app.clone();
    let about = app.clone();
    let icon = Icon::new(IconName::Bot)
        .size(px(18.))
        .color(theme.colors.text_muted);
    div()
        .flex()
        .flex_none()
        .flex_col()
        .gap(px(6.))
        .pt(px(8.))
        .children(update.map(UpdateButton::render))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(
                    row("rail-agent", "Agent", icon, false, theme)
                        .role(Role::Button)
                        .flex_1()
                        .tooltip(|_, cx| {
                            let text = "Connect an agent and see its changes";
                            cx.new(|_| TextTooltip(text.into())).into()
                        })
                        .on_click(move |_, window, cx| {
                            let _ = agent.update(cx, |app, cx| app.open_agent(window, cx));
                        }),
                )
                .child(
                    Button::new("rail-about", "About pobrs")
                        .icon_only(IconName::Info)
                        .on_click(move |_, _, cx| {
                            let _ = about.update(cx, DesktopApp::toggle_about);
                        }),
                ),
        )
}
