//! The pointer and the keyboard focus of a cell with a stat-diff preview: either one shows the
//! preview, as upstream shows it on hover and on focus.

use gpui::{Context, Div, InteractiveElement, Stateful, StatefulInteractiveElement, Window};

use crate::widgets::input::focus_within::FocusWithin;

/// Whether the pointer or the focus is on a cell with a preview of the view `T`.
pub(crate) struct PreviewTrigger<T> {
    focus: FocusWithin,
    pointer: bool,
    focused: bool,
    get: fn(&mut T) -> &mut Self,
    show: fn(&mut T, bool, &mut Context<T>),
}

impl<T: 'static> PreviewTrigger<T> {
    /// The trigger that `get` returns. A change calls `show` with whether the preview shows.
    pub(crate) fn new(
        get: fn(&mut T) -> &mut Self,
        show: fn(&mut T, bool, &mut Context<T>),
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> Self {
        let focus = FocusWithin::new(window, cx, move |view: &mut T, focused, cx| {
            let trigger = get(view);
            trigger.focused = focused;
            let shows = trigger.shows();
            show(view, shows, cx);
        });
        Self {
            focus,
            pointer: false,
            focused: false,
            get,
            show,
        }
    }

    /// `cell` as the cell of the trigger: the pointer on it and the focus of its control show the
    /// preview.
    pub(crate) fn track(&self, cell: Stateful<Div>, cx: &Context<T>) -> Stateful<Div> {
        let (get, show) = (self.get, self.show);
        cell.track_focus(&self.focus.handle).on_hover(cx.listener(
            move |view, hovered: &bool, _, cx| {
                let trigger = get(view);
                trigger.pointer = *hovered;
                let shows = trigger.shows();
                show(view, shows, cx);
            },
        ))
    }

    /// Whether the preview shows.
    pub(crate) const fn shows(&self) -> bool {
        self.pointer || self.focused
    }
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, FocusHandle, IntoElement, Modifiers, Render, TestAppContext, Window, div, point,
        prelude::*, px,
    };

    use super::PreviewTrigger;

    /// A cell with a preview and a focusable control in it.
    struct Cell {
        trigger: PreviewTrigger<Self>,
        control: FocusHandle,
        shows: bool,
    }

    impl Cell {
        fn show(&mut self, shows: bool, cx: &mut Context<Self>) {
            self.shows = shows;
            cx.notify();
        }
    }

    impl Render for Cell {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.trigger
                .track(div().id("cell").size_8(), cx)
                .child(div().track_focus(&self.control).size_4())
        }
    }

    #[gpui::test]
    fn the_focus_of_the_control_shows_the_preview_until_both_leave(cx: &mut TestAppContext) {
        let (cell, cx) = cx.add_window_view(|window, cx| Cell {
            trigger: PreviewTrigger::new(
                |cell: &mut Cell| &mut cell.trigger,
                Cell::show,
                window,
                cx,
            ),
            control: cx.focus_handle(),
            shows: false,
        });
        let settle = |cx: &mut gpui::VisualTestContext| {
            cx.run_until_parked();
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
        };
        cx.update(|window, _| window.activate_window());
        settle(cx);
        let control = cell.read_with(cx, |cell, _| cell.control.clone());
        cx.update(|window, cx| window.focus(&control, cx));
        settle(cx);
        assert!(
            cell.read_with(cx, |cell, _| cell.shows),
            "the focus shows it"
        );

        cx.simulate_mouse_move(point(px(24.), px(24.)), None, Modifiers::none());
        cx.update(Window::blur);
        settle(cx);
        assert!(
            cell.read_with(cx, |cell, _| cell.shows),
            "the pointer keeps it"
        );

        cx.simulate_mouse_move(point(px(300.), px(300.)), None, Modifiers::none());
        settle(cx);
        assert!(!cell.read_with(cx, |cell, _| cell.shows));
    }
}
