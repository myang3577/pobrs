//! The line under the stats that counts what the user has to fix, and the list that it opens.

use gpui::{
    Anchor, Context, IntoElement, MouseButton, Role, ScrollHandle, Window, anchored, deferred, div,
    point, prelude::*, px,
};
use rubigo::{Button, FocusableRow, Icon, IconName, ScrollArea, ScrollAxes, Theme, layers};

use super::Problem;
use crate::sidebar::{SidebarEvent, SidebarPanel};
use crate::widgets::colors;

const LIST_WIDTH_PX: f32 = 500.;
/// The space for the title bar and the header above the list.
const HEIGHT_MARGIN_PX: f32 = 160.;

/// Whether the list is open, and how far the user scrolled it.
#[derive(Default)]
pub(in crate::sidebar) struct ProblemList {
    is_open: bool,
    scroll: ScrollHandle,
}

impl ProblemList {
    /// Closes the list. Returns whether it was open.
    pub(in crate::sidebar) const fn close(&mut self) -> bool {
        std::mem::replace(&mut self.is_open, false)
    }
}

impl SidebarPanel {
    fn toggle_problems(&mut self, cx: &mut Context<Self>) {
        self.problem_list.is_open = !self.problem_list.is_open;
        self.problem_list.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    /// The line `N things to fix`. `None` when nothing is wrong.
    pub(in crate::sidebar) fn render_problem_line(
        &self,
        problems: &[Problem],
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let theme = Theme::get(cx);
        let label = match problems.len() {
            0 => return None,
            1 => "1 thing to fix".to_owned(),
            count => format!("{count} things to fix"),
        };
        let is_open = self.problem_list.is_open;
        let line = div()
            .id("sidebar-problems")
            .debug_selector(|| "sidebar-problems".to_owned())
            .role(Role::Button)
            .aria_label(label.clone())
            .aria_expanded(is_open)
            .focusable_row(theme)
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(14.))
            .py(px(8.))
            .cursor_pointer()
            .hover(|style| style.bg(theme.colors.raised))
            .on_click(cx.listener(|view, _, _, cx| view.toggle_problems(cx)))
            .child(
                Icon::new(IconName::TriangleAlert)
                    .size(px(16.))
                    .color(colors::warn()),
            )
            .child(div().flex_1().child(label))
            .child(
                Icon::new(IconName::ChevronDown)
                    .size(px(16.))
                    .color(theme.colors.text_muted),
            );
        Some(
            div()
                .relative()
                .flex_none()
                .border_t_1()
                .border_color(theme.colors.hairline)
                .when(is_open, |place| {
                    place.child(self.render_problem_list(problems, window, cx))
                })
                .child(line),
        )
    }

    /// The list over the line. A layer under it takes the clicks outside it.
    fn render_problem_list(
        &self,
        problems: &[Problem],
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = Theme::get(cx);
        let view = window.viewport_size();
        let backdrop = div()
            .id("sidebar-problems-backdrop")
            .w(view.width)
            .h(view.height)
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| view.toggle_problems(cx)),
            );
        let list = div()
            .scroll_area(
                "sidebar-problem-list",
                ScrollAxes::Vertical,
                &self.problem_list.scroll,
            )
            .debug_selector(|| "sidebar-problem-list".to_owned())
            .occlude()
            .w(px(LIST_WIDTH_PX))
            .max_h((view.height - px(HEIGHT_MARGIN_PX)).max(px(200.)))
            .flex()
            .flex_col()
            .px(px(14.))
            .py(px(6.))
            .rounded(theme.border.panel_radius)
            .bg(theme.colors.surface)
            .border_1()
            .border_color(theme.colors.border_strong)
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(
                problems
                    .iter()
                    .enumerate()
                    .map(|(index, problem)| render_problem(index, problem, cx)),
            );
        div()
            .absolute()
            .top(px(-4.))
            .left(px(8.))
            .child(
                deferred(anchored().position(point(px(0.), px(0.))).child(backdrop))
                    .with_priority(layers::POPOVER),
            )
            .child(
                deferred(anchored().anchor(Anchor::BottomLeft).child(list))
                    .with_priority(layers::POPOVER),
            )
    }
}

fn render_problem(
    index: usize,
    problem: &Problem,
    cx: &Context<SidebarPanel>,
) -> impl IntoElement + use<> {
    let theme = Theme::get(cx);
    let fix = problem.fix;
    div()
        .debug_selector(move || format!("sidebar-problem-{index}"))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(11.))
        .py(px(8.))
        .when(index > 0, |row| {
            row.border_t_1().border_color(theme.colors.hairline)
        })
        .child(Icon::new(problem.icon).size(px(17.)).color(colors::warn()))
        .child(div().flex_1().min_w_0().child(problem.text.clone()))
        .child(
            Button::new(format!("sidebar-fix-{index}"), problem.action.clone())
                .icon(fix.icon())
                .compact()
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.problem_list.close();
                    cx.emit(SidebarEvent::Fix(fix));
                    cx.notify();
                })),
        )
}
