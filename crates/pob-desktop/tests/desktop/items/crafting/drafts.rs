//! Item controls preserve drafts while the modifier ranking updates.

use std::time::Duration;

use gpui::{Modifiers, MouseButton, TestAppContext, point};

use super::{open, revision};
use crate::items::ItemsShell;

fn crafted_ring(shell: &mut ItemsShell<'_>) {
    shell.add_item("Make one from a base");
    shell.pick("craft-type", "r");
    shell.click("craft-create");
    shell.pick("affix-Prefix-1", "+");
    shell.pick("affix-sort", "life");
}

fn finish_ranking(shell: &mut ItemsShell<'_>) {
    shell
        .cx
        .executor()
        .advance_clock(Duration::from_millis(300));
    shell.cx.run_until_parked();
}

#[gpui::test]
fn affix_ranking_preserves_an_unreleased_roll(cx: &mut TestAppContext) {
    let Some(mut shell) = open("items_roll_draft", cx) else {
        return;
    };
    crafted_ring(&mut shell);
    let before = revision(&mut shell);
    let slider = shell.bounds("affix-Prefix-1-roll");
    let x = slider.left() + slider.size.width * 0.9;
    let position = point(x, slider.center().y);
    shell
        .cx
        .simulate_mouse_down(position, MouseButton::Left, Modifiers::none());
    let thumb = shell.bounds("affix-roll-0-thumb").center();
    assert!(thumb.x > slider.center().x);
    finish_ranking(&mut shell);
    assert_eq!(shell.bounds("affix-roll-0-thumb").center(), thumb);
    assert_eq!(revision(&mut shell), before);
    shell
        .cx
        .simulate_mouse_up(position, MouseButton::Left, Modifiers::none());
    assert_eq!(revision(&mut shell), before + 1);
}

#[gpui::test]
fn affix_ranking_preserves_a_typed_quality_draft(cx: &mut TestAppContext) {
    let Some(mut shell) = open("items_quality_draft", cx) else {
        return;
    };
    crafted_ring(&mut shell);
    shell.click("item-quality");
    shell.keys("secondary-a");
    shell.cx.simulate_input("16");
    finish_ranking(&mut shell);
    assert!(!shell.display_raw().contains("Quality: +16%"));
    shell.keys("enter");
    assert!(shell.display_raw().contains("Quality: +16%"));
}
