//! Alt-lock for the passive tree tooltip: holding Alt freezes the open tooltip and its anchor so
//! the pointer can move into it without closing or replacing it, and releasing Alt, pressing
//! Escape, or deactivating the window unlocks it.

use gpui::{Modifiers, Pixels, Point, TestAppContext, VisualTestContext, point, px};

use super::{TestResult, node_position, open, settle};
use crate::widgets::keywords::TooltipLock;
use crate::widgets::keywords::test_support::{bounds, hold_alt, hover_with_alt, release_alt};

fn lock_node_and_move_away(
    node_pos: Point<Pixels>,
    away: Point<Pixels>,
    cx: &mut VisualTestContext,
) {
    cx.simulate_mouse_move(node_pos, None, Modifiers::default());
    settle(cx);
    hold_alt(cx);
    hover_with_alt(away, cx);
    assert!(cx.debug_bounds("passive-tooltip-2").is_some());
}

#[gpui::test]
fn alt_locks_tree_tooltip_while_pointer_moves_into_it_and_unlocks_on_release(
    cx: &mut TestAppContext,
) {
    let result = check_tree_tooltip_lock_and_release(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_tree_tooltip_lock_and_release(cx: &mut TestAppContext) -> TestResult {
    let opened = open(cx)?;
    let node_pos = node_position(&opened, 2)?;
    let other_pos = node_position(&opened, 1)?;
    opened
        .cx
        .simulate_mouse_move(node_pos, None, Modifiers::default());
    settle(opened.cx);

    let initial = bounds("passive-tooltip-2", opened.cx);

    // Hold Alt: locks the tooltip in place.
    hold_alt(opened.cx);
    assert!(
        opened
            .tab
            .read_with(opened.cx, |tab, _| tab.tooltip_lock.is_locked()),
        "holding Alt locks the visible tree tooltip"
    );

    // Move the pointer off the node and into the locked tooltip: stays in place.
    hover_with_alt(initial.center(), opened.cx);
    let while_inside = bounds("passive-tooltip-2", opened.cx);
    assert_eq!(
        while_inside, initial,
        "locked tree tooltip stays at its frozen anchor when pointer enters it"
    );

    // Moving onto another node while locked must not replace the tooltip.
    hover_with_alt(other_pos, opened.cx);
    let while_on_other = bounds("passive-tooltip-2", opened.cx);
    assert_eq!(while_on_other, initial);
    assert!(opened.cx.debug_bounds("passive-tooltip-1").is_none());

    // Move back into the tooltip (empty canvas underneath) and release Alt: unlocks and closes.
    hover_with_alt(initial.center(), opened.cx);
    release_alt(opened.cx);
    assert!(
        !opened
            .tab
            .read_with(opened.cx, |tab, _| tab.tooltip_lock.is_locked()),
        "releasing Alt unlocks the tree tooltip"
    );
    assert!(
        opened.cx.debug_bounds("passive-tooltip-2").is_none(),
        "unlocked tooltip closes when pointer moved off the node"
    );
    Ok(())
}

#[gpui::test]
fn escape_and_deactivation_unlock_tree_tooltip(cx: &mut TestAppContext) {
    let result = check_escape_and_deactivation_unlock(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn empty_canvas_point(opened: &super::Opened<'_>) -> Point<Pixels> {
    opened.tab.read_with(opened.cx, |tab, _| tab.pointer.origin) + point(px(2.), px(2.))
}

fn check_escape_and_deactivation_unlock(cx: &mut TestAppContext) -> TestResult {
    let opened = open(cx)?;
    let node_pos = node_position(&opened, 2)?;
    let away = empty_canvas_point(&opened);

    // Escape while Alt is held unlocks.
    lock_node_and_move_away(node_pos, away, opened.cx);
    opened.cx.simulate_keystrokes("alt-escape");
    settle(opened.cx);
    assert!(
        !opened
            .tab
            .read_with(opened.cx, |tab, _| tab.tooltip_lock.is_locked()),
        "Escape unlocks the locked tree tooltip"
    );
    assert!(opened.cx.debug_bounds("passive-tooltip-2").is_none());
    release_alt(opened.cx);

    // Window deactivation unlocks.
    lock_node_and_move_away(node_pos, away, opened.cx);
    opened.cx.deactivate_window();
    settle(opened.cx);
    assert!(
        !opened
            .tab
            .read_with(opened.cx, |tab, _| tab.tooltip_lock.is_locked()),
        "window deactivation unlocks the locked tree tooltip"
    );
    assert!(opened.cx.debug_bounds("passive-tooltip-2").is_none());
    Ok(())
}

#[gpui::test]
fn tree_tooltip_stays_hidden_while_another_tooltip_is_locked(cx: &mut TestAppContext) {
    let result = check_tree_tooltip_blocked_by_other(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_tree_tooltip_blocked_by_other(cx: &mut TestAppContext) -> TestResult {
    let opened = open(cx)?;
    let away = empty_canvas_point(&opened);
    let node_pos = node_position(&opened, 2)?;
    opened
        .cx
        .simulate_mouse_move(away, None, Modifiers::default());
    settle(opened.cx);

    let mut other = TooltipLock::<()>::default();
    hold_alt(opened.cx);
    opened.cx.update(|window, cx| {
        assert!(other.sync(window, cx, || Some(())).locked);
    });

    hover_with_alt(node_pos, opened.cx);
    assert!(
        opened.cx.debug_bounds("passive-tooltip-2").is_none(),
        "tree tooltip stays hidden while another tooltip is locked"
    );
    let rendered = opened.cx.update(|window, cx| {
        opened
            .tab
            .update(cx, |tab, cx| tab.render_tooltip(window, cx).is_some())
    });
    assert!(!rendered);

    other.clear();
    settle(opened.cx);
    assert!(
        opened.cx.debug_bounds("passive-tooltip-2").is_some(),
        "tree tooltip can open once the other lock clears"
    );
    release_alt(opened.cx);
    Ok(())
}
