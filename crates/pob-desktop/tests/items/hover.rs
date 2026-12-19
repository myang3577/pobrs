//! The hovered item: its card and the copy target follow edits of the build.

use gpui::TestAppContext;

use pob_desktop::SessionController;

use crate::{ITEMS_XML, ItemsShell, open_items};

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
    shell.hover("slot-select-Ring 1");
    assert!(hovered_text(&mut shell).is_some_and(|raw| raw.contains("Doom Bite")));

    shell.session.update(shell.cx, |session, cx| {
        session.run_edit(|session| session.equip_pool_item(3, "Ring 1"), cx);
    });
    shell.cx.run_until_parked();
    assert_eq!(shell.item_in("Ring 1"), Some(3));
    assert!(hovered_text(&mut shell).is_some_and(|raw| raw.contains("Gale Coil")));
    shell.keys("ctrl-c");
    assert_eq!(
        clipboard_status(&mut shell).as_deref(),
        Some("Copied item: Gale Coil")
    );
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
    let ids: Vec<u32> = shell
        .build()
        .map_or_default(|build| build.all_items.iter().map(|item| item.id).collect());
    assert_eq!(ids, [1, 2]);
    assert_eq!(hovered_text(&mut shell), None);
    shell.keys("ctrl-c");
    assert_eq!(
        clipboard_status(&mut shell),
        None,
        "nothing is left to copy"
    );
}
