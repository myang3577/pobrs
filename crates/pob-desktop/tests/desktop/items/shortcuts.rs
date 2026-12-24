//! The shortcuts of the Gear page: copy and paste of item text, and `E` over a slot.

use gpui::{ClipboardItem, TestAppContext};

use gpui::{Entity, VisualTestContext};
use pob_desktop::tabs::items::{CancelItemEdit, CraftItem, DeleteUnusedItems, ItemsTab, SaveItem};

use super::{ITEMS_XML, open_items};

fn clipboard_status(tab: &Entity<ItemsTab>, cx: &mut VisualTestContext) -> Option<String> {
    tab.read_with(cx, |tab, _| tab.clipboard_status().map(str::to_owned))
}

#[gpui::test]
fn mod_c_copies_the_hovered_item(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_copy", ITEMS_XML, cx) else {
        return;
    };
    shell.click("slot-Ring 1");
    shell.hover("upgrade-row-Gale Coil, Iron Ring");
    shell.keys("secondary-c");
    let copied = shell.cx.read_from_clipboard().and_then(|item| item.text());
    assert!(copied.is_some_and(|text| text.contains("Gale Coil")));
    let tab = shell.tab();
    let status = clipboard_status(&tab, shell.cx);
    assert_eq!(status.as_deref(), Some("Copied item: Gale Coil"));
}

#[gpui::test]
fn mod_v_opens_pasted_item_text_and_rejects_other_text(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_paste", ITEMS_XML, cx) else {
        return;
    };
    let tab = shell.tab();
    shell
        .cx
        .write_to_clipboard(ClipboardItem::new_string("just some words".to_owned()));
    shell.keys("secondary-v");
    let status = clipboard_status(&tab, shell.cx);
    assert_eq!(
        status.as_deref(),
        Some("Pasted text is not a Path of Exile item.")
    );
    assert!(shell.build().and_then(|build| build.display_item).is_none());

    shell.cx.write_to_clipboard(ClipboardItem::new_string(
        "Rarity: RARE\r\nStorm Loop\r\nCoral Ring\r\n--------\r\n+30 to maximum Life".to_owned(),
    ));
    shell.keys("secondary-v");
    let status = clipboard_status(&tab, shell.cx);
    assert_eq!(status.as_deref(), Some("Pasted item: Storm Loop"));
    let display = shell.build().and_then(|build| build.display_item);
    assert!(display.is_some_and(|item| !item.raw.contains('\r')));
}

#[gpui::test]
fn the_commands_of_the_page_open_its_dialogs_and_save_the_open_item(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_commands", ITEMS_XML, cx) else {
        return;
    };
    let tab = shell.tab();
    shell.cx.dispatch_action(SaveItem);
    assert_eq!(shell.build().map(|build| build.all_items.len()), Some(3));

    shell.cx.write_to_clipboard(ClipboardItem::new_string(
        "Rarity: RARE\nStorm Loop\nCoral Ring\n--------\n+30 to maximum Life".to_owned(),
    ));
    shell.keys("secondary-v");
    shell.cx.dispatch_action(CancelItemEdit);
    shell.cx.run_until_parked();
    assert!(shell.build().and_then(|build| build.display_item).is_none());
    shell.keys("secondary-v");
    shell.cx.dispatch_action(SaveItem);
    shell.cx.run_until_parked();
    assert_eq!(shell.build().map(|build| build.all_items.len()), Some(4));

    shell.cx.dispatch_action(DeleteUnusedItems);
    shell.cx.run_until_parked();
    // The saved ring is in the free ring slot, so only Gale Coil is unused.
    assert_eq!(shell.build().map(|build| build.all_items.len()), Some(3));
    shell.cx.dispatch_action(CraftItem);
    shell.cx.run_until_parked();
    assert!(tab.read_with(shell.cx, |tab, _| tab.dialog().is_some()));
}

#[gpui::test]
fn e_opens_the_item_of_the_slot_under_the_pointer(cx: &mut TestAppContext) {
    let Some(mut shell) = open_items("items_open_key", ITEMS_XML, cx) else {
        return;
    };
    shell.hover("slot-Ring 2");
    shell.keys("e");
    assert!(
        shell.build().and_then(|build| build.display_item).is_none(),
        "an empty slot opens nothing"
    );

    shell.hover("slot-Ring 1");
    shell.keys("e");
    let display = shell.build().and_then(|build| build.display_item);
    assert!(display.is_some_and(|item| item.saved_id == Some(1)));
}
