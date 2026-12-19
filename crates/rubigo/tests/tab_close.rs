//! The close button of a tab.

use gpui::{Context, IntoElement, Modifiers, Render, TestAppContext, Window, prelude::*, px};
use rubigo::{Tab, Tabs};

struct ClosableTabs {
    selected: usize,
    closed: Vec<usize>,
    label: &'static str,
}

impl Default for ClosableTabs {
    fn default() -> Self {
        Self {
            selected: 0,
            closed: Vec::new(),
            label: "Build",
        }
    }
}

impl Render for ClosableTabs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Tabs::new("tabs").h(px(26.)).children((0..2).map(|index| {
            Tab::new(format!("tab-{index}"), format!("{} {index}", self.label))
                .w(px(120.))
                .selected(self.selected == index)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected = index;
                    cx.notify();
                }))
                .on_close(cx.listener(move |this, _, _, cx| {
                    this.closed.push(index);
                    cx.notify();
                }))
        }))
    }
}

#[gpui::test]
fn the_close_button_closes_the_tab_without_selecting_it(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|_, _| ClosableTabs::default());

    let close = cx.debug_bounds("tab-1-close");
    assert!(close.is_some(), "a closable tab shows a close button");
    let close = close.unwrap_or_default();
    cx.simulate_click(close.center(), Modifiers::default());
    assert_eq!(
        view.read_with(cx, |view, _| (view.selected, view.closed.clone())),
        (0, vec![1])
    );

    let tab = cx.debug_bounds("tab-1").unwrap_or_default();
    cx.simulate_click(
        tab.origin + gpui::point(px(4.), px(4.)),
        Modifiers::default(),
    );
    assert_eq!(
        view.read_with(cx, |view, _| (view.selected, view.closed.clone())),
        (1, vec![1])
    );
}

#[gpui::test]
fn a_long_label_keeps_the_close_button_in_the_tab(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (_, cx) = cx.add_window_view(|_, _| ClosableTabs {
        label: "Righteous Fire Chieftain for Mapping and for Pinnacle Bosses",
        ..ClosableTabs::default()
    });

    let tab = cx.debug_bounds("tab-1");
    let close = cx.debug_bounds("tab-1-close");
    assert!(
        tab.is_some() && close.is_some(),
        "the tab and its close button"
    );
    let (tab, close) = (tab.unwrap_or_default(), close.unwrap_or_default());
    assert!(
        close.left() >= tab.left() && close.right() <= tab.right(),
        "the close button {close:?} is in the tab {tab:?}"
    );
}
