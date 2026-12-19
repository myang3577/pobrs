//! GPUI interaction tests for Shift path tracing, weapon-set clicks, hover stat diffs, copy,
//! tooltip hiding, saved camera debounce, mastery selector, socket popover, and node choices.

use std::time::Duration;

use gpui::{Focusable, Modifiers, MouseButton, TestAppContext};
use pob_core::Game;

use super::{
    TestResult, allocated, click_node, focus_tab, hover_node, node_position, open_rich, settle,
};
use crate::tabs::tree::choices::note::wrap_selection;
use crate::tabs::tree::{ClearPointer, CopyNode};

#[gpui::test]
fn hover_loads_stat_diffs_refund_marks_and_ctrl_d_toggles_visibility(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        opened.session.update(opened.cx, |session, cx| {
            session.run_edit(|session| session.allocate_passive_nodes(&[2, 3], 0), cx);
        });
        settle(opened.cx);

        hover_node(&mut opened, 2)?;
        opened
            .cx
            .background_executor
            .advance_clock(Duration::from_millis(120));
        settle(opened.cx);

        let (has_preview, has_alone, refund_len) = opened.tab.read_with(opened.cx, |tab, _| {
            (
                tab.diff.preview().is_some(),
                tab.diff.alone().is_some(),
                tab.marks.refund.len(),
            )
        });
        assert!(has_preview);
        assert!(has_alone);
        assert!(refund_len >= 2);

        focus_tab(&mut opened);
        opened.cx.simulate_keystrokes("ctrl-d");
        settle(opened.cx);
        assert!(
            !opened
                .tab
                .read_with(opened.cx, |tab, _| tab.diff.show_diffs())
        );
        assert!(!opened.session.read_with(opened.cx, |session, _| {
            session
                .build()
                .is_none_or(|b| b.view_state.tree_view.show_stat_differences)
        }));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn ctrl_c_copies_hovered_notable_and_skips_socket(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        hover_node(&mut opened, 2)?;
        focus_tab(&mut opened);
        opened.cx.dispatch_action(CopyNode);
        settle(opened.cx);

        let copied = opened.cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(
            copied.as_deref(),
            Some("# Brute\n+20 to Strength\n+30 to maximum Life\n")
        );

        hover_node(&mut opened, 5)?;
        assert_eq!(
            opened
                .tab
                .read_with(opened.cx, crate::tabs::tree::TreeTab::hovered_copy_text),
            None
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn shift_trace_follows_traced_route_and_allocates_on_click(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        opened.tab.update(opened.cx, |tab, cx| {
            tab.update_modifiers(Modifiers::shift(), cx);
        });
        let pos4 = node_position(&opened, 4)?;
        let pos3 = node_position(&opened, 3)?;
        opened
            .cx
            .simulate_mouse_move(pos4, None, Modifiers::shift());
        settle(opened.cx);
        opened
            .cx
            .simulate_mouse_move(pos3, None, Modifiers::shift());
        settle(opened.cx);

        let (tracing, path) = opened.tab.read_with(opened.cx, |tab, _| {
            (tab.marks.tracing, tab.marks.path.clone())
        });
        assert!(tracing);
        assert_eq!(path, vec![4, 3]);

        click_node(&mut opened, 3, MouseButton::Left, Modifiers::shift())?;
        let alloc = allocated(&opened);
        assert!(alloc.contains(&4));
        assert!(alloc.contains(&3));
        assert!(!alloc.contains(&2));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn poe2_ctrl_shift_click_allocates_into_weapon_sets(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe2, cx)?;
        let mods = Modifiers {
            control: true,
            shift: true,
            ..Modifiers::none()
        };
        click_node(&mut opened, 2, MouseButton::Left, mods)?;
        let ws1 = opened.session.read_with(opened.cx, |session, _| {
            session
                .build()
                .map_or_else(Vec::new, |b| b.weapon_set_nodes[0].clone())
        });
        assert!(ws1.contains(&2));

        click_node(&mut opened, 3, MouseButton::Right, mods)?;
        let ws2 = opened.session.read_with(opened.cx, |session, _| {
            session
                .build()
                .map_or_else(Vec::new, |b| b.weapon_set_nodes[1].clone())
        });
        assert!(ws2.contains(&3));
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn mastery_selector_and_socket_popover_open_on_expected_clicks(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        opened.session.update(opened.cx, |session, cx| {
            session.run_edit(|session| session.allocate_passive_nodes(&[2], 0), cx);
        });
        settle(opened.cx);

        click_node(&mut opened, 6, MouseButton::Left, Modifiers::none())?;
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.mastery.is_open())
        );
        assert!(!allocated(&opened).contains(&6));

        opened.tab.update(opened.cx, |tab, cx| {
            tab.mastery.close();
            cx.notify();
        });
        click_node(&mut opened, 5, MouseButton::Right, Modifiers::none())?;
        assert!(
            !opened
                .tab
                .read_with(opened.cx, |tab, _| tab.socket_popover.is_open())
        );

        opened.session.update(opened.cx, |session, cx| {
            session.run_edit(|session| session.allocate_passive_nodes(&[5], 0), cx);
        });
        settle(opened.cx);
        click_node(&mut opened, 5, MouseButton::Right, Modifiers::none())?;
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.socket_popover.is_open())
        );

        focus_tab(&mut opened);
        opened.cx.dispatch_action(ClearPointer);
        settle(opened.cx);
        assert!(
            !opened
                .tab
                .read_with(opened.cx, |tab, _| tab.socket_popover.is_open())
        );
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn poe2_attribute_picker_and_node_note_modal_work(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe2, cx)?;
        click_node(&mut opened, 4, MouseButton::Left, Modifiers::none())?;
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.choices.attribute.target.is_open())
        );
        opened.tab.update(opened.cx, |tab, cx| {
            tab.choices.attribute.target.close();
            cx.notify();
        });

        click_node(&mut opened, 4, MouseButton::Right, Modifiers::shift())?;
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.choices.note.target.is_open())
        );
        let input = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.choices.note.input().clone());
        input.update_in(opened.cx, |field, window, cx| {
            field.set_text("Swap here at level 60", cx);
            field.set_selection(0..4, window, cx);
        });
        opened
            .cx
            .update(|window, cx| wrap_selection(&input, "<b>", window, cx));
        let (text, selection) = input.read_with(opened.cx, |field, _| {
            (field.text().to_string(), field.selection())
        });
        assert_eq!(text, "<b>{Swap} here at level 60");
        assert_eq!(selection, 9..9);
        assert!(
            opened
                .cx
                .update(|window, cx| { input.read(cx).focus_handle(cx).is_focused(window) })
        );

        // Tree tab letter shortcuts (`p` toggles Node Power) must not take keys from the note.
        settle(opened.cx);
        opened.cx.simulate_keystrokes("p");
        let text = input.read_with(opened.cx, |field, _| field.text().to_string());
        assert_eq!(text, "<b>{Swap}p here at level 60");
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn ctrl_and_shift_tooltip_hiding_and_saved_camera_debounce(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        hover_node(&mut opened, 2)?;
        assert!(
            !opened
                .tab
                .read_with(opened.cx, |tab, _| tab.pointer.held_ctrl)
        );

        opened.tab.update(opened.cx, |tab, cx| {
            tab.update_modifiers(Modifiers::control(), cx);
        });
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.pointer.held_ctrl)
        );
        opened.tab.update(opened.cx, |tab, cx| {
            tab.update_modifiers(Modifiers::shift(), cx);
        });
        assert!(
            !opened
                .tab
                .read_with(opened.cx, |tab, _| tab.pointer.held_ctrl)
        );
        assert!(
            opened
                .tab
                .read_with(opened.cx, |tab, _| tab.pointer.held_shift)
        );

        focus_tab(&mut opened);
        opened.tab.update(opened.cx, |tab, cx| {
            tab.view.pan(120.0, -40.0);
            tab.on_camera_changed(cx);
            cx.notify();
        });
        opened
            .cx
            .background_executor
            .advance_clock(Duration::from_millis(450));
        settle(opened.cx);
        let saved_view = opened.session.read_with(opened.cx, |session, _| {
            session.build().map(|b| b.view_state.tree_view.clone())
        });
        let saved_view = saved_view.ok_or("no build")?;
        assert!(saved_view.zoom_x.abs() > 0.0 || saved_view.zoom_y.abs() > 0.0);
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
