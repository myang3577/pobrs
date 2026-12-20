//! GPUI tests for Ctrl+click on the tree as macOS delivers it: the Ctrl key goes down, and the
//! press and the release come as the Right button without Ctrl.

use gpui::{Modifiers, MouseButton, TestAppContext};
use pob_core::Game;

use super::{
    Opened, TestResult, allocated, camera, click_node, node_position, open_rich, settle,
    weapon_set_nodes,
};

/// Ctrl+clicks node `id` as GPUI reports it on macOS, with Shift when `shift`.
fn macos_ctrl_click(opened: &mut Opened<'_>, id: u32, shift: bool) -> TestResult {
    let at = node_position(opened, id)?;
    let held = Modifiers {
        control: true,
        shift,
        ..Modifiers::none()
    };
    let reported = Modifiers {
        shift,
        ..Modifiers::none()
    };
    opened.cx.simulate_modifiers_change(held);
    opened
        .cx
        .simulate_mouse_down(at, MouseButton::Right, reported);
    opened
        .cx
        .simulate_mouse_up(at, MouseButton::Right, reported);
    opened.cx.simulate_modifiers_change(Modifiers::none());
    settle(opened.cx);
    Ok(())
}

fn popover_open(opened: &Opened<'_>) -> bool {
    opened
        .tab
        .read_with(opened.cx, |tab, _| tab.socket_popover.is_open())
}

#[gpui::test]
fn macos_ctrl_click_zooms_in_and_a_right_click_keeps_its_action(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe1, cx)?;
        opened.session.update(opened.cx, |session, cx| {
            session.run_edit(|session| session.allocate_passive_nodes(&[2, 5], 0), cx);
        });
        settle(opened.cx);
        let fit = camera(&opened)?;

        // The tree fits at the largest scale, so a Ctrl+right click, which keeps Ctrl, first
        // zooms out.
        opened.cx.simulate_modifiers_change(Modifiers::control());
        click_node(&mut opened, 5, MouseButton::Right, Modifiers::control())?;
        opened.cx.simulate_modifiers_change(Modifiers::none());
        let zoomed_out = camera(&opened)?;
        assert!(zoomed_out.scale < fit.scale, "Ctrl+right click zooms out");

        macos_ctrl_click(&mut opened, 5, false)?;
        assert!(
            camera(&opened)?.scale > zoomed_out.scale,
            "Ctrl+click zooms in"
        );
        assert!(!popover_open(&opened), "Ctrl+click is no right click");

        // A right click opens the menu, whose second entry picks the jewel of the socket.
        click_node(&mut opened, 5, MouseButton::Right, Modifiers::none())?;
        opened.cx.simulate_keystrokes("down down enter");
        settle(opened.cx);
        assert!(popover_open(&opened), "a right click opens the socket menu");
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}

#[gpui::test]
fn macos_ctrl_shift_click_no_longer_allocates_in_weapon_sets(cx: &mut TestAppContext) {
    let result: TestResult = (|| {
        let mut opened = open_rich(Game::Poe2, cx)?;
        macos_ctrl_click(&mut opened, 2, true)?;
        assert!(!weapon_set_nodes(&opened, 0).contains(&2));
        assert!(!allocated(&opened).contains(&2));
        let note_open = opened
            .tab
            .read_with(opened.cx, |tab, _| tab.choices.has_open_modal());
        assert!(!note_open, "Ctrl+Shift+click opens no note editor");
        Ok(())
    })();
    assert!(result.is_ok(), "{result:?}");
}
