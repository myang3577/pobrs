//! GPUI tests of the Tree tab shortcuts and held modifiers with real keystrokes while the focus is
//! still on the shell, before the first click on the canvas.

use gpui::{Entity, Focusable, Modifiers, TestAppContext};
use pob_core::Game;
use rubigo::TextInput;

use super::{
    Opened, TestResult, active_spec, add_bossing_spec, focus_tab, hover_node, open_rich,
    open_rich_after_startup, settle,
};
use crate::tabs::TabId;

fn canvas_has_focus(opened: &mut Opened<'_>) -> bool {
    let tab_focus = opened
        .tab
        .read_with(opened.cx, |tab, _| tab.focus_handle.clone());
    opened
        .cx
        .update(|window, cx| tab_focus.contains_focused(window, cx))
}

/// Hovers the Brute notable, presses Mod+C, and checks the copied node text.
fn copy_hovered_node(opened: &mut Opened<'_>) -> TestResult {
    hover_node(opened, 2)?;
    opened.cx.simulate_keystrokes("secondary-c");
    let copied = opened.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(
        copied.as_deref(),
        Some("# Brute\n+20 to Strength\n+30 to maximum Life\n")
    );
    Ok(())
}

/// Presses Mod+F, checks that the search has the focus, and returns the search input.
fn focus_search_with_mod_f(opened: &mut Opened<'_>) -> Entity<TextInput> {
    opened.cx.simulate_keystrokes("secondary-f");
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
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn ctrl_f_focuses_the_search_and_text_keys_stay_in_the_field(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        let input = focus_search_with_mod_f(&mut opened);

        // Letters type in the field.
        opened.cx.simulate_keystrokes("p");
        settle(opened.cx);
        assert_eq!(
            input.read_with(opened.cx, |input, _| input.text().clone()),
            "p"
        );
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
        focus_search_with_mod_f(&mut opened);
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn the_dropped_upstream_keys_do_nothing_on_the_tree(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        add_bossing_spec(&mut opened);
        let spec = active_spec(&opened);
        let search_focus = opened.tab.read_with(opened.cx, |tab, cx| {
            tab.search_input.read(cx).focus_handle(cx)
        });
        focus_tab(&mut opened);
        opened.cx.simulate_keystrokes("ctrl-m up down /");
        settle(opened.cx);
        assert!(
            !opened
                .tab
                .read_with(opened.cx, |tab, _| tab.spec_manager.is_some())
        );
        assert_eq!(active_spec(&opened), spec);
        assert!(
            !opened
                .cx
                .update(|window, _| search_focus.is_focused(window))
        );
        assert!(
            !crate::tabs::tree::interaction::keys::TREE_KEY_HELP.contains("Ctrl+M"),
            "the key help names no dropped key"
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn focus_node_zooms_to_node_and_sets_exact_node_id_search(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let opened = open_rich(Game::Poe1, cx)?;
        opened
            .tab
            .update(opened.cx, |tab, cx| tab.focus_node(2, cx));
        settle(opened.cx);
        let (query, matches, input_text) = opened.tab.read_with(opened.cx, |tab, cx| {
            (
                tab.search.query().to_owned(),
                tab.search.matches().to_vec(),
                tab.search_input.read(cx).text().to_string(),
            )
        });
        assert_eq!(query, "2");
        assert_eq!(input_text, "2");
        assert_eq!(matches, vec![2]);
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
