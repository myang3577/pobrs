//! The hovered or focused item: its card and the copy target follow edits of the build.

use std::time::Duration;

use gpui::{Modifiers, TestAppContext, point, px};

use pob_desktop::SessionController;

use super::{ITEMS_XML, ItemsShell, open_items};

fn hovered_text(shell: &mut ItemsShell<'_>) -> Option<String> {
    let tab = shell.tab();
    tab.read_with(shell.cx, |tab, _| {
        tab.hovered_item_text().map(str::to_owned)
    })
}

fn clipboard_status(shell: &mut ItemsShell<'_>) -> Option<String> {
    let tab = shell.tab();
    tab.read_with(shell.cx, |tab, _| tab.clipboard_status().map(str::to_owned))
}

/// Presses Mod+C and checks that it copied the item `name`.
fn assert_copies(shell: &mut ItemsShell<'_>, name: &str) {
    shell.keys("secondary-c");
    let status = clipboard_status(shell);
    assert_eq!(status, Some(format!("Copied item: {name}")));
}

fn item_ids(shell: &mut ItemsShell<'_>) -> Vec<u32> {
    shell
        .build()
        .map_or_default(|build| build.all_items.iter().map(|item| item.id).collect())
}

/// An edit that ends after the last hover event of a row changes the item of the hovered slot.
#[gpui::test]
fn the_hovered_slot_shows_and_copies_the_item_that_an_edit_equips(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_hover_slot_edit", ITEMS_XML, cx) else {
        return;
    };
    // The edit closes the import notice, which would move the rows under the pointer.
    shell
        .session
        .update(shell.cx, SessionController::clear_notice);
    shell.hover("slot-Ring 1");
    assert!(hovered_text(&mut shell).is_some_and(|raw| raw.contains("Doom Bite")));

    shell.session.update(shell.cx, |session, cx| {
        session.run_edit(|session| session.equip_pool_item(3, "Ring 1"), cx);
    });
    shell.cx.run_until_parked();
    assert_eq!(shell.item_in("Ring 1"), Some(3));
    assert!(hovered_text(&mut shell).is_some_and(|raw| raw.contains("Gale Coil")));
    assert_copies(&mut shell, "Gale Coil");
}

#[gpui::test]
fn deleting_the_hovered_pool_item_clears_its_card(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_hover_pool_delete", ITEMS_XML, cx) else {
        return;
    };
    shell.click("pool-row-3");
    shell.hover("pool-row-3");
    assert!(hovered_text(&mut shell).is_some_and(|raw| raw.contains("Gale Coil")));

    shell.keys("delete");
    assert_eq!(item_ids(&mut shell), [1, 2]);
    assert_eq!(hovered_text(&mut shell), None);
    shell.keys("secondary-c");
    assert_eq!(
        clipboard_status(&mut shell),
        None,
        "nothing is left to copy"
    );
}

/// Tab moves the focus along the pool rows; the focused row shows its card like a hovered row, and
/// Ctrl+C and Delete act on it.
#[gpui::test]
fn the_focused_pool_row_shows_copies_and_deletes_its_item(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_focus_pool_row", ITEMS_XML, cx) else {
        return;
    };
    shell.choose_pool_filter("Any loadout");
    shell.click("pool-row-1");
    shell
        .cx
        .simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::default());
    shell.cx.run_until_parked();
    assert_eq!(hovered_text(&mut shell), None, "the pointer left the row");

    // Each row has a delete button after it.
    shell.keys("tab tab tab tab");
    assert!(hovered_text(&mut shell).is_some_and(|raw| raw.contains("Gale Coil")));
    assert_copies(&mut shell, "Gale Coil");
    shell.keys("delete");
    assert_eq!(item_ids(&mut shell), [1, 2]);
}

/// Holding Alt locks a floating item hover card in place so the pointer can enter it without
/// replacing or closing it, and releasing Alt or pressing Escape unlocks it.
#[gpui::test]
fn alt_locks_item_hover_card_while_pointer_enters_it_and_unlocks_on_release(
    cx: &mut TestAppContext,
) {
    const ALT: Modifiers = Modifiers {
        alt: true,
        control: false,
        shift: false,
        platform: false,
        function: false,
    };
    let Some(mut shell) = open_items("items_hover_alt_lock", ITEMS_XML, cx) else {
        return;
    };
    shell.cx.update(|window, _| window.activate_window());
    shell.cx.run_until_parked();

    shell.hover("slot-Ring 1");
    assert!(hovered_text(&mut shell).is_some_and(|raw| raw.contains("Doom Bite")));
    // Press Alt to lock the floating item card in place.
    shell.cx.simulate_modifiers_change(ALT);
    shell.cx.run_until_parked();
    shell.cx.update(|window, _| window.refresh());
    shell.cx.run_until_parked();

    let card_line = shell.cx.debug_bounds("items-hover-card-explicit-0-text");
    assert!(card_line.is_some(), "floating item card is drawn");
    let card_bounds = card_line.unwrap_or_default();

    // Move the pointer off the slot and into the floating item card.
    shell
        .cx
        .simulate_mouse_move(card_bounds.center(), None, ALT);
    shell.cx.run_until_parked();
    assert_eq!(
        shell.cx.debug_bounds("items-hover-card-explicit-0-text"),
        Some(card_bounds),
        "locked item card stays in place when pointer moves into it"
    );

    // Hovering another item row while locked must not replace the card.
    let other = shell.bounds("pool-row-3");
    shell.cx.simulate_mouse_move(other.center(), None, ALT);
    shell.cx.run_until_parked();
    assert_eq!(
        shell.cx.debug_bounds("items-hover-card-explicit-0-text"),
        Some(card_bounds),
        "hovering another item does not replace the locked card"
    );

    // Move back into the card (off all item rows) and release Alt: card unlocks and closes.
    shell
        .cx
        .simulate_mouse_move(card_bounds.center(), None, ALT);
    shell.cx.run_until_parked();
    // Longer than a tap, which pins the card.
    shell
        .cx
        .executor()
        .advance_clock(Duration::from_millis(400));
    shell.cx.simulate_modifiers_change(Modifiers::default());
    shell.cx.run_until_parked();
    shell.cx.update(|window, _| window.refresh());
    shell.cx.run_until_parked();
    assert!(
        shell
            .cx
            .debug_bounds("items-hover-card-explicit-0-text")
            .is_none(),
        "releasing Alt unlocks and closes the card once pointer left the slot"
    );

    // A tap of Alt pins the card where it is.
    shell.hover("slot-Ring 1");
    for modifiers in [ALT, Modifiers::default()] {
        shell.cx.simulate_modifiers_change(modifiers);
        shell.cx.run_until_parked();
        shell.cx.update(|window, _| window.refresh());
        shell.cx.run_until_parked();
    }
    let away = shell.bounds("pool-row-3").origin - point(px(0.), px(1.));
    shell
        .cx
        .simulate_mouse_move(away, None, Modifiers::default());
    shell.cx.run_until_parked();
    // The layout can round the card by half a pixel.
    let pinned = shell.bounds("items-hover-card-explicit-0-text");
    let moved = pinned.origin - card_bounds.origin;
    assert!(
        moved.x.abs() < px(1.) && moved.y.abs() < px(1.),
        "the pinned card stays when the pointer leaves the slot"
    );
}
