//! GPUI tests of the Tree tab shortcuts and held modifiers with real keystrokes while the focus is
//! still on the shell, before the first click on the canvas.

use gpui::{Entity, Focusable, KeyUpEvent, Keystroke, Modifiers, TestAppContext};
use pob_core::Game;
use rubigo::TextInput;

use super::{Opened, TestResult, hover_node, open_rich, open_rich_after_startup, press, settle};
use crate::tabs::TabId;

fn canvas_has_focus(opened: &mut Opened<'_>) -> bool {
    let tab_focus = opened
        .tab
        .read_with(opened.cx, |tab, _| tab.focus_handle.clone());
    opened
        .cx
        .update(|window, cx| tab_focus.contains_focused(window, cx))
}

fn power_shown(opened: &Opened<'_>) -> bool {
    opened.tab.read_with(opened.cx, |tab, _| tab.power.shown())
}

/// Hovers the Brute notable, presses Ctrl+C, and checks the copied node text.
fn copy_hovered_node(opened: &mut Opened<'_>) -> TestResult {
    hover_node(opened, 2)?;
    opened.cx.simulate_keystrokes("ctrl-c");
    let copied = opened.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(
        copied.as_deref(),
        Some("# Brute\n+20 to Strength\n+30 to maximum Life\n")
    );
    Ok(())
}

/// Presses Ctrl+F, checks that the search has the focus, and returns the search input.
fn focus_search_with_ctrl_f(opened: &mut Opened<'_>) -> Entity<TextInput> {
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
    input
}

#[gpui::test]
fn shortcuts_and_modifiers_work_before_the_canvas_has_focus(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        assert!(!canvas_has_focus(&mut opened));
        copy_hovered_node(&mut opened)?;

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
        assert!(power_shown(&opened));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn ctrl_f_focuses_the_search_and_text_keys_stay_in_the_field(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        let input = focus_search_with_ctrl_f(&mut opened);

        // P types in the field instead of toggling Node Power.
        opened.cx.simulate_keystrokes("p");
        settle(opened.cx);
        assert_eq!(
            input.read_with(opened.cx, |input, _| input.text().clone()),
            "p"
        );
        assert!(!power_shown(&opened));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn tree_keys_work_when_the_startup_tab_opens_without_a_canvas_click(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich_after_startup(Game::Poe1, cx)?;
        assert_eq!(
            opened.app.read_with(opened.cx, |app, _| app.active_tab()),
            Some(TabId::Tree)
        );
        assert!(!canvas_has_focus(&mut opened));
        copy_hovered_node(&mut opened)?;
        focus_search_with_ctrl_f(&mut opened);
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn ctrl_m_opens_the_tree_manager_and_the_key_help_names_it(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let opened = open_rich(Game::Poe1, cx)?;
        opened.cx.simulate_keystrokes("ctrl-m");
        settle(opened.cx);
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.spec_manager.is_some())
        );
        assert!(
            crate::tabs::tree::interaction::keys::TREE_KEY_HELP.contains("Ctrl+M manages trees")
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

/// The platform repeats the key-down of a held key with no key-up between; the repeats do not
/// toggle Node Power again.
#[gpui::test]
fn a_held_p_toggles_node_power_once(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let opened = open_rich(Game::Poe1, cx)?;
        opened.cx.simulate_keystrokes("p p p");
        settle(opened.cx);
        assert!(power_shown(&opened), "the repeats do not toggle back");
        opened.cx.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse("p")?,
        });
        press(opened.cx, "p");
        assert!(!power_shown(&opened), "a new press toggles");
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
