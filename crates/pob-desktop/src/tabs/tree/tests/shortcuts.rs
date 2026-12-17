//! GPUI tests of the Tree tab shortcuts and held modifiers with real keystrokes while the focus is
//! still on the shell, before the first click on the canvas.

use gpui::{Focusable, Modifiers, TestAppContext};
use pob_core::Game;

use super::{TestResult, hover_node, open_rich, settle};

#[gpui::test]
fn shortcuts_and_modifiers_work_before_the_canvas_has_focus(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        let tab_focus = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.focus_handle.clone());
        assert!(
            !opened
                .cx
                .update(|window, cx| tab_focus.contains_focused(window, cx))
        );

        hover_node(&mut opened, 2)?;
        opened.cx.simulate_keystrokes("ctrl-c");
        let copied = opened.cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(
            copied.as_deref(),
            Some("# Brute\n+20 to Strength\n+30 to maximum Life\n")
        );

        opened.cx.simulate_modifiers_change(Modifiers::control());
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.pointer.held_ctrl)
        );
        opened.cx.simulate_modifiers_change(Modifiers::shift());
        let (held_ctrl, tracing) = opened.tab.read_with(opened.cx, |tab, _| {
            (tab.pointer.held_ctrl, tab.pointer.trace.is_some())
        });
        assert!(!held_ctrl);
        assert!(tracing);
        opened.cx.simulate_modifiers_change(Modifiers::none());
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.pointer.trace.is_none())
        );

        opened.cx.simulate_keystrokes("p");
        settle(opened.cx);
        assert!(opened.tab.read_with(opened.cx, |tab, _| tab.power.shown()));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn ctrl_f_focuses_the_search_and_text_keys_stay_in_the_field(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let opened = open_rich(Game::Poe1, cx)?;
        opened.cx.simulate_keystrokes("ctrl-f");
        let input = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.search_input.clone());
        let search_focus = input.read_with(opened.cx, Focusable::focus_handle);
        assert!(
            opened
                .cx
                .update(|window, _| search_focus.is_focused(window))
        );

        // P types in the field instead of toggling Node Power.
        opened.cx.simulate_keystrokes("p");
        settle(opened.cx);
        assert_eq!(
            input.read_with(opened.cx, |input, _| input.text().clone()),
            "p"
        );
        assert!(!opened.tab.read_with(opened.cx, |tab, _| tab.power.shown()));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
